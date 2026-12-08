//! Les icônes de la zone de notification : une par appareil, avec son
//! pictogramme (casque, souris, manette…) et son pourcentage, plus une
//! icône « BatteryStack » quand aucun appareil n'est visible.
//!
//! ## Pourquoi des « emplacements » (slots) ?
//!
//! Windows retient pour chaque icône si l'utilisateur l'a sortie du menu
//! « ^ » (icônes cachées). Il reconnaît une icône à son exécutable et à un
//! numéro que la bibliothèque `tray-icon` attribue dans l'ordre de création
//! (1re icône créée = 1, 2e = 2…). Si on créait et détruisait les icônes au
//! gré des appareils, ces numéros changeraient d'un lancement à l'autre et
//! Windows « oublierait » les icônes épinglées.
//!
//! Donc :
//! - l'icône principale est toujours créée en premier ;
//! - chaque appareil reçoit un emplacement numéroté (`slot-0`, `slot-1`…),
//!   mémorisé dans `tray-slots.json` pour retrouver le même au prochain lancement ;
//! - les emplacements sont créés dans l'ordre, jamais détruits : quand un
//!   appareil disparaît, son icône est seulement masquée.

use crate::estimate::{self, Estimate};
use crate::i18n::{is_french, tr};
use crate::icon::{self, Style};
use crate::settings::Settings;
use crate::sources::Device;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

/// Identifiant de l'icône principale, pour la retrouver avec `app.tray_by_id`.
const MAIN_ID: &str = "main";

/// Au-delà, un nouvel appareil reprend l'emplacement d'un appareil absent.
const MAX_SLOTS: usize = 8;

/// Windows coupe l'infobulle d'une icône de tray au-delà de 127 caractères.
const TOOLTIP_MAX_CHARS: usize = 127;

/// Fichier où l'on retient quel appareil occupe quel emplacement.
const SLOTS_FILE: &str = "tray-slots.json";

/// État des emplacements, enregistré auprès de Tauri avec `.manage()`.
/// Le `Mutex` est nécessaire car `update` est appelé depuis le thread de
/// lecture et depuis les commandes React.
#[derive(Default)]
pub struct TraySlots {
    inner: Mutex<Slots>,
}

#[derive(Default)]
struct Slots {
    /// `assigned[i]` = identifiant de l'appareil de l'emplacement `i`.
    assigned: Vec<String>,
    /// Icônes déjà créées, dans l'ordre des emplacements.
    icons: Vec<TrayIcon>,
}

/// Crée l'icône principale et branche le menu. Appelé une seule fois,
/// au démarrage, avant toute autre icône.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    app.manage(TraySlots {
        inner: Mutex::new(Slots {
            assigned: load_assignments(app),
            icons: Vec::new(),
        }),
    });

    // Toutes les icônes partagent les mêmes entrées de menu (mêmes
    // identifiants) : un seul gestionnaire, au niveau de l'appli, suffit.
    app.on_menu_event(|app, event| match event.id.as_ref() {
        "refresh" => crate::poller::refresh_now(app),
        "announce" => crate::voice::toggle(app),
        "settings" => crate::window::open_settings_at(app, Some(crate::window::SETTINGS_VIEW)),
        "devices" => crate::window::open_settings_at(app, Some(crate::window::DEVICES_VIEW)),
        "diagnostic" => crate::window::open_settings_at(app, Some(crate::window::DIAGNOSTIC_VIEW)),
        "quit" => app.exit(0),
        _ => {}
    });

    base_builder(app, MAIN_ID)?
        // Une batterie sans pourcentage le temps de la première lecture.
        .icon(placeholder_image(crate::taskbar::current_style()))
        .tooltip(tr(
            "BatteryStack\nRecherche des appareils…",
            "BatteryStack\nLooking for devices…",
        ))
        .build(app)?;
    Ok(())
}

/// Réglages communs à toutes nos icônes : menu clic droit, clic gauche.
fn base_builder(app: &AppHandle, id: &str) -> tauri::Result<TrayIconBuilder<tauri::Wry>> {
    Ok(TrayIconBuilder::with_id(id)
        .menu(&build_menu(app)?)
        // Le clic gauche ouvre les réglages, seul le clic droit ouvre le menu.
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                // L'icône d'un appareil ouvre sa fiche ; l'icône principale, l'accueil.
                let app = tray.app_handle();
                match device_of_icon(app, tray.id().as_ref()) {
                    Some(id) => crate::window::open_device(app, &id),
                    None => crate::window::open_settings(app),
                }
            }
        }))
}

/// Appareil affiché par l'icône `slot-<i>`, s'il y en a un.
fn device_of_icon(app: &AppHandle, icon_id: &str) -> Option<String> {
    let index: usize = icon_id.strip_prefix("slot-")?.parse().ok()?;
    let state = app.try_state::<TraySlots>()?;
    let slots = state.inner.lock().unwrap();
    slots.assigned.get(index).cloned()
}

