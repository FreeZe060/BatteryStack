//! Le journal de chaque appareil, écrit tout seul.
//!
//! « 12 mars : nouvelle souris », « firmware mis à jour (v1.02 → v1.04) »,
//! « de retour après 3 semaines », « batterie remplacée » : BatteryStack note
//! ce qui arrive à chaque appareil sans que l'utilisateur ne saisisse rien.
//!
//! ## D'où viennent les entrées
//!
//! - **Nouvel appareil** : première lecture d'un identifiant inconnu. Au
//!   premier lancement de cette version, les appareils déjà connus
//!   (`known-devices.json`) reçoivent leur entrée à la date où on les a vus
//!   la première fois.
//! - **Renommé** : le nom lu change (Bluetooth renommé dans Windows).
//! - **Firmware mis à jour** : la version notée par la source (voir
//!   `firmware.rs`) diffère de la dernière connue.
//! - **De retour** : l'appareil n'avait pas été vu depuis au moins 7 jours.
//! - **Batterie remplacée (probable)** : déduite du registre de santé
//!   (`health.rs`), pas écrite dans le fichier. Un mois dont l'autonomie par
//!   charge bondit d'au moins 30 % alors que la batterie était fatiguée
//!   (≤ 80 % de sa meilleure autonomie) : on ne voit pas d'autre explication.
//!   Elle est donc recalculée à chaque fois, et disparaît si le registre
//!   oublie ces mois-là.
//!
//! ## Le fichier
//!
//! `journal.json`, à côté des autres. Il garde aussi, par appareil, le
//! dernier nom, la dernière version de firmware et la dernière lecture, pour
//! repérer les changements d'une session à l'autre. Écriture immédiate pour
//! une nouvelle entrée, sinon au plus toutes les 15 minutes et en quittant.
//! Au plus [`MAX_ENTRIES`] entrées par appareil : les plus anciennes partent
//! d'abord, sauf « Nouvel appareil » qu'on garde toujours.
//!
//! La logique est pure et testée ; seuls `load`, `save` et les commandes
//! touchent au disque et à Tauri.

use crate::health::HealthView;
use crate::known::KnownDeviceView;
use crate::sources::Device;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

const FILE_NAME: &str = "journal.json";
/// Écart minimal entre deux écritures « non urgentes ».
const SAVE_EVERY: Duration = Duration::from_secs(15 * 60);
/// Absence à partir de laquelle un retour mérite une entrée.
const RETURN_AFTER_SECS: u64 = 7 * 24 * 3600;
/// Entrées gardées par appareil.
pub const MAX_ENTRIES: usize = 100;
/// Bond d'autonomie et usure minimale pour conclure à une batterie neuve.
const REPLACED_JUMP: f64 = 1.3;
const REPLACED_WORN: f64 = 0.8;

/// Ce qui est arrivé. En JSON : `{ "at": 1765000000, "type": "firmware",
/// "from": "v1.02", "to": "v1.04" }` (le type à côté de la date).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Event {
    /// Première lecture. `firmware` : la version à ce moment-là, si connue.
    Added {
        name: String,
        firmware: Option<String>,
    },
    Renamed {
        from: String,
        to: String,
    },
    Firmware {
        from: String,
        to: String,
    },
    /// Revu après `days` jours d'absence.
    Returned {
        days: u32,
    },
    /// Déduite de la santé : autonomie par charge avant et après, en heures.
    BatteryReplaced {
        before_hours: f64,
        after_hours: f64,
    },
}

/// Une entrée du journal : une date (secondes Unix) et ce qui est arrivé.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub at: u64,
    #[serde(flatten)]
    pub event: Event,
}

/// Le journal d'un appareil, et ce qu'il faut pour repérer les changements.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceLog {
    pub name: String,
    #[serde(default)]
    pub firmware: Option<String>,
    pub last_seen: u64,
    /// Du plus ancien au plus récent.
    #[serde(default)]
    pub entries: Vec<Entry>,
}

/// Tous les journaux, par identifiant d'appareil.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Journal {
    devices: BTreeMap<String, DeviceLog>,
}

impl Journal {
    /// Premier lancement : une entrée « Nouvel appareil » pour chaque
    /// appareil déjà connu, à la date où on l'a vu la première fois.
    pub fn from_known(known: &[KnownDeviceView]) -> Self {
        let mut journal = Journal::default();
        for view in known {
            let d = &view.device;
            journal.devices.insert(
                d.id.clone(),
                DeviceLog {
                    name: d.name.clone(),
                    firmware: None,
                    last_seen: d.last_seen,
                    entries: vec![Entry {
                        at: d.first_seen,
                        event: Event::Added {
                            name: d.name.clone(),
                            firmware: None,
                        },
                    }],
                },
            );
        }
        journal
    }

