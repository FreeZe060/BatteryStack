//! La fenêtre de réglages (React).
//!
//! Elle n'existe pas au démarrage. On la crée au clic sur l'icône ou sur
//! « Réglages… », et Tauri la détruit à la fermeture, WebView comprise :
//! au repos, l'appli n'a aucun navigateur en mémoire.

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

/// Label de la fenêtre (doit correspondre à `capabilities/default.json`).
pub const SETTINGS_WINDOW: &str = "settings";

/// Ouvre la fenêtre de réglages, ou la remet au premier plan si elle existe déjà.
pub fn open_settings(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(SETTINGS_WINDOW) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    let _ = WebviewWindowBuilder::new(app, SETTINGS_WINDOW, WebviewUrl::App("index.html".into()))
        .title("BatteryStack – Réglages")
        .inner_size(420.0, 560.0)
        .min_inner_size(360.0, 420.0)
        .center()
        .build();
}