/// Menu clic droit, dans la langue active. Chaque icône a son propre menu
/// (Windows l'attache à la fenêtre cachée de l'icône), mais les identifiants
/// sont les mêmes partout.
fn build_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let refresh = MenuItem::with_id(
        app,
        "refresh",
        tr("Actualiser", "Refresh"),
        true,
        None::<&str>,
    )?;
    let devices = MenuItem::with_id(
        app,
        "devices",
        tr("Mes appareils…", "My devices…"),
        true,
        None::<&str>,
    )?;
    let diagnostic = MenuItem::with_id(
        app,
        "diagnostic",
        tr("Diagnostic…", "Diagnostics…"),
        true,
        None::<&str>,
    )?;
    let settings = MenuItem::with_id(
        app,
        "settings",
        tr("Réglages…", "Settings…"),
        true,
        None::<&str>,
    )?;
    let announce = MenuItem::with_id(
        app,
        "announce",
        tr("Annoncer les batteries", "Read batteries aloud"),
        true,
        None::<&str>,
    )?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", tr("Quitter", "Quit"), true, None::<&str>)?;
    Menu::with_items(
        app,
        &[
            &refresh,
            &announce,
            &devices,
            &diagnostic,
            &settings,
            &separator,
            &quit,
        ],
    )
}

/// La langue a changé : chaque icône reçoit un menu traduit. Les infobulles,
/// elles, sont réécrites au prochain affichage (voir `poller::refresh_display`).
pub fn relabel(app: &AppHandle) {
    let Some(state) = app.try_state::<TraySlots>() else {
        return;
    };
    let slots = state.inner.lock().unwrap();
    let main = app.tray_by_id(MAIN_ID);
    for icon in slots.icons.iter().chain(main.as_ref()) {
        if let Ok(menu) = build_menu(app) {
            let _ = icon.set_menu(Some(menu));
        }
    }
}

/// Met à jour les icônes avec la dernière lecture.
/// `devices` ne contient que les appareils visibles (non masqués).
/// Si le widget de la barre des tâches est actif, c'est lui qui montre les
/// appareils : on ne garde que l'icône principale, pour le menu.
pub fn update(
    app: &AppHandle,
    all_devices: &[Device],
    estimates: &[Estimate],
    settings: &Settings,
    style: Style,
) {
    let Some(state) = app.try_state::<TraySlots>() else {
        return;
    };
    let mut slots = state.inner.lock().unwrap();
    let devices: &[Device] = if settings.taskbar_widget {
        &[]
    } else {
        all_devices
    };

    // 1. Trouver (ou attribuer) l'emplacement de chaque appareil.
    let visible_ids: Vec<&str> = devices.iter().map(|d| d.id.as_str()).collect();
    let before = slots.assigned.clone();
    let wanted: Vec<Option<usize>> = devices
        .iter()
        .map(|d| assign_slot(&mut slots.assigned, &d.id, &visible_ids, MAX_SLOTS))
        .collect();
    if slots.assigned != before {
        save_assignments(app, &slots.assigned);
    }

    // 2. Créer les emplacements manquants, dans l'ordre (voir en tête de fichier).
    let needed = wanted.iter().flatten().map(|i| i + 1).max().unwrap_or(0);
    while slots.icons.len() < needed {
        let index = slots.icons.len();
        match create_slot(app, index, style) {
            Ok(icon) => slots.icons.push(icon),
            Err(_) => break,
        }
    }

    // 3. Dessiner chaque appareil dans son emplacement.
    let mut used = vec![false; slots.icons.len()];
    for ((device, slot), estimate) in devices.iter().zip(&wanted).zip(estimates) {
        let Some(index) = *slot else {
            continue;
        };
        let Some(icon) = slots.icons.get(index) else {
            continue;
        };
        used[index] = true;
        let pixels = icon::render_device(
            device.percent,
            settings.threshold_for(&device.id),
            device.kind,
            device.is_charging(),
            style,
        );
        let _ = icon.set_icon(Some(Image::new_owned(pixels, style.size, style.size)));
        let _ = icon.set_tooltip(Some(truncate(
            &tooltip(device, estimate),
            TOOLTIP_MAX_CHARS,
        )));
        let _ = icon.set_visible(true);
    }

    // 4. Masquer les emplacements libres, et n'afficher l'icône principale
    //    que s'il n'y a aucune icône d'appareil.
    for (icon, used) in slots.icons.iter().zip(used) {
        if !used {
            let _ = icon.set_visible(false);
        }
    }
    if let Some(main) = app.tray_by_id(MAIN_ID) {
        let shows_devices = wanted.iter().any(Option::is_some);
        if !shows_devices {
            let _ = main.set_icon(Some(placeholder_image(style)));
            let _ = main.set_tooltip(Some(main_tooltip(all_devices, estimates)));
        }
        let _ = main.set_visible(!shows_devices);
    }
}

