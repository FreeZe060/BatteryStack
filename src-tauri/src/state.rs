//! État partagé de l'appli.
//!
//! Tauri garde une seule instance d'`AppState` (enregistrée avec `.manage()`
//! dans `lib.rs`). On la récupère partout avec `app.state::<AppState>()` :
//! dans le thread de lecture, le tray et les commandes appelées par React.
//!
//! Chaque champ est protégé par un `Mutex` : plusieurs threads y accèdent,
//! et le `Mutex` garantit qu'un seul le modifie à la fois. On clone les
//! valeurs à la lecture pour relâcher le verrou tout de suite.

use crate::alerts::{FullChargeAlerts, LowBatteryAlerts};
use crate::icon::Style;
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
    /// Ce qui est affiché dans le tray (appareils visibles, seuil, style
    /// de la barre des tâches), pour ne redessiner que si ça change.
    shown: Mutex<Option<(Vec<Device>, u8, Style)>>,
    alerts: Mutex<LowBatteryAlerts>,
    full_charge: Mutex<FullChargeAlerts>,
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

    /// Enregistre une lecture. Renvoie `true` si elle diffère de la précédente.
    pub fn set_devices(&self, devices: Vec<Device>) -> bool {
        let mut current = self.devices.lock().unwrap();
        if *current == devices {
            return false;
        }
        *current = devices;
        true
    }

    /// Enregistre ce qui est affiché. Renvoie `true` si ça a changé.
    pub fn set_shown(&self, visible: &[Device], threshold: u8, style: Style) -> bool {
        let mut shown = self.shown.lock().unwrap();
        let unchanged = matches!(&*shown,
            Some((d, t, s)) if d == visible && *t == threshold && *s == style);
        if unchanged {
            return false;
        }
        *shown = Some((visible.to_vec(), threshold, style));
        true
    }

    /// Appareils qui viennent de passer sous le seuil (voir `alerts.rs`).
    pub fn check_alerts<'a>(&self, visible: &'a [Device], threshold: u8) -> Vec<&'a Device> {
        self.alerts.lock().unwrap().check(visible, threshold)
    }

    /// Appareils en charge qui viennent d'atteindre 100 %.
    pub fn check_full_charge<'a>(&self, visible: &'a [Device]) -> Vec<&'a Device> {
        self.full_charge.lock().unwrap().check(visible)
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
