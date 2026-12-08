//! Le résumé des batteries, ouvert par un raccourci clavier global
//! (Ctrl+Alt+B par défaut, modifiable dans les réglages).
//!
//! C'est un petit panneau en verre (acrylique) qui apparaît au-dessus de la
//! zone de notification, comme les panneaux de Windows 11 (volume, réseau).
//! Il liste toutes les batteries d'un coup, puis disparaît dès qu'on clique
//! ailleurs ou qu'on appuie sur Échap. Comme la fenêtre de réglages, il est
//! créé à la demande et détruit à la fermeture : au repos, rien en mémoire.
//!
//! Le raccourci est enregistré auprès de Windows (`RegisterHotKey`, via le
//! plugin `global-shortcut`). Windows nous prévient quand il est pressé :
//! l'appli n'écoute jamais les autres touches du clavier. Le même plugin
//! gère le raccourci de l'annonce vocale (voir `voice.rs`).

use crate::state::AppState;
use std::time::{Duration, Instant};
use tauri::window::{Effect, EffectsBuilder};
use tauri::{AppHandle, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

/// Label de la fenêtre (doit correspondre à `capabilities/summary.json`
/// et au test de `src/main.tsx`).
pub const SUMMARY_WINDOW: &str = "summary";

/// Raccourci par défaut.
pub const DEFAULT_SHORTCUT: &str = "Ctrl+Alt+B";

/// Largeur du panneau, en pixels logiques (avant mise à l'échelle).
const WIDTH: f64 = 360.0;
/// Hauteur : en-tête + pied, puis une ligne par appareil.
const CHROME_HEIGHT: f64 = 124.0;
const ROW_HEIGHT: f64 = 68.0;
/// Écart entre le panneau et le bord de la zone de travail (comme Windows).
const MARGIN: f64 = 12.0;
/// Juste après l'ouverture, Windows peut retirer le focus au panneau une
/// fraction de seconde (les touches du raccourci sont encore enfoncées,
/// l'appli qui avait le focus le reprend…). Pendant ce délai, une perte de
/// focus ne ferme pas le panneau, sinon il disparaîtrait aussitôt ouvert.
const BLUR_GRACE: Duration = Duration::from_millis(400);

/// Le plugin, avec ce qu'il faut faire quand un raccourci est pressé.
/// Deux raccourcis au plus : celui du résumé et celui de l'annonce vocale.
pub fn plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, shortcut, event| {
            // Le plugin prévient à l'appui et au relâchement : on ne réagit
            // qu'à l'appui, sinon le panneau s'ouvrirait et se refermerait.
            if event.state == ShortcutState::Pressed {
                // Ce code tourne sur le thread principal, au milieu du
                // traitement d'un message Windows. Y créer une fenêtre
                // WebView2 bloque l'appli (limite connue de Tauri sous
                // Windows) : le panneau ne s'affichait jamais. On ouvre donc
                // le panneau depuis un autre thread ; Tauri renvoie ensuite
                // le travail au thread principal au bon moment.
                // L'annonce vocale, elle, ne crée pas de fenêtre : elle
                // parle déjà sur son propre thread.
                let voice = app.state::<AppState>().settings().voice_shortcut;
                if parse(&voice)
                    .ok()
                    .flatten()
                    .is_some_and(|voice| voice.id() == shortcut.id())
                {
                    crate::voice::toggle(app);
                    return;
                }
                let app = app.clone();
                std::thread::spawn(move || toggle(&app));
            }
        })
        .build()
}

/// Vérifie qu'un raccourci est valide (ex. « Ctrl+Alt+B »). Chaîne vide :
/// pas de raccourci.
pub fn parse(text: &str) -> Result<Option<Shortcut>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    // `parse` sait lire « Ctrl+Alt+B », « Shift+F9 »… `map_err` convertit
    // l'erreur du plugin en texte pour l'afficher dans les réglages.
    text.parse::<Shortcut>().map(Some).map_err(|_| {
        if crate::i18n::is_french() {
            format!("« {text} » n'est pas un raccourci valide")
        } else {
            format!("\"{text}\" is not a valid shortcut")
        }
    })
}