    /// Prend en compte une lecture. `firmware` donne la version connue d'un
    /// identifiant (voir `firmware::get`). Renvoie ce qui a changé.
    pub fn observe(
        &mut self,
        devices: &[Device],
        firmware: impl Fn(&str) -> Option<String>,
        now: u64,
    ) -> Change {
        let mut change = Change::default();
        for device in devices {
            let version = firmware(&device.id);
            let Some(log) = self.devices.get_mut(&device.id) else {
                self.devices.insert(
                    device.id.clone(),
                    DeviceLog {
                        name: device.name.clone(),
                        firmware: version.clone(),
                        last_seen: now,
                        entries: vec![Entry {
                            at: now,
                            event: Event::Added {
                                name: device.name.clone(),
                                firmware: version,
                            },
                        }],
                    },
                );
                change.new_entry = true;
                continue;
            };
            let mut push = |event: Event| {
                log.entries.push(Entry { at: now, event });
                change.new_entry = true;
            };
            let away = now.saturating_sub(log.last_seen);
            if away >= RETURN_AFTER_SECS {
                push(Event::Returned {
                    days: (away / 86_400) as u32,
                });
            }
            if log.name != device.name {
                push(Event::Renamed {
                    from: log.name.clone(),
                    to: device.name.clone(),
                });
            }
            match (&log.firmware, &version) {
                (Some(before), Some(after)) if before != after => push(Event::Firmware {
                    from: before.clone(),
                    to: after.clone(),
                }),
                _ => {}
            }
            log.name = device.name.clone();
            // Une version inconnue cette fois-ci ne fait pas oublier l'ancienne.
            if version.is_some() {
                log.firmware = version;
            }
            log.last_seen = now;
            trim(&mut log.entries);
            change.changed = true;
        }
        change.changed |= change.new_entry;
        change
    }

    /// Oublie un appareil (bouton « Oublier »).
    pub fn forget(&mut self, id: &str) -> bool {
        self.devices.remove(id).is_some()
    }

    /// Ajoute un journal tel quel (démonstration).
    pub fn insert(&mut self, id: &str, log: DeviceLog) {
        self.devices.insert(id.to_string(), log);
    }

    /// Les entrées de chaque appareil, avec celles déduites de la santé,
    /// de la plus récente à la plus ancienne.
    pub fn views(&self, health: &BTreeMap<String, HealthView>) -> BTreeMap<String, Vec<Entry>> {
        let mut views: BTreeMap<String, Vec<Entry>> = self
            .devices
            .iter()
            .map(|(id, log)| (id.clone(), log.entries.clone()))
            .collect();
        for (id, view) in health {
            if let Some(entries) = views.get_mut(id) {
                entries.extend(battery_replacements(view));
            }
        }
        for entries in views.values_mut() {
            // Tri stable : à date égale, l'ordre d'arrivée est gardé.
            entries.sort_by_key(|e| std::cmp::Reverse(e.at));
        }
        views
    }
}

/// Ce qu'une lecture a changé.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Change {
    /// Quelque chose a bougé (dernière lecture, au moins).
    pub changed: bool,
    /// Une nouvelle entrée : à écrire tout de suite.
    pub new_entry: bool,
}

/// Garde au plus `MAX_ENTRIES` entrées, sans jamais perdre la première
/// (« Nouvel appareil », la date d'arrivée).
fn trim(entries: &mut Vec<Entry>) {
    while entries.len() > MAX_ENTRIES {
        entries.remove(1);
    }
}

/// Les remplacements de batterie probables, d'après la santé mois par mois.
pub fn battery_replacements(view: &HealthView) -> Vec<Entry> {
    let mut found = Vec::new();
    // Meilleure autonomie de la batterie actuelle, et mois mesuré précédent.
    let mut best: Option<f64> = None;
    let mut previous: Option<f64> = None;
    for month in &view.months {
        let Some(hours) = month.hours_per_charge else {
            continue;
        };
        if let (Some(before), Some(top)) = (previous, best) {
            if hours >= before * REPLACED_JUMP && before <= top * REPLACED_WORN {
                if let Some(at) = month_start(&month.month) {
                    found.push(Entry {
                        at,
                        event: Event::BatteryReplaced {
                            before_hours: before,
                            after_hours: hours,
                        },
                    });
                }
                // Nouvelle batterie : on repart de zéro pour la suivante.
                best = Some(hours);
                previous = Some(hours);
                continue;
            }
        }
        best = Some(best.map_or(hours, |b| b.max(hours)));
        previous = Some(hours);
    }
    found
}

