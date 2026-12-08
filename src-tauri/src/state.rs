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
use crate::anomaly::{self, Anomaly, AnomalyAlerts};
use crate::diagnostic::link::{LinkTracker, LinkView, SourceRead};
use crate::energy::{EnergyStore, EnergyView};
use crate::estimate::{self, Estimate};
use crate::game_mode::{Pending, PendingQueue};
use crate::health::{HealthStore, HealthView};
use crate::history::{HistoryStore, Sample};
use crate::icon::Style;
use crate::known::{KnownDeviceView, KnownStore, Slot};
use crate::records::{RecordsReport, RecordsStore};
use crate::report::{self, DeviceWeek};
use crate::settings::Settings;
use crate::sources::Device;
use crate::warranty::{self, WarrantyView};
use std::collections::BTreeMap;
use std::sync::mpsc::Sender;
use std::sync::Mutex;

/// Tout ce qui change l'affichage : si rien de tout ça ne bouge, on ne
/// redessine rien.
#[derive(PartialEq)]
pub struct Shown {
    pub devices: Vec<Device>,
    /// Seuil d'alerte de chaque appareil visible, dans le même ordre.
    pub thresholds: Vec<u8>,
    /// Temps restant de chaque appareil visible (infobulles), même ordre.
    pub estimates: Vec<Estimate>,
    pub style: Style,
    pub widget: bool,
    /// Pastilles du widget, appareils déconnectés compris.
    pub widget_items: Vec<(String, crate::widget::render::Item)>,
    /// Langue des infobulles : une nouvelle langue les fait réécrire.
    pub lang: crate::i18n::Lang,
}

#[derive(Default)]
pub struct AppState {
    settings: Mutex<Settings>,
    /// Dernière lecture, tous appareils confondus (y compris masqués,
    /// pour pouvoir les ré-afficher depuis les réglages).
    devices: Mutex<Vec<Device>>,
    /// Ce qui est affiché (appareils visibles, leurs seuils, style de la
    /// barre des tâches, widget actif), pour ne redessiner que si ça change.
    shown: Mutex<Option<Shown>>,
    alerts: Mutex<LowBatteryAlerts>,
    full_charge: Mutex<FullChargeAlerts>,
    /// Dernière notification de décharge inhabituelle de chaque appareil.
    anomaly_alerts: Mutex<AnomalyAlerts>,
    /// Notifications retenues pendant le plein écran (voir `game_mode.rs`).
    pending: Mutex<PendingQueue>,
    /// Historique des 7 derniers jours (voir `history.rs`).
    history: Mutex<HistoryStore>,
    /// Autonomie par charge, mois après mois (voir `health.rs`).
    health: Mutex<HealthStore>,
    /// Records et badges (voir `records.rs`).
    records: Mutex<RecordsStore>,
    /// Recharges et électricité, mois après mois (voir `energy.rs`).
    energy: Mutex<EnergyStore>,
    /// Appareils déjà vus, même déconnectés (voir `known.rs`).
    known: Mutex<KnownStore>,
    /// Alertes de fin de garantie déjà envoyées (voir `warranty.rs`).
    warranty_sent: Mutex<warranty::Sent>,
    /// Dimanche du dernier rapport de la semaine envoyé (voir `report.rs`).
    last_report: Mutex<Option<String>>,
    /// Permet de réveiller le thread de lecture (voir `poller.rs`).
    wake: Mutex<Option<Sender<()>>>,
    /// Qualité de connexion de chaque appareil (voir `diagnostic/link.rs`).
    links: Mutex<LinkTracker>,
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
    pub fn set_shown(&self, shown: Shown) -> bool {
        let mut current = self.shown.lock().unwrap();
        if current.as_ref() == Some(&shown) {
            return false;
        }
        *current = Some(shown);
        true
    }

