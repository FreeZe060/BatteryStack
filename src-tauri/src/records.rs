//! Records et badges : « 30 jours sans tomber à 0 % », plus longue
//! autonomie sur une charge, heures cumulées…
//!
//! ## Le carnet
//!
//! L'historique (`history.rs`) oublie tout après 7 jours ; un record doit
//! tenir des mois. On tient donc, pour chaque appareil, un petit carnet de
//! compteurs mis à jour à chaque nouveau point de l'historique (comme le
//! registre de santé), gardé dans `records.json` :
//!
//! - **série sans 0 %** : depuis quand l'appareil n'est pas tombé à plat
//!   (0 ou 1 %, hors charge), et la plus longue série terminée ;
//! - **charges** : chaque mise en charge ferme une « décharge » (du moment
//!   où on débranche jusqu'au branchement suivant). Une décharge compte pour
//!   les records si elle a perdu au moins 20 %. On garde la plus longue en
//!   jours du calendrier et la plus longue en heures d'utilisation (deux
//!   points à moins de 40 min d'écart, même règle que le bilan de la semaine) ;
//! - **habitudes** : recharges lancées à 20 % ou plus (bon pour la
//!   batterie), recharges « sur le fil » (entre 2 et 5 %), passages à plat ;
//! - **utilisation** totale, en heures.
//!
//! Une hausse de 5 % ou plus sans charge déclarée compte comme une
//! recharge : certains appareils ne disent pas quand ils chargent.
//!
//! ## Les badges
//!
//! Calculés à la volée sur les carnets, avec trois paliers chacun (bronze,
//! argent, or). Pour les records, c'est le meilleur appareil qui compte ;
//! pour les habitudes et l'utilisation, la somme de tous.
//!
//! La logique est pure et testée ; seuls `load` et `save` touchent au disque.

use crate::history::{History, Sample};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

/// À ce pourcentage ou en dessous, hors charge, l'appareil est à plat.
const FLAT_PERCENT: u8 = 1;
/// Recharge lancée à ce pourcentage ou plus : une recharge « zen ».
const ZEN_PERCENT: u8 = 20;
/// Recharge lancée à ce pourcentage ou moins (mais pas à plat) : « sur le fil ».
const CLOSE_CALL_PERCENT: u8 = 5;
/// Hausse sans charge déclarée qui vaut une recharge.
const SILENT_CHARGE_JUMP: u8 = 5;
/// Une décharge compte pour les records à partir de ce nombre de % perdus.
const RUN_MIN_DROP: u32 = 20;
/// Écart maximal entre deux points d'un appareil resté allumé.
const ON_GAP_SECS: u64 = 40 * 60;
/// Écart minimal entre deux écritures du fichier.
const SAVE_EVERY: Duration = Duration::from_secs(15 * 60);

const DAY_SECS: f64 = 24.0 * 3600.0;
const FILE_NAME: &str = "records.json";

/// Une décharge en cours : depuis quand, combien d'usage, combien de % perdus.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Run {
    pub from: u64,
    pub used: u64,
    pub dropped: u32,
}

/// Un record : sa valeur (en secondes) et quand il a été établi.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Best(pub u64, pub u64);

/// Le carnet d'un appareil. Horodatages Unix et durées en secondes.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DeviceRecords {
    /// Premier point vu.
    pub since: u64,
    /// Dernier point vu.
    pub last: u64,
    /// Début de la série en cours sans tomber à plat.
    pub streak_from: u64,
    /// Plus longue série terminée (par un passage à plat).
    pub best_streak: u64,
    pub flats: u32,
    pub used: u64,
    pub charges: u32,
    pub zen_charges: u32,
    pub close_calls: u32,
    /// Plus longue décharge, en temps du calendrier.
    pub longest_span: Option<Best>,
    /// Plus longue décharge, en temps d'utilisation.
    pub longest_use: Option<Best>,
    pub run: Option<Run>,
}