/// Premier jour d'un mois `"AAAA-MM"`, à minuit UTC, en secondes Unix.
fn month_start(key: &str) -> Option<u64> {
    let (year, month) = key.split_once('-')?;
    let (year, month): (i64, i64) = (year.parse().ok()?, month.parse().ok()?);
    if !(1..=12).contains(&month) {
        return None;
    }
    // « days_from_civil » de Howard Hinnant (domaine public), le pendant de
    // `year_month` dans health.rs.
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    u64::try_from(days * 86_400).ok()
}

/// Le journal + ce qu'il faut pour l'écrire au bon moment.
#[derive(Debug, Default)]
pub struct JournalStore {
    pub journal: Journal,
    dirty: bool,
    last_save: Option<Instant>,
    /// En mode démo, on ne touche pas au vrai fichier.
    in_memory_only: bool,
}

impl JournalStore {
    pub fn new(journal: Journal, in_memory_only: bool, dirty: bool) -> Self {
        JournalStore {
            journal,
            dirty: dirty && !in_memory_only,
            in_memory_only,
            last_save: None,
        }
    }

    /// Enregistre une lecture ; renvoie le JSON s'il est temps de l'écrire.
    pub fn observe(
        &mut self,
        devices: &[Device],
        firmware: impl Fn(&str) -> Option<String>,
        now: u64,
    ) -> Option<String> {
        let change = self.journal.observe(devices, firmware, now);
        self.dirty |= change.changed;
        let due = change.new_entry
            || match self.last_save {
                None => true,
                Some(t) => t.elapsed() >= SAVE_EVERY,
            };
        if due {
            self.take_pending_json()
        } else {
            None
        }
    }

    pub fn forget(&mut self, id: &str) -> Option<String> {
        if self.journal.forget(id) {
            self.dirty = true;
            return self.take_pending_json();
        }
        None
    }

    /// Le JSON à écrire si des changements attendent (`None` sinon).
    pub fn take_pending_json(&mut self) -> Option<String> {
        if self.in_memory_only || !self.dirty {
            return None;
        }
        self.dirty = false;
        self.last_save = Some(Instant::now());
        serde_json::to_string(&self.journal).ok()
    }
}

/// Le journal, enregistré auprès de Tauri à part d'`AppState`.
#[derive(Default)]
pub struct JournalState(pub Mutex<JournalStore>);

fn journal_path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join(FILE_NAME))
}

/// Charge le journal ; au premier lancement (pas de fichier), le démarre
/// avec les appareils déjà connus ; en mode démo, une histoire inventée.
pub fn init(app: &AppHandle, known: &[KnownDeviceView]) {
    let store = if crate::sources::demo::is_enabled() {
        JournalStore::new(demo_seed(crate::history::now()), true, false)
    } else {
        let loaded = journal_path(app)
            .and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|json| serde_json::from_str::<Journal>(&json).ok());
        match loaded {
            Some(journal) => JournalStore::new(journal, false, false),
            None => JournalStore::new(Journal::from_known(known), false, true),
        }
    };
    *app.state::<JournalState>().0.lock().unwrap() = store;
}

