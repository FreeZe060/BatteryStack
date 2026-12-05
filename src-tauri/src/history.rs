//! Historique de la batterie sur 7 jours, pour tracer une petite courbe par
//! appareil dans les réglages (et repérer une batterie qui s'use).
//!
//! ## Rester léger
//!
//! - On n'ajoute un point que si quelque chose a changé (pourcentage, état
//!   de charge), ou au plus tard toutes les 30 minutes pour que la courbe
//!   reste continue. Une batterie qui ne bouge pas coûte 48 points par jour.
//! - Les points de plus de 7 jours sont supprimés à chaque ajout.
//! - Le fichier est un JSON compact : chaque point est un petit tableau
//!   `[horodatage, pourcentage, en_charge]`, environ 18 octets. Une semaine
//!   pour trois appareils pèse quelques dizaines de Ko au plus.
//! - On n'écrit sur le disque qu'au plus toutes les 15 minutes, et une
//!   dernière fois en quittant l'appli : le disque reste en veille.
//!
//! Emplacement : `%APPDATA%\fr.freeze060.batterystack\history.json`.
//!
//! La logique (ajout, purge) est pure et testée ; seuls `load` et `save`
//! touchent au disque.

use crate::sources::Device;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};

/// Durée conservée.
pub const RETENTION_SECS: u64 = 7 * 24 * 3600;
/// Écart maximal entre deux points d'un appareil dont la batterie ne bouge pas.
pub const KEEPALIVE_SECS: u64 = 30 * 60;
/// Écart minimal entre deux écritures du fichier.
pub const SAVE_EVERY: Duration = Duration::from_secs(15 * 60);

const FILE_NAME: &str = "history.json";

/// Un point de la courbe : `(horodatage Unix en secondes, pourcentage, en charge)`.
///
/// Une « tuple struct » (struct sans noms de champs) est écrite par serde
/// comme un tableau JSON `[1733150000, 82, 1]` : bien plus court qu'un objet
/// `{"time": …, "percent": …}` répété des centaines de fois.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sample(pub u64, pub u8, pub u8);

impl Sample {
    pub fn time(&self) -> u64 {
        self.0
    }
    pub fn percent(&self) -> u8 {
        self.1
    }
    pub fn charging(&self) -> bool {
        self.2 == 1
    }
}

/// Les points de chaque appareil, rangés par identifiant.
///
/// `#[serde(transparent)]` : le JSON est directement le dictionnaire
/// `{ "razer:naga-v3-pro": [[…], […]] }`, sans enveloppe autour.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct History {
    devices: BTreeMap<String, Vec<Sample>>,
}

impl History {
    /// Ajoute une lecture. Renvoie `true` si l'historique a changé.
    pub fn record(&mut self, devices: &[Device], now: u64) -> bool {
        let mut changed = self.purge(now);
        for device in devices {
            let sample = Sample(now, device.percent, u8::from(device.is_charging()));
            // `entry(..).or_default()` : la liste de l'appareil, créée vide
            // s'il n'en a pas encore (comme `map[id] ??= []` en JS).
            let samples = self.devices.entry(device.id.clone()).or_default();
            let worth_it = match samples.last() {
                None => true,
                Some(last) => {
                    last.percent() != sample.percent()
                        || last.charging() != sample.charging()
                        || now >= last.time() + KEEPALIVE_SECS
                }
            };
            if worth_it {
                samples.push(sample);
                changed = true;
            }
        }
        changed
    }

    /// Retire les points de plus de 7 jours, et les appareils qui n'en ont
    /// plus. Renvoie `true` si quelque chose a été retiré.
    fn purge(&mut self, now: u64) -> bool {
        let oldest = now.saturating_sub(RETENTION_SECS);
        let before: usize = self.devices.values().map(Vec::len).sum();
        for samples in self.devices.values_mut() {
            // Les points sont dans l'ordre : il suffit de couper le début.
            let keep_from = samples.partition_point(|s| s.time() < oldest);
            samples.drain(..keep_from);
        }
        self.devices.retain(|_, samples| !samples.is_empty());
        let after: usize = self.devices.values().map(Vec::len).sum();
        after != before
    }

    /// Les points d'un appareil (vide s'il n'en a pas), sans copie.
    pub fn samples(&self, id: &str) -> &[Sample] {
        self.devices.get(id).map(Vec::as_slice).unwrap_or(&[])
    }

    /// Copie de tout l'historique, pour l'envoyer au front.
    pub fn snapshot(&self) -> BTreeMap<String, Vec<Sample>> {
        self.devices.clone()
    }

    /// Remplace les points d'un appareil (historique de démonstration).
    pub fn insert(&mut self, id: &str, samples: Vec<Sample>) {
        self.devices.insert(id.to_string(), samples);
    }
}

/// Historique + ce qu'il faut pour l'écrire au bon moment.
/// Enregistré dans `AppState`, derrière un `Mutex`.
#[derive(Debug, Default)]
pub struct HistoryStore {
    pub history: History,
    /// Des points n'ont pas encore été écrits sur le disque.
    dirty: bool,
    last_save: Option<Instant>,
    /// En mode démo, on ne touche pas au vrai fichier.
    pub in_memory_only: bool,
}

