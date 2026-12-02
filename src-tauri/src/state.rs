//! État partagé de l'appli.
//!
//! Tauri garde une seule instance d'`AppState` (enregistrée avec `.manage()`
//! dans `lib.rs`). On la récupère partout avec `app.state::<AppState>()` :
//! dans le thread de lecture, le tray et les commandes appelées par React.
//!
//! Chaque champ est protégé par un `Mutex` : plusieurs threads y accèdent,
//! et le `Mutex` garantit qu'un seul le modifie à la fois. On clone les
//! valeurs à la lecture pour relâcher le verrou tout de suite.

use crate::settings::Settings;
use crate::sources::Device;
use std::sync::mpsc::Sender;
use std::sync::Mutex;

#[derive(Default)]
pub struct AppState {
    settings: Mutex<Settings>,
    /// Dernière lecture, tous appareils confondus (y compris masqués,
    /// pour pouvoir les ré-afficher depuis les réglages).
    devices: Mutex<Vec<Device>>,
    /// Permet de réveiller le thread de lecture (voir `poller.rs`).
    wake: Mutex<Option<Sender<()>>>,
}

impl AppState {
    pub fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    pub fn set_settings(&self, settings: Settings) {
        *self.settings.lock().unwrap() = settings;
    }

    pub fn devices(&self) -> Vec<Device> {
        self.devices.lock().unwrap().clone()
    }

    pub fn set_devices(&self, devices: Vec<Device>) {
        *self.devices.lock().unwrap() = devices;
    }

    pub fn set_waker(&self, wake: Sender<()>) {
        *self.wake.lock().unwrap() = Some(wake);
    }

    /// Demande au thread de lecture de relire les périphériques tout de suite.
    pub fn wake_poller(&self) {
        if let Some(tx) = self.wake.lock().unwrap().as_ref() {
            let _ = tx.send(());
        }
    }
}