/// Écrit le fichier (temporaire puis renommage, comme les autres).
fn save(app: &AppHandle, json: &str) {
    let Some(path) = journal_path(app) else {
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

/// À chaque lecture (thread de lecture).
pub fn observe(app: &AppHandle, devices: &[Device]) {
    let json = app.state::<JournalState>().0.lock().unwrap().observe(
        devices,
        crate::firmware::get,
        crate::history::now(),
    );
    if let Some(json) = json {
        save(app, &json);
    }
}

/// En quittant : ce qui attend encore.
pub fn flush(app: &AppHandle) {
    let json = app
        .state::<JournalState>()
        .0
        .lock()
        .unwrap()
        .take_pending_json();
    if let Some(json) = json {
        save(app, &json);
    }
}

/// « Oublier » un appareil efface aussi son journal.
pub fn forget(app: &AppHandle, id: &str) {
    let json = app.state::<JournalState>().0.lock().unwrap().forget(id);
    if let Some(json) = json {
        save(app, &json);
    }
}

/// Le journal de chaque appareil, du plus récent au plus ancien.
#[tauri::command]
pub fn get_journal(app: AppHandle) -> BTreeMap<String, Vec<Entry>> {
    let health = app.state::<crate::state::AppState>().health();
    app.state::<JournalState>()
        .0
        .lock()
        .unwrap()
        .journal
        .views(&health)
}

/// Une histoire inventée pour les appareils démo.
fn demo_seed(now: u64) -> Journal {
    const DAY: u64 = 86_400;
    let tr = crate::i18n::tr;
    let log = |name: &str, firmware: &str, last_seen: u64, entries: Vec<Entry>| DeviceLog {
        name: name.to_string(),
        firmware: Some(firmware.to_string()),
        last_seen,
        entries,
    };
    let added = |at: u64, name: &str, firmware: &str| Entry {
        at,
        event: Event::Added {
            name: name.to_string(),
            firmware: Some(firmware.to_string()),
        },
    };
    let mut journal = Journal::default();
    let souris = tr("Souris démo", "Demo mouse");
    journal.insert(
        "demo:souris",
        log(
            souris,
            "v1.04",
            now,
            vec![
                added(now - 400 * DAY, souris, "v1.01"),
                Entry {
                    at: now - 210 * DAY,
                    event: Event::Firmware {
                        from: "v1.01".into(),
                        to: "v1.02".into(),
                    },
                },
                Entry {
                    at: now - 95 * DAY,
                    event: Event::Returned { days: 23 },
                },
                Entry {
                    at: now - 12 * DAY,
                    event: Event::Firmware {
                        from: "v1.02".into(),
                        to: "v1.04".into(),
                    },
                },
            ],
        ),
    );
    let casque = tr("Casque démo", "Demo headset");
    journal.insert(
        "demo:casque",
        log(
            casque,
            "v1.04",
            now,
            vec![
                added(now - 330 * DAY, tr("Casque", "Headset"), "v1.04"),
                Entry {
                    at: now - 329 * DAY,
                    event: Event::Renamed {
                        from: tr("Casque", "Headset").into(),
                        to: casque.into(),
                    },
                },
            ],
        ),
    );
    let clavier = tr("Clavier démo", "Demo keyboard");
    journal.insert(
        "demo:clavier",
        log(
            clavier,
            "2.10",
            now - 26 * 3600,
            vec![
                added(now - 20 * DAY, clavier, "2.10"),
                Entry {
                    at: now - 6 * DAY,
                    event: Event::BatteryReplaced {
                        before_hours: 31.0,
                        after_hours: 52.0,
                    },
                },
            ],
        ),
    );
    journal
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::health::MonthView;
    use crate::sources::DeviceKind;

    fn device(id: &str, name: &str) -> Device {
        Device {
            id: id.into(),
            name: name.into(),
            percent: 50,
            source: "test",
            kind: DeviceKind::Mouse,
            charging: Some(false),
        }
    }

    fn no_firmware(_: &str) -> Option<String> {
        None
    }

    fn kinds(journal: &Journal, id: &str) -> Vec<Event> {
        journal
            .views(&BTreeMap::new())
            .remove(id)
            .unwrap_or_default()
            .into_iter()
            .rev()
            .map(|e| e.event)
            .collect()
    }

    #[test]
    fn un_nouvel_appareil_a_son_entree_avec_son_firmware() {
        let mut j = Journal::default();
        let change = j.observe(&[device("s", "Souris")], |_| Some("v1.0".into()), 100);
        assert!(change.new_entry);
        assert_eq!(
            kinds(&j, "s"),
            vec![Event::Added {
                name: "Souris".into(),
                firmware: Some("v1.0".into())
            }]
        );
        // Lecture suivante identique : rien de nouveau.
        let again = j.observe(&[device("s", "Souris")], |_| Some("v1.0".into()), 160);
        assert!(again.changed && !again.new_entry);
    }

    #[test]
    fn firmware_change_renomme_et_retour() {
        let mut j = Journal::default();
        j.observe(&[device("s", "Souris")], |_| Some("v1.0".into()), 0);
        // Version inconnue une fois : pas d'entrée, l'ancienne est gardée.
        j.observe(&[device("s", "Souris")], no_firmware, 60);
        j.observe(&[device("s", "Souris")], |_| Some("v1.1".into()), 120);
        j.observe(&[device("s", "Ma souris")], |_| Some("v1.1".into()), 180);
        j.observe(
            &[device("s", "Ma souris")],
            |_| Some("v1.1".into()),
            180 + 9 * 86_400,
        );
        let events = kinds(&j, "s");
        assert_eq!(events.len(), 4);
        assert_eq!(
            events[1],
            Event::Firmware {
                from: "v1.0".into(),
                to: "v1.1".into()
            }
        );
        assert_eq!(
            events[2],
            Event::Renamed {
                from: "Souris".into(),
                to: "Ma souris".into()
            }
        );
        assert_eq!(events[3], Event::Returned { days: 9 });
    }

    #[test]
    fn le_journal_garde_toujours_l_arrivee() {
        let mut j = Journal::default();
        j.observe(&[device("s", "A")], no_firmware, 0);
        for i in 1..=(MAX_ENTRIES as u64 + 20) {
            let name = if i % 2 == 0 { "A" } else { "B" };
            j.observe(&[device("s", name)], no_firmware, i);
        }
        let entries = &j.devices["s"].entries;
        assert_eq!(entries.len(), MAX_ENTRIES);
        assert!(matches!(entries[0].event, Event::Added { .. }));
    }

    #[test]
    fn premier_lancement_depuis_les_appareils_connus() {
        let mut known = crate::known::KnownDevices::default();
        known.record(&[device("s", "Souris")], 1000);
        let j = Journal::from_known(&known.views(&[]));
        let entries = j.views(&BTreeMap::new()).remove("s").unwrap();
        assert_eq!(entries[0].at, 1000);
    }

    fn month(key: &str, hours: Option<f64>) -> MonthView {
        MonthView {
            month: key.into(),
            hours_per_charge: hours,
            used_hours: 50.0,
        }
    }

    fn health(months: Vec<MonthView>) -> HealthView {
        HealthView {
            months,
            health: None,
            best_hours: None,
            latest_hours: None,
            forecast: None,
        }
    }

    #[test]
    fn batterie_remplacee_seulement_si_elle_etait_usee() {
        // Usée (30 h pour 50 h au mieux), puis 48 h : remplacée.
        let worn = health(vec![
            month("2026-01", Some(50.0)),
            month("2026-02", Some(42.0)),
            month("2026-03", None),
            month("2026-04", Some(30.0)),
            month("2026-05", Some(48.0)),
        ]);
        let found = battery_replacements(&worn);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].at, month_start("2026-05").unwrap());
        // Un bon mois après un mauvais, batterie encore en forme : non.
        let noisy = health(vec![
            month("2026-01", Some(50.0)),
            month("2026-02", Some(44.0)),
            month("2026-03", Some(58.0)),
        ]);
        assert!(battery_replacements(&noisy).is_empty());
    }

    #[test]
    fn debut_de_mois_en_secondes_unix() {
        assert_eq!(month_start("1970-01"), Some(0));
        assert_eq!(month_start("2026-12"), Some(1_796_083_200));
        assert_eq!(month_start("2024-03"), Some(1_709_251_200));
        assert_eq!(month_start("2026-13"), None);
        assert_eq!(
            crate::health::month_key(month_start("2026-12").unwrap()),
            "2026-12"
        );
    }

    #[test]
    fn le_json_met_le_type_a_cote_de_la_date() {
        let entry = Entry {
            at: 5,
            event: Event::BatteryReplaced {
                before_hours: 30.0,
                after_hours: 48.0,
            },
        };
        let json = serde_json::to_value(&entry).unwrap();
        assert_eq!(json["type"], "batteryReplaced");
        assert_eq!(json["beforeHours"], 30.0);
        assert_eq!(json["at"], 5);
        let back: Entry = serde_json::from_value(json).unwrap();
        assert_eq!(back, entry);
    }

    #[test]
    fn le_mode_demo_n_ecrit_jamais() {
        let mut store = JournalStore::new(Journal::default(), true, true);
        assert!(store
            .observe(&[device("s", "Souris")], no_firmware, 0)
            .is_none());
        assert!(store.forget("s").is_none());
    }

    #[test]
    fn ecriture_immediate_pour_une_nouvelle_entree() {
        let mut store = JournalStore::default();
        assert!(store
            .observe(&[device("s", "Souris")], no_firmware, 0)
            .is_some());
        assert!(store
            .observe(&[device("s", "Souris")], no_firmware, 60)
            .is_none());
        assert!(store
            .observe(&[device("s", "Souris 2")], no_firmware, 120)
            .is_some());
    }
}