/// Remplace les raccourcis enregistrés auprès de Windows : celui du résumé
/// (`summary`) et celui de l'annonce vocale (`voice`). Renvoie une erreur
/// lisible si une autre appli en utilise déjà un ; les autres restent
/// enregistrés.
pub fn apply(app: &AppHandle, summary: &str, voice: &str) -> Result<(), String> {
    let summary_shortcut = parse(summary)?;
    let voice_shortcut = parse(voice)?;
    if let (Some(a), Some(b)) = (summary_shortcut, voice_shortcut) {
        if a.id() == b.id() {
            return Err(if crate::i18n::is_french() {
                format!("{} sert déjà au résumé des batteries", voice.trim())
            } else {
                format!("{} is already used by the battery summary", voice.trim())
            });
        }
    }
    let shortcuts = app.global_shortcut();
    let _ = shortcuts.unregister_all();
    let mut first_error = None;
    for (shortcut, text) in [(summary_shortcut, summary), (voice_shortcut, voice)] {
        let Some(shortcut) = shortcut else { continue };
        if shortcuts.register(shortcut).is_err() && first_error.is_none() {
            let text = text.trim();
            first_error = Some(if crate::i18n::is_french() {
                format!("{text} est déjà utilisé par une autre appli")
            } else {
                format!("{text} is already used by another app")
            });
        }
    }
    first_error.map_or(Ok(()), Err)
}

/// Ouvre le résumé, ou le ferme s'il est déjà ouvert.
pub fn toggle(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(SUMMARY_WINDOW) {
        let _ = window.destroy();
        return;
    }
    open(app);
}

pub fn close(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(SUMMARY_WINDOW) {
        let _ = window.destroy();
    }
}

fn open(app: &AppHandle) {
    // Une lecture fraîche pendant que le panneau s'affiche : il montre
    // d'abord la dernière lecture, puis se met à jour tout seul.
    app.state::<AppState>().wake_poller();

    let count = app.state::<AppState>().devices().len().max(1);
    let height = CHROME_HEIGHT + ROW_HEIGHT * count as f64;

    let mut builder =
        WebviewWindowBuilder::new(app, SUMMARY_WINDOW, WebviewUrl::App("index.html".into()))
            .title("BatteryStack")
            .inner_size(WIDTH, height)
            .resizable(false)
            .decorations(false)
            .skip_taskbar(true)
            .always_on_top(true)
            .shadow(true)
            .focused(true)
            // Caché jusqu'à ce qu'il soit placé, pour ne pas le voir sauter.
            .visible(false);

    if crate::window::supports_mica() {
        builder = builder
            .transparent(true)
            // Acrylique : le verre des panneaux de Windows 11 (plus flou et
            // plus clair que Mica), dessiné par Windows, gratuit pour nous.
            .effects(EffectsBuilder::new().effect(Effect::Acrylic).build())
            .initialization_script("window.__BATTERYSTACK_MICA__ = true;");
    }

    let Ok(window) = builder.build() else {
        return;
    };

    if let Some(position) = corner_position(app, &window, height) {
        let _ = window.set_position(position);
    }
    let _ = window.show();
    let _ = window.set_focus();

    // Comme un panneau de Windows : il disparaît dès qu'on clique ailleurs.
    let handle = app.clone();
    let opened_at = Instant::now();
    window.on_window_event(move |event| {
        if let WindowEvent::Focused(false) = event {
            if opened_at.elapsed() >= BLUR_GRACE {
                close(&handle);
            }
        }
    });
}

/// Coin en bas à droite de l'écran où se trouve la souris, juste au-dessus
/// de la barre des tâches (la « zone de travail » exclut la barre).
fn corner_position(
    app: &AppHandle,
    window: &tauri::WebviewWindow,
    height: f64,
) -> Option<PhysicalPosition<i32>> {
    let cursor = app.cursor_position().ok()?;
    let monitor = app
        .monitor_from_point(cursor.x, cursor.y)
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten())?;
    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    let width = (WIDTH * scale) as i32;
    let height = (height * scale) as i32;
    let margin = (MARGIN * scale) as i32;
    Some(PhysicalPosition::new(
        area.position.x + area.size.width as i32 - width - margin,
        area.position.y + area.size.height as i32 - height - margin,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_raccourci_par_defaut_est_valide() {
        assert!(parse(DEFAULT_SHORTCUT).unwrap().is_some());
        assert!(parse("Shift+F9").unwrap().is_some());
    }

    #[test]
    fn un_raccourci_vide_desactive() {
        assert!(parse("  ").unwrap().is_none());
    }

    #[test]
    fn un_raccourci_invalide_est_refuse() {
        assert!(parse("Ctrl+Truc").is_err());
    }
}
