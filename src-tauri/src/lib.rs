//! Point d'entrée de BatteryStack.
//!
//! Vue d'ensemble :
//! - `sources/`  : lecture des batteries (Bluetooth aujourd'hui, marques plus tard) ;
//! - `poller.rs` : boucle qui lit les batteries toutes les N secondes ;
//! - `tray.rs`   : icône de la zone de notification, infobulle, menu ;
//! - `icon.rs`   : dessin de l'icône avec le pourcentage ;
//! - `settings.rs` : réglages enregistrés en JSON.
//!
//! Au repos, il n'y a aucune fenêtre : seulement l'icône du tray et le thread
//! de lecture. La WebView (React) n'est créée que quand on ouvre les réglages,
//! et elle est détruite à la fermeture de la fenêtre.

mod icon;
mod poller;
pub mod settings;
pub mod sources;
mod tray;

use settings::Settings;
use sources::Device;
use std::sync::mpsc::Sender;
use std::sync::Mutex;
use tauri::{AppHandle, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder};

/// Label de la fenêtre de réglages (doit correspondre à `capabilities/default.json`).
const SETTINGS_WINDOW: &str = "settings";

/// État partagé entre le thread de lecture, le tray et les commandes du front.
/// Les `Mutex` permettent d'y accéder depuis plusieurs threads sans conflit.
#[derive(Default)]
pub struct AppState {
    settings: Mutex<Settings>,
    /// Dernière lecture, tous appareils confondus (y compris masqués,
    /// pour pouvoir les ré-afficher depuis les réglages).
    devices: Mutex<Vec<Device>>,
    /// Permet de réveiller le thread de lecture.
    wake: Mutex<Option<Sender<()>>>,
}

impl AppState {
    /// Copie des réglages actuels. On clone pour relâcher le verrou tout de suite.
    pub fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    pub fn devices(&self) -> Vec<Device> {
        self.devices.lock().unwrap().clone()
    }

    fn set_devices(&self, devices: Vec<Device>) {
        *self.devices.lock().unwrap() = devices;
    }

    fn wake_poller(&self) {
        if let Some(tx) = self.wake.lock().unwrap().as_ref() {
            let _ = tx.send(());
        }
    }
}

// ---------------------------------------------------------------------------
// Commandes appelées depuis React avec `invoke("nom_de_la_commande")`.
// ---------------------------------------------------------------------------

#[tauri::command]
fn get_settings(state: tauri::State<AppState>) -> Settings {
    state.settings()
}

#[tauri::command]
fn save_settings(
    app: AppHandle,
    state: tauri::State<AppState>,
    settings: Settings,
) -> Result<Settings, String> {
    let settings = settings.sanitized();
    settings::save(&app, &settings)?;
    *state.settings.lock().unwrap() = settings.clone();
    // On relit tout de suite pour appliquer seuil, appareils masqués, etc.
    state.wake_poller();
    Ok(settings)
}

#[tauri::command]
fn get_devices(state: tauri::State<AppState>) -> Vec<Device> {
    state.devices()
}

#[tauri::command]
fn refresh(state: tauri::State<AppState>) {
    state.wake_poller();
}

/// Ouvre la fenêtre de réglages, ou la remet au premier plan si elle existe déjà.
pub fn open_settings_window(app: &AppHandle) {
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

pub fn run() {
    let app = tauri::Builder::default()
        // Doit être le premier plugin : si l'appli tourne déjà, la 2e instance
        // se ferme et demande à la 1re d'ouvrir ses réglages.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            open_settings_window(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_notification::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            get_devices,
            refresh
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            let state = app.state::<AppState>();
            *state.settings.lock().unwrap() = settings::load(&handle);
            tray::create(&handle)?;
            *state.wake.lock().unwrap() = Some(poller::start(handle));
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("impossible de démarrer BatteryStack");

    app.run(|_app, event| {
        // Par défaut, Tauri quitte quand la dernière fenêtre est fermée.
        // Nous, on veut rester dans le tray : on annule cette sortie-là.
        // `code` vaut `None` dans ce cas, et `Some(..)` quand on appelle
        // `app.exit(0)` depuis le menu « Quitter », qu'on laisse passer.
        if let RunEvent::ExitRequested {
            code: None, api, ..
        } = event
        {
            api.prevent_exit();
        }
    });
}
