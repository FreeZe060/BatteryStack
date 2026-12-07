//! Les appareils déjà vus : BatteryStack s'en souvient même quand ils sont
//! éteints ou débranchés, pour les afficher « Non connecté » avec leur
//! dernière batterie connue et l'heure à laquelle on les a vus.
//!
//! ## Rester léger
//!
//! - En mémoire, la fiche de chaque appareil est mise à jour à chaque lecture
//!   (dernier pourcentage, dernière fois vu).
//! - Sur le disque, on n'écrit tout de suite que si un appareil apparaît pour
//!   la première fois (ou change de nom) ; le reste attend au plus 15 minutes,
//!   et une dernière écriture a lieu en quittant l'appli.
//! - Un appareil ne revient jamais tout seul après « Oublier » : il faut
//!   qu'il soit à nouveau détecté.
//!
//! Emplacement : `%APPDATA%\fr.freeze060.batterystack\known-devices.json`.
//!
//! Comme pour l'historique, la logique est pure et testée ; seuls `load` et
//! `save` touchent au disque.

use crate::sources::{Device, DeviceKind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

/// Écart minimal entre deux écritures « non urgentes » du fichier.
pub const SAVE_EVERY: Duration = Duration::from_secs(15 * 60);

const FILE_NAME: &str = "known-devices.json";

/// La fiche d'un appareil déjà vu, telle qu'elle est écrite sur le disque.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KnownDevice {
    pub id: String,
    pub name: String,
    /// Une `String` et pas un `&'static str` comme dans `Device` : relue
    /// depuis le fichier, elle doit posséder son texte.
    pub source: String,
    pub kind: DeviceKind,
    /// Dernier pourcentage lu.
    pub percent: u8,
    /// Dernier état de charge connu (`None` : la source ne sait pas).
    pub charging: Option<bool>,
    /// Première et dernière lecture, en secondes Unix.
    pub first_seen: u64,
    pub last_seen: u64,
}

/// Ce que reçoit le front : la fiche, plus « connecté en ce moment ? ».
/// `#[serde(flatten)]` met les champs de la fiche au même niveau que
/// `connected` dans le JSON (comme `{ ...fiche, connected }` en JS).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KnownDeviceView {
    #[serde(flatten)]
    pub device: KnownDevice,
    pub connected: bool,
}

/// Une place du widget : un appareil connecté (sa lecture du moment) ou
/// déconnecté (sa fiche).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Slot<'a> {
    Connected(&'a Device),
    Offline(&'a KnownDevice),
}

impl<'a> Slot<'a> {
    pub fn id(&self) -> &'a str {
        match self {
            Slot::Connected(d) => &d.id,
            Slot::Offline(k) => &k.id,
        }
    }
}

/// Toutes les fiches, rangées par identifiant.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct KnownDevices {
    devices: BTreeMap<String, KnownDevice>,
}

/// Ce qu'une lecture a changé.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Change {
    /// Quelque chose a bougé (à écrire un jour).
    pub changed: bool,
    /// Un nouvel appareil, ou un appareil renommé : à écrire tout de suite,
    /// pour ne pas le perdre si l'appli est coupée net.
    pub urgent: bool,
}

impl KnownDevices {
    /// Met à jour les fiches avec une lecture (les appareils connectés).
    pub fn record(&mut self, devices: &[Device], now: u64) -> Change {
        let mut change = Change::default();
        for device in devices {
            match self.devices.get_mut(&device.id) {
                None => {
                    self.devices.insert(
                        device.id.clone(),
                        KnownDevice {
                            id: device.id.clone(),
                            name: device.name.clone(),
                            source: device.source.to_string(),
                            kind: device.kind,
                            percent: device.percent,
                            charging: device.charging,
                            first_seen: now,
                            last_seen: now,
                        },
                    );
                    change.changed = true;
                    change.urgent = true;
                }
                Some(known) => {
                    if known.name != device.name || known.kind != device.kind {
                        known.name = device.name.clone();
                        known.kind = device.kind;
                        change.urgent = true;
                    }
                    known.source = device.source.to_string();
                    known.percent = device.percent;
                    known.charging = device.charging;
                    known.last_seen = now;
                    change.changed = true;
                }
            }
        }
        change
    }

    /// Oublie un appareil. Renvoie `true` s'il était connu.
    pub fn forget(&mut self, id: &str) -> bool {
        self.devices.remove(id).is_some()
    }