impl DeviceRecords {
    /// Prend en compte deux points consécutifs. Renvoie `true` si le carnet
    /// a changé.
    pub fn observe(&mut self, a: Sample, b: Sample) -> bool {
        if b.time() <= a.time() || b.time() <= self.last {
            // Point déjà vu (rejeu de l'historique) ou dans le désordre.
            return false;
        }
        if self.since == 0 {
            self.since = a.time();
            self.streak_from = a.time();
        }
        self.last = b.time();
        let dt = b.time() - a.time();
        let on = dt <= ON_GAP_SECS;
        if on {
            self.used += dt;
        }

        let on_battery = !a.charging() && !b.charging();
        let silent_charge =
            on_battery && b.percent() >= a.percent().saturating_add(SILENT_CHARGE_JUMP);
        if (!a.charging() && b.charging()) || silent_charge {
            // Mise en charge, au pourcentage du dernier point sur batterie.
            self.charges += 1;
            if a.percent() >= ZEN_PERCENT {
                self.zen_charges += 1;
            } else if a.percent() > FLAT_PERCENT && a.percent() <= CLOSE_CALL_PERCENT {
                self.close_calls += 1;
            }
            self.close_run(a.time());
            if silent_charge {
                self.run = Some(Run {
                    from: b.time(),
                    ..Run::default()
                });
            }
        } else if a.charging() && !b.charging() {
            // Débranché : une nouvelle décharge commence.
            self.run = Some(Run {
                from: b.time(),
                ..Run::default()
            });
        } else if on_battery {
            let run = self.run.get_or_insert(Run {
                from: a.time(),
                ..Run::default()
            });
            if on {
                run.used += dt;
            }
            run.dropped += u32::from(a.percent().saturating_sub(b.percent()));
        }

        // Tombé à plat : la série s'arrête là (une seule fois par passage).
        let flat = |s: Sample| !s.charging() && s.percent() <= FLAT_PERCENT;
        if flat(b) && !flat(a) {
            self.flats += 1;
            self.best_streak = self.best_streak.max(b.time() - self.streak_from);
            self.streak_from = b.time();
        }
        true
    }

    /// Ferme la décharge en cours et met les records à jour.
    fn close_run(&mut self, end: u64) {
        let Some(run) = self.run.take() else {
            return;
        };
        if run.dropped < RUN_MIN_DROP {
            return;
        }
        let span = end.saturating_sub(run.from);
        if !matches!(self.longest_span, Some(best) if span <= best.0) {
            self.longest_span = Some(Best(span, end));
        }
        if run.used > 0 && !matches!(self.longest_use, Some(best) if run.used <= best.0) {
            self.longest_use = Some(Best(run.used, end));
        }
    }

    /// Ce qu'on montre, à l'instant `now`.
    pub fn view(&self, id: &str, now: u64) -> RecordsView {
        let streak = now.saturating_sub(self.streak_from);
        // La décharge en cours compte si elle bat déjà le record.
        let current = self.run.filter(|r| r.dropped >= RUN_MIN_DROP);
        let span_now = current.map(|r| Best(self.last.saturating_sub(r.from), self.last));
        let use_now = current.map(|r| Best(r.used, self.last));
        let pick = |best: Option<Best>, now: Option<Best>| match (best, now) {
            (Some(b), Some(n)) if n.0 > b.0 => (Some(n), true),
            (None, Some(n)) => (Some(n), true),
            (b, _) => (b, false),
        };
        let (longest_span, span_live) = pick(self.longest_span, span_now);
        let (longest_use, use_live) = pick(self.longest_use, use_now);
        RecordsView {
            id: id.to_string(),
            tracked_days: now.saturating_sub(self.since) as f64 / DAY_SECS,
            streak_days: streak as f64 / DAY_SECS,
            best_streak_days: self.best_streak.max(streak) as f64 / DAY_SECS,
            flats: self.flats,
            used_hours: self.used as f64 / 3600.0,
            charges: self.charges,
            zen_charges: self.zen_charges,
            close_calls: self.close_calls,
            longest_days: longest_span.map(|b| b.0 as f64 / DAY_SECS),
            longest_days_at: longest_span.map(|b| b.1),
            longest_days_live: span_live,
            longest_hours: longest_use.map(|b| b.0 as f64 / 3600.0),
            longest_hours_at: longest_use.map(|b| b.1),
            longest_hours_live: use_live,
        }
    }
}

/// Les records d'un appareil, envoyés au front (`get_records`).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordsView {
    pub id: String,
    /// Depuis combien de jours BatteryStack suit cet appareil.
    pub tracked_days: f64,
    /// Série en cours sans tomber à 0 %.
    pub streak_days: f64,
    /// Plus longue série (en cours comprise).
    pub best_streak_days: f64,
    pub flats: u32,
    pub used_hours: f64,
    pub charges: u32,
    pub zen_charges: u32,
    pub close_calls: u32,
    /// Plus longue décharge en jours du calendrier, et sa date de fin.
    pub longest_days: Option<f64>,
    pub longest_days_at: Option<u64>,
    /// Le record est la décharge en cours (« en cours, et ça continue »).
    pub longest_days_live: bool,
    /// Plus longue décharge en heures d'utilisation, et sa date de fin.
    pub longest_hours: Option<f64>,
    pub longest_hours_at: Option<u64>,
    pub longest_hours_live: bool,
}

