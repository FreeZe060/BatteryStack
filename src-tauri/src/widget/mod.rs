//! Le widget de la barre des tâches : une rangée de pastilles « verre »
//! (pictogramme, pourcentage, jauge), posée à gauche de la zone de
//! notification, comme le widget météo de Windows 11.
//!
//! Il est optionnel (réglage « Widget dans la barre des tâches »). Quand il
//! est actif, les icônes par appareil du tray sont masquées : seule l'icône
//! BatteryStack reste, pour le menu clic droit.
//!
//! - `render.rs` : mise en page et dessin, testés sans Windows ;
//! - `win32.rs`  : la fenêtre native (pas de WebView : quelques centaines
//!   de Ko de mémoire, aucun CPU tant que rien ne change).

pub mod render;
#[cfg(windows)]
mod win32;

use crate::settings::Settings;
use crate::sources::Device;
use tauri::AppHandle;

/// À appeler une fois au démarrage.
pub fn init(app: &AppHandle) {
    #[cfg(windows)]
    win32::init(app);
    #[cfg(not(windows))]
    let _ = app;
}

/// Met à jour le widget avec les appareils visibles. Peut être appelé
/// depuis n'importe quel thread : le travail est confié au thread principal,
/// le seul qui ait le droit de toucher aux fenêtres.
pub fn update(app: &AppHandle, devices: &[Device], settings: &Settings) {
    let enabled = settings.taskbar_widget;
    let items: Vec<render::Item> = devices
        .iter()
        .map(|d| render::Item {
            kind: d.kind,
            percent: d.percent,
        })
        .collect();
    let threshold = settings.low_battery_threshold;
    // `move` : la fermeture emporte `items` avec elle vers l'autre thread.
    let _ = app.run_on_main_thread(move || {
        #[cfg(windows)]
        win32::apply(enabled, items, threshold);
        #[cfg(not(windows))]
        let _ = (enabled, items, threshold);
    });
}
