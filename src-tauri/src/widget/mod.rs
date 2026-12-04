//! Le widget de la barre des tâches : une rangée de pastilles « verre »
//! (pictogramme, pourcentage, jauge), posée à gauche de la zone de
//! notification, comme le widget météo de Windows 11.
//!
//! Il est optionnel (réglage « Widget dans la barre des tâches »). Quand il
//! est actif, les icônes par appareil du tray sont masquées : seule l'icône
//! BatteryStack reste, pour le menu clic droit.
//!
//! - `render.rs` : mise en page et dessin, testés sans Windows ;
//! - `obstacle.rs` : repère la météo de Windows 11 pour ne pas la couvrir ;
//! - `win32.rs`  : la fenêtre native (pas de WebView : quelques centaines
//!   de Ko de mémoire, aucun CPU tant que rien ne change).

#[cfg(windows)]
mod obstacle;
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

/// Abscisse du bord gauche du widget, en pixels écran.
///
/// On se colle à gauche de `anchor` (le début de la zone de notification),
/// avec `margin` d'espace. Si la météo de Windows (`obstacle`, bords gauche
/// et droit) se trouve sur ce trajet, on se décale à sa gauche.
pub fn place_x(anchor: i32, width: i32, margin: i32, obstacle: Option<(i32, i32)>) -> i32 {
    let x = anchor - width - margin;
    match obstacle {
        // Chevauchement (marge comprise) : on repart du bord gauche de la météo.
        Some((left, right)) if right + margin > x && left < anchor => left - width - margin,
        _ => x,
    }
}

#[cfg(test)]
mod tests {
    use super::place_x;

    #[test]
    fn sans_meteo_colle_a_la_zone_de_notification() {
        assert_eq!(place_x(1000, 200, 8, None), 792);
    }

    #[test]
    fn meteo_collee_a_la_zone_de_notification_on_passe_a_gauche() {
        // Barre alignée à gauche : météo juste avant le « ^ ».
        assert_eq!(place_x(1000, 200, 8, Some((850, 995))), 642);
    }

    #[test]
    fn meteo_a_l_autre_bout_de_la_barre_ignoree() {
        // Barre centrée : météo tout à gauche, aucun conflit.
        assert_eq!(place_x(1000, 200, 8, Some((0, 150))), 792);
    }

    #[test]
    fn meteo_juste_a_cote_mais_sans_contact_ignoree() {
        assert_eq!(place_x(1000, 200, 8, Some((600, 784))), 792);
    }
}