/// Infobulle de l'icône principale : la liste des appareils (utile quand
/// le widget est actif), ou un message s'il n'y en a aucun.
fn main_tooltip(devices: &[Device], estimates: &[Estimate]) -> String {
    if devices.is_empty() {
        return tr(
            "BatteryStack\nAucun appareil avec batterie détecté",
            "BatteryStack\nNo device with a battery found",
        )
        .to_string();
    }
    let lines: Vec<String> = devices
        .iter()
        .zip(estimates)
        .map(|(device, estimate)| tooltip(device, estimate))
        .collect();
    truncate(&lines.join("\n"), TOOLTIP_MAX_CHARS)
}

/// Texte de l'infobulle d'un appareil, ex. « Souris : 82 % · ≈ 6 h 20
/// restantes » ou « Souris : 64 % · en charge, plein dans ≈ 40 min »
/// (en anglais « Mouse: 82% · ≈ 6h 20m left », sans espaces typographiques).
fn tooltip(device: &Device, estimate: &Estimate) -> String {
    let mut text = if is_french() {
        format!("{} : {} %", device.name, device.percent)
    } else {
        format!("{}: {}%", device.name, device.percent)
    };
    if device.is_charging() {
        text.push_str(if device.percent >= 100 {
            tr(" · chargé", " · charged")
        } else {
            tr(" · en charge", " · charging")
        });
    }
    text.push_str(&estimate::tooltip_suffix(estimate, is_french()));
    text
}

/// Crée l'icône de l'emplacement `index`, masquée en attendant d'être dessinée.
fn create_slot(app: &AppHandle, index: usize, style: Style) -> tauri::Result<TrayIcon> {
    let icon = base_builder(app, &format!("slot-{index}"))?
        .icon(placeholder_image(style))
        .build(app)?;
    let _ = icon.set_visible(false);
    Ok(icon)
}

fn placeholder_image(style: Style) -> Image<'static> {
    Image::new_owned(icon::placeholder(style), style.size, style.size)
}

/// Renvoie l'emplacement de `id`, en lui en attribuant un s'il n'en a pas :
/// d'abord un nouvel emplacement, puis, si on est au maximum, celui d'un
/// appareil qui n'est pas affiché en ce moment. `None` si tout est occupé.
fn assign_slot(
    assigned: &mut Vec<String>,
    id: &str,
    visible_ids: &[&str],
    max: usize,
) -> Option<usize> {
    if let Some(i) = assigned.iter().position(|a| a == id) {
        return Some(i);
    }
    if assigned.len() < max {
        assigned.push(id.to_string());
        return Some(assigned.len() - 1);
    }
    let free = assigned
        .iter()
        .position(|a| !visible_ids.contains(&a.as_str()))?;
    assigned[free] = id.to_string();
    Some(free)
}

fn slots_path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join(SLOTS_FILE))
}

/// Fichier absent ou illisible : on repart de zéro, ce n'est pas grave.
fn load_assignments(app: &AppHandle) -> Vec<String> {
    slots_path(app)
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|json| serde_json::from_str::<Vec<String>>(&json).ok())
        .unwrap_or_default()
}

/// En cas d'échec d'écriture, on garde l'attribution en mémoire : seules
/// les icônes épinglées risquent de changer au prochain lancement.
fn save_assignments(app: &AppHandle, assigned: &[String]) {
    let Some(path) = slots_path(app) else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_string_pretty(assigned) {
        let _ = std::fs::write(path, json);
    }
}

/// Coupe proprement en nombre de caractères (et pas d'octets : « é » fait
/// 2 octets en UTF-8, couper au milieu ferait planter Rust).
fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut cut: String = text.chars().take(max - 1).collect();
    cut.push('…');
    cut
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn un_appareil_connu_garde_son_emplacement() {
        let mut assigned = ids(&["souris", "casque"]);
        assert_eq!(
            assign_slot(&mut assigned, "casque", &["casque"], 8),
            Some(1)
        );
        assert_eq!(assigned, ids(&["souris", "casque"]));
    }

    #[test]
    fn un_nouvel_appareil_prend_l_emplacement_suivant() {
        let mut assigned = ids(&["souris"]);
        assert_eq!(
            assign_slot(&mut assigned, "manette", &["manette"], 8),
            Some(1)
        );
        assert_eq!(assigned, ids(&["souris", "manette"]));
    }

    #[test]
    fn au_maximum_on_reprend_l_emplacement_d_un_absent() {
        let mut assigned = ids(&["a", "b"]);
        assert_eq!(assign_slot(&mut assigned, "c", &["a", "c"], 2), Some(1));
        assert_eq!(assigned, ids(&["a", "c"]));
    }

    #[test]
    fn au_maximum_sans_absent_pas_d_emplacement() {
        let mut assigned = ids(&["a", "b"]);
        assert_eq!(assign_slot(&mut assigned, "c", &["a", "b", "c"], 2), None);
    }

    #[test]
    fn l_infobulle_est_coupee_en_caracteres() {
        let long = "é".repeat(200);
        let cut = truncate(&long, TOOLTIP_MAX_CHARS);
        assert_eq!(cut.chars().count(), TOOLTIP_MAX_CHARS);
        assert!(cut.ends_with('…'));
    }
}