/// Un badge et sa progression, envoyé au front.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Badge {
    /// `streak`, `marathon`, `faithful`, `zen`, `closeCall`.
    pub id: &'static str,
    /// Paliers à atteindre (jours, heures ou nombre), du bronze à l'or.
    pub tiers: Vec<f64>,
    /// Paliers atteints : 0 (verrouillé) à `tiers.len()`.
    pub tier: u8,
    pub value: f64,
    /// L'appareil qui le décroche (badges de record), sinon `None`.
    pub holder: Option<String>,
}

/// Les badges, à partir des records de tous les appareils.
pub fn badges(views: &[RecordsView]) -> Vec<Badge> {
    // Le meilleur appareil pour une valeur donnée.
    let best = |value: fn(&RecordsView) -> f64| -> (f64, Option<String>) {
        views
            .iter()
            .map(|v| (value(v), v.id.clone()))
            .filter(|(x, _)| *x > 0.0)
            .fold(
                (0.0, None),
                |(bx, bid), (x, id)| {
                    if x > bx {
                        (x, Some(id))
                    } else {
                        (bx, bid)
                    }
                },
            )
    };
    let sum = |value: fn(&RecordsView) -> f64| views.iter().map(value).sum::<f64>();
    let make = |id, tiers: Vec<f64>, (value, holder): (f64, Option<String>)| {
        let tier = tiers.iter().filter(|t| value >= **t).count() as u8;
        Badge {
            id,
            tiers,
            tier,
            value,
            holder,
        }
    };
    vec![
        make(
            "streak",
            vec![7.0, 30.0, 100.0],
            best(|v| v.best_streak_days),
        ),
        make(
            "marathon",
            vec![2.0, 5.0, 10.0],
            best(|v| v.longest_days.unwrap_or(0.0)),
        ),
        make(
            "faithful",
            vec![25.0, 100.0, 500.0],
            (sum(|v| v.used_hours), None),
        ),
        make(
            "zen",
            vec![5.0, 25.0, 100.0],
            (sum(|v| f64::from(v.zen_charges)), None),
        ),
        make(
            "closeCall",
            vec![1.0],
            (sum(|v| f64::from(v.close_calls)), None),
        ),
    ]
}

/// Tous les carnets : identifiant → carnet.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Records {
    devices: BTreeMap<String, DeviceRecords>,
}

impl Records {
    pub fn observe(&mut self, id: &str, a: Sample, b: Sample) -> bool {
        self.devices
            .entry(id.to_string())
            .or_default()
            .observe(a, b)
    }

    /// Premier remplissage : rejoue l'historique de 7 jours.
    pub fn from_history(history: &History) -> Self {
        let mut records = Records::default();
        for (id, samples) in history.snapshot() {
            for pair in samples.windows(2) {
                records.observe(&id, pair[0], pair[1]);
            }
        }
        records
    }

    /// Remplace le carnet d'un appareil (démonstration).
    pub fn insert(&mut self, id: &str, records: DeviceRecords) {
        self.devices.insert(id.to_string(), records);
    }

    pub fn forget(&mut self, id: &str) -> bool {
        self.devices.remove(id).is_some()
    }

    pub fn views(&self, now: u64) -> Vec<RecordsView> {
        self.devices
            .iter()
            .filter(|(_, r)| r.since > 0)
            .map(|(id, r)| r.view(id, now))
            .collect()
    }
}

/// Records et badges, envoyés ensemble au front.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RecordsReport {
    pub devices: Vec<RecordsView>,
    pub badges: Vec<Badge>,
}

/// Carnets + ce qu'il faut pour les écrire au bon moment (même principe que
/// `HealthStore`).
#[derive(Debug, Default)]
pub struct RecordsStore {
    pub records: Records,
    dirty: bool,
    last_save: Option<Instant>,
    in_memory_only: bool,
}

impl RecordsStore {
    pub fn new(records: Records, in_memory_only: bool) -> Self {
        RecordsStore {
            records,
            // Carnets tout juste remplis depuis l'historique : à écrire.
            dirty: !in_memory_only,
            in_memory_only,
            ..Default::default()
        }
    }

    pub fn observe(&mut self, id: &str, a: Sample, b: Sample) {
        if self.records.observe(id, a, b) {
            self.dirty = true;
        }
    }