impl HistoryStore {
    /// `in_memory_only` : ne jamais écrire sur le disque (mode démo).
    pub fn new(history: History, in_memory_only: bool) -> Self {
        HistoryStore {
            history,
            in_memory_only,
            ..Default::default()
        }
    }

    /// Ajoute une lecture et dit s'il est temps d'écrire le fichier.
    pub fn record(&mut self, devices: &[Device], now: u64) -> bool {
        if self.history.record(devices, now) {
            self.dirty = true;
        }
        self.should_save()
    }

    fn should_save(&self) -> bool {
        !self.in_memory_only
            && self.dirty
            && match self.last_save {
                None => true,
                Some(t) => t.elapsed() >= SAVE_EVERY,
            }
    }

    /// Le JSON à écrire si des points sont en attente (`None` sinon).
    /// Marque l'historique comme enregistré.
    pub fn take_pending_json(&mut self) -> Option<String> {
        if self.in_memory_only || !self.dirty {
            return None;
        }
        self.dirty = false;
        self.last_save = Some(Instant::now());
        serde_json::to_string(&self.history).ok()
    }
}

/// Heure actuelle en secondes depuis le 1er janvier 1970 (« timestamp Unix »).
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn history_path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join(FILE_NAME))
}

/// Charge l'historique. Fichier absent ou abîmé → historique vide : on
/// perd la courbe, pas l'appli.
pub fn load(app: &AppHandle) -> History {
    history_path(app)
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default()
}

/// Écrit le fichier. On écrit d'abord un fichier temporaire, puis on le
/// renomme : si l'appli est coupée au milieu, l'ancien fichier reste intact.
pub fn save(app: &AppHandle, json: &str) {
    let Some(path) = history_path(app) else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, json).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::DeviceKind;

    const DAY: u64 = 24 * 3600;

    fn device(percent: u8, charging: bool) -> Device {
        Device {
            id: "souris".into(),
            name: "Souris".into(),
            percent,
            source: "test",
            kind: DeviceKind::Mouse,
            charging: Some(charging),
        }
    }

    fn points(history: &History) -> Vec<Sample> {
        history.snapshot().remove("souris").unwrap_or_default()
    }

    #[test]
    fn un_point_par_changement_seulement() {
        let mut h = History::default();
        assert!(h.record(&[device(80, false)], 1000));
        // Même valeur une minute plus tard : rien à ajouter.
        assert!(!h.record(&[device(80, false)], 1060));
        assert!(h.record(&[device(79, false)], 1120));
        // Branché : l'état de charge change, nouveau point.
        assert!(h.record(&[device(79, true)], 1180));
        assert_eq!(points(&h).len(), 3);
    }

    #[test]
    fn un_point_toutes_les_30_minutes_si_rien_ne_bouge() {
        let mut h = History::default();
        h.record(&[device(50, false)], 0);
        assert!(!h.record(&[device(50, false)], KEEPALIVE_SECS - 1));
        assert!(h.record(&[device(50, false)], KEEPALIVE_SECS));
    }

    #[test]
    fn les_points_de_plus_de_7_jours_sont_purges() {
        let mut h = History::default();
        h.record(&[device(90, false)], 0);
        h.record(&[device(60, false)], 3 * DAY);
        h.record(&[device(30, false)], 8 * DAY);
        let kept: Vec<u64> = points(&h).iter().map(Sample::time).collect();
        assert_eq!(kept, vec![3 * DAY, 8 * DAY]);
    }

    #[test]
    fn un_appareil_disparu_depuis_7_jours_est_oublie() {
        let mut h = History::default();
        h.record(&[device(90, false)], 0);
        h.record(&[], 8 * DAY);
        assert!(h.snapshot().is_empty());
    }

    #[test]
    fn le_json_est_compact() {
        let mut h = History::default();
        h.record(&[device(82, true)], 1_733_150_000);
        let json = serde_json::to_string(&h).unwrap();
        assert_eq!(json, r#"{"souris":[[1733150000,82,1]]}"#);
        let back: History = serde_json::from_str(&json).unwrap();
        assert_eq!(back, h);
    }

    #[test]
    fn ecrit_au_plus_toutes_les_15_minutes() {
        let mut store = HistoryStore::default();
        // Première lecture : rien n'a encore été écrit, on écrit.
        assert!(store.record(&[device(80, false)], 0));
        assert!(store.take_pending_json().is_some());
        // Nouveau point juste après : on attend.
        assert!(!store.record(&[device(79, false)], 60));
        // Mais en quittant, on récupère bien ce qui reste.
        assert!(store.take_pending_json().is_some());
        assert!(store.take_pending_json().is_none());
    }

    #[test]
    fn le_mode_demo_n_ecrit_jamais() {
        let mut store = HistoryStore::new(History::default(), true);
        assert!(!store.record(&[device(80, false)], 0));
        assert!(store.take_pending_json().is_none());
    }
}