    /// Toutes les fiches, avec leur état de connexion : d'abord les
    /// appareils connectés (par nom), puis les autres, du plus récemment vu
    /// au plus ancien.
    pub fn views(&self, connected: &[Device]) -> Vec<KnownDeviceView> {
        let mut views: Vec<KnownDeviceView> = self
            .devices
            .values()
            .map(|device| KnownDeviceView {
                connected: connected.iter().any(|d| d.id == device.id),
                device: device.clone(),
            })
            .collect();
        views.sort_by(|a, b| {
            // `then_with` : critère suivant en cas d'égalité.
            b.connected.cmp(&a.connected).then_with(|| {
                if a.connected {
                    a.device
                        .name
                        .to_lowercase()
                        .cmp(&b.device.name.to_lowercase())
                } else {
                    b.device.last_seen.cmp(&a.device.last_seen)
                }
            })
        });
        views
    }

    /// Les appareils du widget, chacun à une place fixe : dans l'ordre où
    /// BatteryStack les a découverts. Un appareil qui s'éteint garde donc
    /// sa place (affiché « déconnecté »), et rien ne bouge quand il revient.
    /// Un appareil connecté pas encore enregistré (ne devrait pas arriver :
    /// `record` passe avant) se met à la fin.
    pub fn slots<'a>(&'a self, connected: &'a [Device]) -> Vec<Slot<'a>> {
        let mut known: Vec<&KnownDevice> = self.devices.values().collect();
        known.sort_by(|a, b| {
            a.first_seen
                .cmp(&b.first_seen)
                .then_with(|| a.id.cmp(&b.id))
        });
        let mut slots: Vec<Slot> = known
            .into_iter()
            .map(|k| match connected.iter().find(|d| d.id == k.id) {
                Some(d) => Slot::Connected(d),
                None => Slot::Offline(k),
            })
            .collect();
        for d in connected {
            if !self.devices.contains_key(&d.id) {
                slots.push(Slot::Connected(d));
            }
        }
        slots
    }

    /// Ajoute une fiche telle quelle (appareils de démonstration).
    pub fn insert(&mut self, device: KnownDevice) {
        self.devices.insert(device.id.clone(), device);
    }
}

/// Les fiches + ce qu'il faut pour les écrire au bon moment.
/// Enregistré dans `AppState`, derrière un `Mutex`.
#[derive(Debug, Default)]
pub struct KnownStore {
    pub known: KnownDevices,
    dirty: bool,
    last_save: Option<Instant>,
    /// En mode démo, on ne touche pas au vrai fichier.
    in_memory_only: bool,
}

impl KnownStore {
    pub fn new(known: KnownDevices, in_memory_only: bool) -> Self {
        KnownStore {
            known,
            in_memory_only,
            ..Default::default()
        }
    }

    /// Enregistre une lecture et dit s'il est temps d'écrire le fichier.
    pub fn record(&mut self, devices: &[Device], now: u64) -> bool {
        let change = self.known.record(devices, now);
        if change.changed {
            self.dirty = true;
        }
        !self.in_memory_only
            && self.dirty
            && (change.urgent
                || match self.last_save {
                    None => true,
                    Some(t) => t.elapsed() >= SAVE_EVERY,
                })
    }

    /// Oublie un appareil. Renvoie `true` s'il faut écrire le fichier.
    pub fn forget(&mut self, id: &str) -> bool {
        if self.known.forget(id) {
            self.dirty = true;
            return !self.in_memory_only;
        }
        false
    }

    /// Le JSON à écrire si des changements sont en attente (`None` sinon).
    pub fn take_pending_json(&mut self) -> Option<String> {
        if self.in_memory_only || !self.dirty {
            return None;
        }
        self.dirty = false;
        self.last_save = Some(Instant::now());
        serde_json::to_string_pretty(&self.known).ok()
    }
}

fn known_path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join(FILE_NAME))
}

/// Charge les fiches. Fichier absent ou abîmé → aucune fiche : l'appli
/// réapprendra les appareils à la prochaine lecture.
pub fn load(app: &AppHandle) -> KnownDevices {
    known_path(app)
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default()
}

