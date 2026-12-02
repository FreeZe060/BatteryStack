//! L'icône de la zone de notification : création, menu clic droit,
//! clic gauche, et mise à jour de l'icône et de l'infobulle.

use crate::icon;
use crate::settings::Settings;
use crate::sources::Device;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::AppHandle;

/// Identifiant de notre icône, pour la retrouver avec `app.tray_by_id`.
const TRAY_ID: &str = "main";

/// Windows coupe l'infobulle d'une icône de tray au-delà de 127 caractères.
const TOOLTIP_MAX_CHARS: usize = 127;

/// Crée l'icône et son menu. Appelé une seule fois, au démarrage.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    // Menu du clic droit. Chaque entrée a un identifiant qu'on retrouve
    // dans `on_menu_event`.
    let refresh = MenuItem::with_id(app, "refresh", "Actualiser", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Réglages…", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quitter", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&refresh, &settings, &separator, &quit])?;

    TrayIconBuilder::with_id(TRAY_ID)
        // Icône grise « - » le temps de la première lecture.
        .icon(Image::new_owned(
            icon::placeholder(),
            icon::SIZE,
            icon::SIZE,
        ))
        .tooltip("BatteryStack\nRecherche des appareils…")
        .menu(&menu)
        // Le clic gauche ouvre les réglages, seul le clic droit ouvre le menu.
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "refresh" => crate::poller::refresh_now(app),
            "settings" => crate::window::open_settings(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                crate::window::open_settings(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

/// Met à jour l'icône et l'infobulle avec la dernière lecture.
/// `devices` ne contient que les appareils visibles (non masqués).
pub fn update(app: &AppHandle, devices: &[Device], settings: &Settings) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    // L'icône montre l'appareil le plus faible : c'est celui qui compte.
    let lowest = devices.iter().map(|d| d.percent).min();
    let pixels = icon::render(lowest, settings.low_battery_threshold);
    let _ = tray.set_icon(Some(Image::new_owned(pixels, icon::SIZE, icon::SIZE)));
    let _ = tray.set_tooltip(Some(tooltip_text(devices)));
}

/// Texte de l'infobulle, une ligne par appareil.
fn tooltip_text(devices: &[Device]) -> String {
    if devices.is_empty() {
        return "BatteryStack\nAucun appareil avec batterie détecté".to_string();
    }
    let text = devices
        .iter()
        .map(|d| format!("{} : {} %", d.name, d.percent))
        .collect::<Vec<_>>()
        .join("\n");
    truncate(&text, TOOLTIP_MAX_CHARS)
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

    fn device(name: &str, percent: u8) -> Device {
        Device {
            id: name.into(),
            name: name.into(),
            percent,
            source: "test",
            kind: crate::sources::DeviceKind::Other,
        }
    }

    #[test]
    fn une_ligne_par_appareil() {
        let text = tooltip_text(&[device("Casque", 80), device("Manette", 35)]);
        assert_eq!(text, "Casque : 80 %\nManette : 35 %");
    }

    #[test]
    fn l_infobulle_ne_depasse_pas_la_limite_windows() {
        let many: Vec<Device> = (0..20)
            .map(|i| device(&format!("Appareil é{i}"), 50))
            .collect();
        assert!(tooltip_text(&many).chars().count() <= TOOLTIP_MAX_CHARS);
    }
}