    /// Appareils qui viennent de passer sous leur seuil (voir `alerts.rs`).
    pub fn check_alerts<'a>(&self, visible: &'a [Device], settings: &Settings) -> Vec<&'a Device> {
        self.alerts
            .lock()
            .unwrap()
            .check(visible, |d| settings.threshold_for(&d.id))
    }

    /// Appareils en charge qui viennent d'atteindre 100 %.
    pub fn check_full_charge<'a>(&self, visible: &'a [Device]) -> Vec<&'a Device> {
        self.full_charge.lock().unwrap().check(visible)
    }

    /// Décharges inhabituelles des appareils donnés (hors charge), avec leur
    /// cause probable (voir `anomaly.rs`).
    pub fn anomalies(&self, devices: &[Device], now: u64) -> Vec<(Device, Anomaly)> {
        let health = self.health();
        let store = self.history.lock().unwrap();
        devices
            .iter()
            .filter(|d| !d.is_charging())
            .filter_map(|d| {
                let score = health.get(&d.id).and_then(|h| h.health);
                let found = anomaly::detect(store.history.samples(&d.id), now, score)?;
                Some((d.clone(), found))
            })
            .collect()
    }

    /// `true` s'il faut notifier cette anomalie maintenant (une par jour).
    pub fn should_notify_anomaly(&self, id: &str, now: u64) -> bool {
        self.anomaly_alerts.lock().unwrap().should_notify(id, now)
    }

    pub fn hold_notification(&self, item: Pending) {
        self.pending.lock().unwrap().push(item);
    }

    /// Les notifications retenues, regroupées, à afficher maintenant.
    pub fn release_notifications(&self) -> Option<(String, String)> {
        self.pending.lock().unwrap().flush()
    }

    /// Remplace tout l'historique (au démarrage).
    pub fn set_history(&self, store: HistoryStore) {
        *self.history.lock().unwrap() = store;
    }

    /// Ajoute une lecture à l'historique. Renvoie le JSON à écrire sur le
    /// disque s'il est temps de le faire. L'écriture elle-même se fait hors
    /// du verrou, pour ne bloquer personne pendant l'accès au disque.
    pub fn record_history(&self, devices: &[Device], now: u64) -> Option<String> {
        let mut store = self.history.lock().unwrap();
        // Dernier point de chaque appareil avant la lecture : s'il y en a un
        // nouveau après, la paire nourrit le registre de santé.
        let before: Vec<Option<Sample>> = devices
            .iter()
            .map(|d| store.history.samples(&d.id).last().copied())
            .collect();
        let save = store.record(devices, now);
        let mut health = self.health.lock().unwrap();
        let mut records = self.records.lock().unwrap();
        let mut energy = self.energy.lock().unwrap();
        for (device, before) in devices.iter().zip(before) {
            let after = store.history.samples(&device.id).last().copied();
            if let (Some(a), Some(b)) = (before, after) {
                if a != b {
                    health.observe(&device.id, a, b);
                    records.observe(&device.id, a, b);
                    energy.observe(&device.id, a, b);
                }
            }
        }
        if save {
            store.take_pending_json()
        } else {
            None
        }
    }

    /// Remplace le registre de santé (au démarrage).
    pub fn set_health(&self, store: HealthStore) {
        *self.health.lock().unwrap() = store;
    }

    /// Le JSON du registre de santé s'il est temps de l'écrire (`force` :
    /// à la fermeture).
    pub fn pending_health_json(&self, force: bool) -> Option<String> {
        self.health.lock().unwrap().take_pending_json(force)
    }

    /// Santé de chaque appareil, pour les réglages.
    pub fn health(&self) -> BTreeMap<String, HealthView> {
        self.health.lock().unwrap().health.views()
    }

    /// Mesure d'autonomie d'un appareil déjà vu, prête à partager avec le
    /// comparateur (voir `compare.rs`). `None` tant qu'aucun mois n'est mesuré.
    pub fn autonomy_share(&self, id: &str) -> Option<crate::compare::Share> {
        let device = self
            .known_devices()
            .into_iter()
            .find(|d| d.device.id == id)?
            .device;
        let store = self.health.lock().unwrap();
        let months = store.health.months(id)?;
        let health = store.health.views().get(id).and_then(|v| v.health);
        crate::compare::share_for(&device.name, device.kind, &device.source, months, health)
    }

    /// Oublie la santé d'un appareil.
    pub fn forget_health(&self, id: &str) {
        self.health.lock().unwrap().forget(id);
    }

    /// Remplace les carnets de records (au démarrage).
    pub fn set_records(&self, store: RecordsStore) {
        *self.records.lock().unwrap() = store;
    }

    /// Le JSON des records s'il est temps de l'écrire (`force` : à la fermeture).
    pub fn pending_records_json(&self, force: bool) -> Option<String> {
        self.records.lock().unwrap().take_pending_json(force)
    }

    /// Records de chaque appareil et badges, pour les réglages.
    pub fn records(&self, now: u64) -> RecordsReport {
        self.records.lock().unwrap().report(now)
    }

    /// Oublie les records d'un appareil.
    pub fn forget_records(&self, id: &str) {
        self.records.lock().unwrap().forget(id);
    }

    /// Remplace le registre énergie (au démarrage).
    pub fn set_energy(&self, store: EnergyStore) {
        *self.energy.lock().unwrap() = store;
    }

    /// Le JSON du registre énergie s'il est temps de l'écrire (`force` :
    /// à la fermeture).
    pub fn pending_energy_json(&self, force: bool) -> Option<String> {
        self.energy.lock().unwrap().take_pending_json(force)
    }

    /// Bilan énergie de chaque appareil, pour les réglages. Le type de
    /// chaque appareil (pour sa capacité typique) vient des appareils connus.
    pub fn energy(&self, now: u64) -> BTreeMap<String, EnergyView> {
        let kinds: BTreeMap<String, crate::sources::DeviceKind> = self
            .known_devices()
            .into_iter()
            .map(|k| (k.device.id, k.device.kind))
            .collect();
        self.energy
            .lock()
            .unwrap()
            .energy
            .views(now, |id| kinds.get(id).copied())
    }

    /// Oublie le bilan énergie d'un appareil.
    pub fn forget_energy(&self, id: &str) {
        self.energy.lock().unwrap().forget(id);
    }

    /// Ce qui reste à écrire (à la fermeture de l'appli).
    pub fn pending_history_json(&self) -> Option<String> {
        self.history.lock().unwrap().take_pending_json()
    }

    /// Temps restant de chaque appareil, appris sur son historique
    /// (voir `estimate.rs`). Même ordre que `devices`.
    pub fn estimates(&self, devices: &[Device], now: u64) -> Vec<Estimate> {
        let store = self.history.lock().unwrap();
        devices
            .iter()
            .map(|d| {
                let samples = store.history.samples(&d.id);
                estimate::estimate(d.percent, d.is_charging(), samples, now)
            })
            .collect()
    }

    pub fn history(&self) -> BTreeMap<String, Vec<Sample>> {
        self.history.lock().unwrap().history.snapshot()
    }

    /// Remplace toutes les fiches d'appareils connus (au démarrage).
    pub fn set_known(&self, store: KnownStore) {
        *self.known.lock().unwrap() = store;
    }

    /// Met à jour les appareils connus avec une lecture. Renvoie le JSON à
    /// écrire s'il est temps de le faire (écriture hors du verrou).
    pub fn record_known(&self, devices: &[Device], now: u64) -> Option<String> {
        let mut store = self.known.lock().unwrap();
        if store.record(devices, now) {
            store.take_pending_json()
        } else {
            None
        }
    }

    /// Oublie un appareil. Renvoie le JSON à écrire, s'il y en a un.
    pub fn forget_known(&self, id: &str) -> Option<String> {
        let mut store = self.known.lock().unwrap();
        if store.forget(id) {
            store.take_pending_json()
        } else {
            None
        }
    }

    /// Ce qui reste à écrire (à la fermeture de l'appli).
    pub fn pending_known_json(&self) -> Option<String> {
        self.known.lock().unwrap().take_pending_json()
    }

    /// Les places du widget (voir `KnownDevices::slots`), passées à `f`
    /// sans recopier les fiches.
    pub fn with_widget_slots<R>(&self, connected: &[Device], f: impl FnOnce(&[Slot]) -> R) -> R {
        let store = self.known.lock().unwrap();
        f(&store.known.slots(connected))
    }

    /// Tous les appareils déjà vus, connectés ou non.
    /// Note les temps de réponse et absences d'une lecture.
    pub fn record_links(&self, reads: &[SourceRead], now: u64, interval_secs: u64, active: bool) {
        self.links
            .lock()
            .unwrap()
            .observe(reads, now, interval_secs, active);
    }

    /// Qualité de connexion de chaque appareil suivi, et début des mesures.
    pub fn links(&self) -> (Vec<LinkView>, Option<u64>) {
        let links = self.links.lock().unwrap();
        (links.views(), links.since())
    }

    pub fn known_devices(&self) -> Vec<KnownDeviceView> {
        let connected = self.devices();
        self.known.lock().unwrap().known.views(&connected)
    }

    /// État de la garantie des appareils dont on connaît la date d'achat.
    pub fn warranties(&self, now: u64) -> BTreeMap<String, WarrantyView> {
        let health = self.health();
        let today = (now / 86_400) as i64;
        self.settings()
            .purchases
            .iter()
            .filter_map(|(id, purchase)| {
                let score = health.get(id).and_then(|h| h.health);
                Some((id.clone(), warranty::status(purchase, score, today)?))
            })
            .collect()
    }

    pub fn set_warranty_sent(&self, sent: warranty::Sent) {
        *self.warranty_sent.lock().unwrap() = sent;
    }

    /// Note une alerte de garantie. Renvoie de quoi l'écrire si elle est
    /// nouvelle, `None` si elle a déjà été envoyée.
    pub fn mark_warranty_sent(&self, key: String) -> Option<warranty::Sent> {
        let mut sent = self.warranty_sent.lock().unwrap();
        if sent.notified.contains(&key) {
            return None;
        }
        sent.notified.push(key);
        Some(sent.clone())
    }

    pub fn last_report(&self) -> Option<String> {
        self.last_report.lock().unwrap().clone()
    }

    pub fn set_last_report(&self, key: Option<String>) {
        *self.last_report.lock().unwrap() = key;
    }

    /// La semaine de chaque appareil qui a servi, du plus utilisé au moins
    /// utilisé (voir `report.rs`).
    pub fn week_report(&self, now: u64) -> Vec<DeviceWeek> {
        let store = self.history.lock().unwrap();
        let mut weeks: Vec<DeviceWeek> = store
            .history
            .snapshot()
            .iter()
            .filter_map(|(id, samples)| report::device_week(id, samples, now))
            .collect();
        weeks.sort_by(|a, b| b.used_hours.total_cmp(&a.used_hours));
        weeks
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