/// Écrit le fichier (fichier temporaire puis renommage, comme l'historique :
/// une coupure au milieu laisse l'ancien fichier intact).
pub fn save(app: &AppHandle, json: &str) {
    let Some(path) = known_path(app) else {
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

    fn device(id: &str, name: &str, percent: u8) -> Device {
        Device {
            id: id.into(),
            name: name.into(),
            percent,
            source: "test",
            kind: DeviceKind::Mouse,
            charging: Some(false),
        }
    }

    #[test]
    fn un_appareil_disparu_reste_connu_avec_sa_derniere_batterie() {
        let mut k = KnownDevices::default();
        k.record(&[device("souris", "Souris", 64)], 100);
        k.record(&[], 200);
        let views = k.views(&[]);
        assert_eq!(views.len(), 1);
        assert!(!views[0].connected);
        assert_eq!(views[0].device.percent, 64);
        assert_eq!(views[0].device.last_seen, 100);
    }

    #[test]
    fn le_widget_garde_la_place_d_un_appareil_deconnecte() {
        let mut k = KnownDevices::default();
        k.record(&[device("z-casque", "Casque", 40)], 100);
        k.record(&[device("a-souris", "Souris", 70)], 200);
        let both = [
            device("z-casque", "Casque", 39),
            device("a-souris", "Souris", 69),
        ];
        // Ordre de découverte, pas ordre alphabétique ni ordre de lecture.
        let ids: Vec<&str> = k.slots(&both).iter().map(|s| s.id()).collect();
        assert_eq!(ids, ["z-casque", "a-souris"]);
        // Le casque s'éteint : il reste en première place, déconnecté.
        let souris = [device("a-souris", "Souris", 69)];
        let slots = k.slots(&souris);
        assert!(matches!(slots[0], Slot::Offline(c) if c.id == "z-casque"));
        assert!(matches!(slots[1], Slot::Connected(s) if s.id == "a-souris"));
    }

    #[test]
    fn un_appareil_inconnu_se_met_a_la_fin_du_widget() {
        let mut k = KnownDevices::default();
        k.record(&[device("souris", "Souris", 70)], 100);
        let now = [
            device("clavier", "Clavier", 50),
            device("souris", "Souris", 70),
        ];
        let ids: Vec<&str> = k.slots(&now).iter().map(|s| s.id()).collect();
        assert_eq!(ids, ["souris", "clavier"]);
        // Oublié : il disparaît du widget.
        k.forget("souris");
        assert!(k.slots(&[]).is_empty());
    }

    #[test]
    fn un_nouvel_appareil_est_urgent_une_mise_a_jour_non() {
        let mut k = KnownDevices::default();
        let first = k.record(&[device("souris", "Souris", 64)], 100);
        assert!(first.changed && first.urgent);
        let again = k.record(&[device("souris", "Souris", 63)], 160);
        assert!(again.changed && !again.urgent);
        let renamed = k.record(&[device("souris", "Ma souris", 63)], 220);
        assert!(renamed.urgent);
        assert_eq!(k.views(&[])[0].device.first_seen, 100);
    }

    #[test]
    fn connectes_d_abord_puis_du_plus_recent_au_plus_ancien() {
        let mut k = KnownDevices::default();
        k.record(&[device("a", "Ancien", 50)], 100);
        k.record(&[device("r", "Récent", 50)], 200);
        let casque = device("c", "Casque", 80);
        k.record(std::slice::from_ref(&casque), 300);
        let order: Vec<(String, bool)> = k
            .views(&[casque])
            .into_iter()
            .map(|v| (v.device.id, v.connected))
            .collect();
        assert_eq!(
            order,
            vec![
                ("c".to_string(), true),
                ("r".to_string(), false),
                ("a".to_string(), false)
            ]
        );
    }

    #[test]
    fn oublier_retire_la_fiche() {
        let mut store = KnownStore::default();
        store.record(&[device("souris", "Souris", 64)], 100);
        assert!(store.forget("souris"));
        assert!(!store.forget("souris"));
        assert!(store.known.views(&[]).is_empty());
    }

    #[test]
    fn ecriture_immediate_pour_un_nouvel_appareil_sinon_toutes_les_15_minutes() {
        let mut store = KnownStore::default();
        assert!(store.record(&[device("souris", "Souris", 64)], 0));
        assert!(store.take_pending_json().is_some());
        // Simple mise à jour juste après : on attend.
        assert!(!store.record(&[device("souris", "Souris", 63)], 60));
        // Nouvel appareil : on écrit tout de suite.
        assert!(store.record(
            &[
                device("souris", "Souris", 63),
                device("casque", "Casque", 90)
            ],
            120
        ));
        assert!(store.take_pending_json().is_some());
        assert!(store.take_pending_json().is_none());
    }

    #[test]
    fn le_mode_demo_n_ecrit_jamais() {
        let mut store = KnownStore::new(KnownDevices::default(), true);
        assert!(!store.record(&[device("souris", "Souris", 64)], 0));
        assert!(!store.forget("souris"));
        assert!(store.take_pending_json().is_none());
    }

    #[test]
    fn le_fichier_se_relit() {
        let mut k = KnownDevices::default();
        k.record(&[device("souris", "Souris", 64)], 100);
        let json = serde_json::to_string(&k).unwrap();
        let back: KnownDevices = serde_json::from_str(&json).unwrap();
        assert_eq!(back, k);
    }

    #[test]
    fn la_vue_est_a_plat_en_camel_case() {
        let mut k = KnownDevices::default();
        k.record(&[device("souris", "Souris", 64)], 100);
        let json = serde_json::to_value(&k.views(&[])[0]).unwrap();
        assert_eq!(json["lastSeen"], 100);
        assert_eq!(json["connected"], false);
        assert_eq!(json["kind"], "mouse");
    }
}