    pub fn forget(&mut self, id: &str) {
        if self.records.forget(id) {
            self.dirty = true;
            self.last_save = None;
        }
    }

    pub fn report(&self, now: u64) -> RecordsReport {
        let devices = self.records.views(now);
        let badges = badges(&devices);
        RecordsReport { devices, badges }
    }

    /// Le JSON à écrire s'il est temps (`force` : à la fermeture).
    pub fn take_pending_json(&mut self, force: bool) -> Option<String> {
        if self.in_memory_only || !self.dirty {
            return None;
        }
        let due = match self.last_save {
            None => true,
            Some(t) => t.elapsed() >= SAVE_EVERY,
        };
        if !(due || force) {
            return None;
        }
        self.dirty = false;
        self.last_save = Some(Instant::now());
        serde_json::to_string(&self.records).ok()
    }
}

fn records_path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join(FILE_NAME))
}

/// Charge les carnets. `None` si le fichier n'existe pas encore (premier
/// lancement de cette version) ; abîmé → carnets vides.
pub fn load(app: &AppHandle) -> Option<Records> {
    let json = std::fs::read_to_string(records_path(app)?).ok()?;
    Some(serde_json::from_str(&json).unwrap_or_default())
}

/// Écrit le fichier via un fichier temporaire (voir `history::save`).
pub fn save(app: &AppHandle, json: &str) {
    let Some(path) = records_path(app) else {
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

    const M: u64 = 60;
    const H: u64 = 3600;
    const D: u64 = 24 * H;
    const T0: u64 = 1_796_083_200;

    /// Rejoue des points dans un carnet.
    fn replay(points: &[Sample]) -> DeviceRecords {
        let mut r = DeviceRecords::default();
        for pair in points.windows(2) {
            r.observe(pair[0], pair[1]);
        }
        r
    }

    /// Une décharge de `from` % à `to` %, un point toutes les 10 min.
    fn drain(start: u64, from: u8, to: u8) -> Vec<Sample> {
        (0..=(from - to))
            .map(|i| Sample(start + u64::from(i) * 10 * M, from - i, 0))
            .collect()
    }

    #[test]
    fn la_plus_longue_decharge_est_retenue() {
        let mut points = drain(T0, 100, 60);
        // Branché à 60 % trois jours plus tard, débranché plein.
        points.push(Sample(T0 + 3 * D, 60, 1));
        points.push(Sample(T0 + 3 * D + H, 100, 0));
        points.extend(drain(T0 + 3 * D + 2 * H, 100, 90));
        let r = replay(&points);
        assert_eq!(r.charges, 1);
        assert_eq!(r.zen_charges, 1);
        let span = r.longest_span.unwrap();
        // Du premier point au dernier sur batterie avant la charge.
        assert_eq!(span.0, 40 * 10 * M);
        assert_eq!(r.longest_use.unwrap().0, 40 * 10 * M);
        // La décharge en cours (10 % perdus) ne compte pas encore.
        assert_eq!(r.run.unwrap().dropped, 10);
    }

    #[test]
    fn une_petite_decharge_ne_fait_pas_de_record() {
        let mut points = drain(T0, 100, 90);
        points.push(Sample(T0 + D, 90, 1));
        let r = replay(&points);
        assert_eq!(r.charges, 1);
        assert_eq!(r.longest_span, None);
    }

    #[test]
    fn serie_sans_tomber_a_plat() {
        let mut points = drain(T0, 10, 1);
        points.push(Sample(T0 + 5 * D, 1, 0)); // toujours à plat : un seul passage
        points.push(Sample(T0 + 5 * D + H, 1, 1));
        points.push(Sample(T0 + 5 * D + 3 * H, 100, 0));
        let r = replay(&points);
        assert_eq!(r.flats, 1);
        assert_eq!(r.best_streak, 9 * 10 * M);
        assert_eq!(r.streak_from, T0 + 9 * 10 * M);
        let view = r.view("s", T0 + 40 * D);
        assert!(view.streak_days > 39.9 && view.streak_days < 40.0);
        assert_eq!(view.best_streak_days, view.streak_days);
    }

    #[test]
    fn recharges_zen_et_sur_le_fil() {
        let points = [
            Sample(T0, 30, 0),
            Sample(T0 + H, 25, 0),
            Sample(T0 + 2 * H, 25, 1), // zen
            Sample(T0 + 3 * H, 100, 0),
            Sample(T0 + 4 * H, 4, 0),
            Sample(T0 + 5 * H, 4, 1), // sur le fil
            Sample(T0 + 6 * H, 100, 0),
            Sample(T0 + 7 * H, 0, 0), // à plat
            Sample(T0 + 8 * H, 0, 1), // ni zen ni sur le fil
        ];
        let r = replay(&points);
        assert_eq!(
            (r.charges, r.zen_charges, r.close_calls, r.flats),
            (3, 1, 1, 1)
        );
    }

    #[test]
    fn une_hausse_sans_charge_declaree_est_une_recharge() {
        let mut points = drain(T0, 80, 50);
        points.push(Sample(T0 + D, 95, 0));
        points.extend(drain(T0 + D + 10 * M, 95, 90));
        let r = replay(&points);
        assert_eq!(r.charges, 1);
        assert!(r.longest_span.is_some());
        assert_eq!(r.run.unwrap().from, T0 + D);
    }

    #[test]
    fn la_decharge_en_cours_peut_battre_le_record() {
        let points = drain(T0, 100, 50);
        let r = replay(&points);
        assert_eq!(r.longest_span, None);
        let view = r.view("s", T0 + D);
        assert!(view.longest_days_live);
        assert!(view.longest_hours.unwrap() > 8.0);
    }

    #[test]
    fn le_temps_eteint_ne_compte_pas_comme_utilisation() {
        let points = [Sample(T0, 80, 0), Sample(T0 + 5 * H, 70, 0)];
        let r = replay(&points);
        assert_eq!(r.used, 0);
        assert_eq!(r.run.unwrap().dropped, 10);
    }

    #[test]
    fn un_point_deja_vu_est_ignore() {
        let mut r = DeviceRecords::default();
        assert!(r.observe(Sample(T0, 80, 0), Sample(T0 + M, 79, 0)));
        assert!(!r.observe(Sample(T0, 80, 0), Sample(T0 + M, 79, 0)));
        assert_eq!(r.used, M);
    }

    fn view(id: &str, streak: f64, longest: Option<f64>, hours: f64, zen: u32) -> RecordsView {
        RecordsView {
            id: id.into(),
            tracked_days: 60.0,
            streak_days: streak,
            best_streak_days: streak,
            flats: 0,
            used_hours: hours,
            charges: zen,
            zen_charges: zen,
            close_calls: 0,
            longest_days: longest,
            longest_days_at: None,
            longest_days_live: false,
            longest_hours: None,
            longest_hours_at: None,
            longest_hours_live: false,
        }
    }

    #[test]
    fn paliers_des_badges() {
        let views = [
            view("souris", 31.0, Some(6.2), 80.0, 4),
            view("casque", 12.0, Some(1.4), 30.0, 3),
        ];
        let badges = badges(&views);
        let get = |id| badges.iter().find(|b| b.id == id).unwrap();
        let streak = get("streak");
        assert_eq!(streak.tier, 2);
        assert_eq!(streak.holder.as_deref(), Some("souris"));
        assert_eq!(get("marathon").tier, 2);
        // Utilisation et habitudes : la somme de tous les appareils.
        assert_eq!(get("faithful").value, 110.0);
        assert_eq!(get("faithful").tier, 2);
        assert_eq!(get("zen").tier, 1);
        assert_eq!(get("closeCall").tier, 0);
        assert_eq!(get("faithful").holder, None);
    }

    #[test]
    fn aucun_appareil_aucun_badge() {
        assert!(badges(&[])
            .iter()
            .all(|b| b.tier == 0 && b.holder.is_none()));
    }

    #[test]
    fn premier_remplissage_depuis_l_historique() {
        let mut history = History::default();
        history.insert("s", drain(T0, 100, 70));
        let records = Records::from_history(&history);
        let views = records.views(T0 + D);
        assert_eq!(views.len(), 1);
        assert!((views[0].used_hours - 5.0).abs() < 1e-9);
    }

    #[test]
    fn le_json_relu_est_identique() {
        let mut records = Records::default();
        for pair in drain(T0, 100, 60).windows(2) {
            records.observe("s", pair[0], pair[1]);
        }
        let json = serde_json::to_string(&records).unwrap();
        let back: Records = serde_json::from_str(&json).unwrap();
        assert_eq!(back, records);
    }

    #[test]
    fn le_mode_demo_n_ecrit_jamais() {
        let mut store = RecordsStore::new(Records::default(), true);
        store.observe("s", Sample(T0, 80, 0), Sample(T0 + M, 79, 0));
        assert!(store.take_pending_json(true).is_none());
    }
}
