//! Bilan énergie : combien de recharges, combien d'électricité, et ce que
//! les habitudes de charge font à la durée de vie de la batterie.
//!
//! ## Le registre
//!
//! Pour chaque appareil et chaque mois, quatre nombres tirés des points de
//! l'historique (deux points consécutifs à la fois, comme `health.rs`) :
//!
//! - **recharges** : l'appareil passe de « sur batterie » à « en charge »,
//!   ou son pourcentage remonte d'au moins 5 % sans charge déclarée (les
//!   sources qui ne savent pas dire si l'appareil charge) ;
//! - **pourcentages rechargés** : la somme de toutes les hausses. 100 %
//!   rechargés font un « cycle » complet ;
//! - **recharges profondes** : rebranché à 10 % ou moins ;
//! - **temps branché à 100 %** : en charge, batterie pleine.
//!
//! On garde aussi la date du premier point vu (`since`), pour savoir sur
//! combien de jours portent les moyennes. Gardé 24 mois dans `energy.json`.
//!
//! ## L'électricité
//!
//! Les souris et casques ne donnent pas leur capacité : on prend celle d'un
//! appareil typique du même type (voir [`typical_wh`]), et on divise par le
//! rendement d'une recharge USB (chargeur + circuit de charge, environ
//! 85 %). Wh tirés de la prise = % rechargés ÷ 100 × capacité ÷ 0,85.
//! C'est une estimation, et l'interface le dit.
//!
//! ## La durée de vie
//!
//! Une batterie lithium perd environ 20 % de sa capacité au bout de
//! 500 cycles complets (valeur courante des fiches techniques). Deux
//! habitudes l'usent plus vite :
//!
//! - la vider presque entièrement avant de recharger (décharges profondes) ;
//! - la laisser branchée longtemps à 100 % (tension maximale).
//!
//! On en tire un facteur d'usure, au plus 1,8 :
//! `1 + 0,5 × part de recharges profondes + 0,3 × min(1, h à 100 % par recharge ÷ 8)`.
//! Durée de vie = 500 ÷ (cycles par mois × facteur), comparée à celle des
//! mêmes recharges sans ces deux habitudes (facteur 1). C'est une règle
//! simple pour donner un ordre de grandeur, pas une mesure.
//!
//! La logique est pure et testée ; seuls `load` et `save` touchent au disque.

use crate::health::month_key;
use crate::history::{History, Sample};
use crate::sources::DeviceKind;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

/// Mois gardés dans le registre.
pub const KEEP_MONTHS: usize = 24;
/// Hausse minimale, sans charge déclarée, pour compter une recharge.
const SILENT_CHARGE_PERCENT: u8 = 5;
/// Rebranché à ce niveau ou en dessous : recharge profonde.
const DEEP_PERCENT: u8 = 10;
/// Au-delà de cet écart entre deux points à 100 %, on ne sait pas si
/// l'appareil est resté branché : le temps n'est pas compté.
const MAX_GAP_SECS: u64 = 2 * 3600;
/// Rendement d'une recharge USB (prise → batterie).
const CHARGE_EFFICIENCY: f64 = 0.85;
/// Cycles complets avant de descendre à environ 80 % de capacité.
pub const RATED_CYCLES: f64 = 500.0;
/// Fenêtre des moyennes : le mois en cours et les deux précédents.
const WINDOW_MONTHS: usize = 3;
/// En dessous d'une semaine observée, les moyennes ne veulent rien dire.
const MIN_OBSERVED_SECS: u64 = 7 * 86_400;
/// Écart minimal entre deux écritures du fichier.
const SAVE_EVERY: Duration = Duration::from_secs(15 * 60);

const FILE_NAME: &str = "energy.json";

/// Capacité d'un appareil typique, en Wh (mAh × 3,7 V ÷ 1000).
/// Souris : ~500 mAh ; casque : ~1200 mAh ; clavier : ~2000 mAh ;
/// manette : ~1000 mAh ; inconnu : ~700 mAh.
pub fn typical_wh(kind: DeviceKind) -> f64 {
    match kind {
        DeviceKind::Mouse => 1.85,
        DeviceKind::Headset => 4.44,
        DeviceKind::Keyboard => 7.4,
        DeviceKind::Controller => 3.7,
        DeviceKind::Other => 2.6,
    }
}

/// Un mois : `(recharges, % rechargés, recharges profondes, secondes branché à 100 %)`.
/// En JSON, un petit tableau `[6, 410, 1, 25200]`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Month(pub u32, pub u32, pub u32, pub u64);

impl Month {
    pub fn charges(&self) -> u32 {
        self.0
    }
    pub fn percent(&self) -> u32 {
        self.1
    }
    pub fn deep(&self) -> u32 {
        self.2
    }
    pub fn full_secs(&self) -> u64 {
        self.3
    }
}

/// Le registre d'un appareil.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceEnergy {
    /// Premier point observé (secondes Unix).
    pub since: u64,
    /// Mois `"AAAA-MM"` → mesures.
    pub months: BTreeMap<String, Month>,
}

/// Registre de tous les appareils, rangés par identifiant.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Energy {
    devices: BTreeMap<String, DeviceEnergy>,
}

impl Energy {
    /// Prend en compte deux points consécutifs d'un appareil. Renvoie `true`
    /// si le registre a changé.
    pub fn observe(&mut self, id: &str, a: Sample, b: Sample) -> bool {
        if b.time() <= a.time() {
            return false;
        }
        let device = self.devices.entry(id.to_string()).or_default();
        let mut changed = false;
        if device.since == 0 || a.time() < device.since {
            device.since = a.time();
            changed = true;
        }
        let gain = u32::from(b.percent().saturating_sub(a.percent()));
        let plugged = !a.charging() && b.charging();
        let silent = !a.charging() && !b.charging() && gain >= u32::from(SILENT_CHARGE_PERCENT);
        let full = a.charging()
            && b.charging()
            && a.percent() == 100
            && b.percent() == 100
            && b.time() - a.time() <= MAX_GAP_SECS;

        if !(plugged || silent || full || (b.charging() && gain > 0)) {
            return changed;
        }
        let month = device.months.entry(month_key(b.time())).or_default();
        if plugged || silent {
            month.0 += 1;
            if a.percent() <= DEEP_PERCENT {
                month.2 += 1;
            }
        }
        month.1 += gain;
        if full {
            month.3 += b.time() - a.time();
        }
        // On ne garde que les derniers mois (les clés sont dans l'ordre).
        while device.months.len() > KEEP_MONTHS {
            let oldest = device.months.keys().next().cloned();
            if let Some(key) = oldest {
                device.months.remove(&key);
            }
        }
        true
    }

    /// Premier remplissage : rejoue tout l'historique de 7 jours.
    pub fn from_history(history: &History) -> Self {
        let mut energy = Energy::default();
        for (id, samples) in history.snapshot() {
            for pair in samples.windows(2) {
                energy.observe(&id, pair[0], pair[1]);
            }
        }
        energy
    }

    /// Remplace le registre d'un appareil (registre de démonstration).
    pub fn insert(&mut self, id: &str, device: DeviceEnergy) {
        self.devices.insert(id.to_string(), device);
    }

    /// Oublie un appareil (bouton « Oublier »).
    pub fn forget(&mut self, id: &str) -> bool {
        self.devices.remove(id).is_some()
    }

    /// Ce qu'on montre dans les réglages. `kind_of` donne le type de chaque
    /// appareil (pour sa capacité typique) ; inconnu → `Other`.
    pub fn views(
        &self,
        now: u64,
        kind_of: impl Fn(&str) -> Option<DeviceKind>,
    ) -> BTreeMap<String, EnergyView> {
        self.devices
            .iter()
            .map(|(id, device)| {
                let kind = kind_of(id).unwrap_or(DeviceKind::Other);
                (id.clone(), EnergyView::new(device, typical_wh(kind), now))
            })
            .collect()
    }
}

/// Un mois, tel qu'envoyé au front.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnergyMonthView {
    /// `"2026-12"`.
    pub month: String,
    pub charges: u32,
    /// Électricité tirée de la prise, en Wh.
    pub wh: f64,
}

/// Bilan d'un appareil, envoyé au front (`get_energy`).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnergyView {
    /// Du plus ancien au plus récent.
    pub months: Vec<EnergyMonthView>,
    /// Capacité typique retenue, en Wh.
    pub capacity_wh: f64,
    /// Moyennes sur les 3 derniers mois ; `None` avant une semaine observée.
    pub charges_per_month: Option<f64>,
    pub cycles_per_month: Option<f64>,
    /// Part des recharges faites à 10 % ou moins (0 à 1) ; `None` sans recharge.
    pub deep_share: Option<f64>,
    /// Heures branché à 100 %, en moyenne par recharge ; `None` sans recharge.
    pub full_hours_per_charge: Option<f64>,
    /// Durée de vie estimée à ce rythme, en années, avec ces habitudes.
    pub life_years: Option<f64>,
    /// La même, sans décharges profondes ni longues heures à 100 %.
    pub ideal_life_years: Option<f64>,
}

impl EnergyView {
    fn new(device: &DeviceEnergy, capacity_wh: f64, now: u64) -> Self {
        let wh_of = |percent: u32| f64::from(percent) / 100.0 * capacity_wh / CHARGE_EFFICIENCY;
        let months: Vec<EnergyMonthView> = device
            .months
            .iter()
            .map(|(key, m)| EnergyMonthView {
                month: key.clone(),
                charges: m.charges(),
                wh: wh_of(m.percent()),
            })
            .collect();

        // Fenêtre des moyennes : du 1er jour du mois d'il y a deux mois
        // (ou du premier point vu, s'il est plus récent) jusqu'à maintenant.
        let current = month_key(now);
        let window_start_key = shift_month(&current, -(WINDOW_MONTHS as i32 - 1));
        let window_start = month_start(&window_start_key).max(device.since);
        let observed = now.saturating_sub(window_start);
        let mut total = Month::default();
        for (key, m) in device.months.range(window_start_key..) {
            if key.as_str() <= current.as_str() {
                total.0 += m.0;
                total.1 += m.1;
                total.2 += m.2;
                total.3 += m.3;
            }
        }

        let mut view = EnergyView {
            months,
            capacity_wh,
            charges_per_month: None,
            cycles_per_month: None,
            deep_share: None,
            full_hours_per_charge: None,
            life_years: None,
            ideal_life_years: None,
        };
        if total.charges() > 0 {
            let charges = f64::from(total.charges());
            view.deep_share = Some(f64::from(total.deep()) / charges);
            view.full_hours_per_charge = Some(total.full_secs() as f64 / 3600.0 / charges);
        }
        if observed < MIN_OBSERVED_SECS {
            return view;
        }
        let months_observed = observed as f64 / (30.44 * 86_400.0);
        let cycles = f64::from(total.percent()) / 100.0 / months_observed;
        view.charges_per_month = Some(f64::from(total.charges()) / months_observed);
        view.cycles_per_month = Some(cycles);
        if cycles > 0.0 {
            let factor = wear_factor(
                view.deep_share.unwrap_or(0.0),
                view.full_hours_per_charge.unwrap_or(0.0),
            );
            view.ideal_life_years = Some(RATED_CYCLES / cycles / 12.0);
            view.life_years = Some(RATED_CYCLES / (cycles * factor) / 12.0);
        }
        view
    }
}

/// Facteur d'usure des habitudes de charge (1 = idéal, au plus 1,8).
pub fn wear_factor(deep_share: f64, full_hours_per_charge: f64) -> f64 {
    1.0 + 0.5 * deep_share.clamp(0.0, 1.0) + 0.3 * (full_hours_per_charge / 8.0).clamp(0.0, 1.0)
}

/// `"2026-12"` décalé de `delta` mois (`-2` → `"2026-10"`).
fn shift_month(key: &str, delta: i32) -> String {
    let (year, month) = parse_month(key);
    let index = year * 12 + month as i32 - 1 + delta;
    format!(
        "{:04}-{:02}",
        index.div_euclid(12),
        index.rem_euclid(12) + 1
    )
}

fn parse_month(key: &str) -> (i32, u32) {
    let mut parts = key.split('-');
    let year = parts.next().and_then(|y| y.parse().ok()).unwrap_or(1970);
    let month = parts.next().and_then(|m| m.parse().ok()).unwrap_or(1);
    (year, month)
}

/// Horodatage Unix du 1er du mois à 00:00 UTC.
/// Algorithme « days_from_civil » de Howard Hinnant (domaine public).
fn month_start(key: &str) -> u64 {
    let (year, month) = parse_month(key);
    let y = i64::from(year) - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (i64::from(month) + 9) % 12;
    let doy = (153 * mp + 2) / 5;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    (days.max(0) as u64) * 86_400
}

/// Registre + ce qu'il faut pour l'écrire au bon moment (même principe que
/// `HealthStore`).
#[derive(Debug, Default)]
pub struct EnergyStore {
    pub energy: Energy,
    dirty: bool,
    last_save: Option<Instant>,
    /// En mode démo, on ne touche pas au vrai fichier.
    in_memory_only: bool,
}

impl EnergyStore {
    pub fn new(energy: Energy, in_memory_only: bool) -> Self {
        EnergyStore {
            energy,
            // Registre tout juste rempli depuis l'historique : à écrire.
            dirty: !in_memory_only,
            in_memory_only,
            ..Default::default()
        }
    }

    pub fn observe(&mut self, id: &str, a: Sample, b: Sample) {
        if self.energy.observe(id, a, b) {
            self.dirty = true;
        }
    }

    pub fn forget(&mut self, id: &str) {
        if self.energy.forget(id) {
            self.dirty = true;
            self.last_save = None;
        }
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
        serde_json::to_string(&self.energy).ok()
    }
}

fn energy_path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join(FILE_NAME))
}

/// Charge le registre. `None` si le fichier n'existe pas encore (premier
/// lancement de cette version) ; abîmé → registre vide.
pub fn load(app: &AppHandle) -> Option<Energy> {
    let json = std::fs::read_to_string(energy_path(app)?).ok()?;
    Some(serde_json::from_str(&json).unwrap_or_default())
}

/// Écrit le fichier via un fichier temporaire (voir `history::save`).
pub fn save(app: &AppHandle, json: &str) {
    let Some(path) = energy_path(app) else {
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

    const H: u64 = 3600;
    const DAY: u64 = 86_400;
    /// 1er décembre 2026, 00:00 UTC.
    const DEC_2026: u64 = 1_796_083_200;

    #[test]
    fn debut_de_mois_et_decalage() {
        assert_eq!(month_start("2026-12"), DEC_2026);
        assert_eq!(month_start("1970-01"), 0);
        assert_eq!(month_key(month_start("2024-03")), "2024-03");
        assert_eq!(shift_month("2026-12", -2), "2026-10");
        assert_eq!(shift_month("2026-01", -1), "2025-12");
        assert_eq!(shift_month("2026-11", 2), "2027-01");
    }

    #[test]
    fn une_recharge_branchee_est_comptee() {
        let mut e = Energy::default();
        let t = DEC_2026 + DAY;
        // Rebranchée à 8 % : recharge profonde.
        assert!(e.observe("s", Sample(t, 8, 0), Sample(t + 600, 12, 1)));
        assert!(e.observe("s", Sample(t + 600, 12, 1), Sample(t + 2 * H, 100, 1)));
        let m = e.devices["s"].months["2026-12"];
        assert_eq!(m, Month(1, 92, 1, 0));
    }

    #[test]
    fn une_hausse_sans_charge_declaree_compte_aussi() {
        let mut e = Energy::default();
        // +30 % sans charge déclarée (Bluetooth) : une recharge.
        assert!(e.observe(
            "s",
            Sample(DEC_2026, 40, 0),
            Sample(DEC_2026 + 3 * H, 70, 0)
        ));
        // +2 % : bruit de mesure, ignoré.
        e.observe(
            "s",
            Sample(DEC_2026 + 3 * H, 70, 0),
            Sample(DEC_2026 + 4 * H, 72, 0),
        );
        assert_eq!(e.devices["s"].months["2026-12"], Month(1, 30, 0, 0));
    }

    #[test]
    fn le_temps_branche_a_100_est_compte() {
        let mut e = Energy::default();
        let t = DEC_2026;
        e.observe("s", Sample(t, 100, 1), Sample(t + H, 100, 1));
        // Trou de plus de 2 h : on ne sait pas, rien n'est compté.
        e.observe("s", Sample(t + H, 100, 1), Sample(t + 5 * H, 100, 1));
        assert_eq!(e.devices["s"].months["2026-12"].full_secs(), H);
    }

    #[test]
    fn la_decharge_ne_compte_pas() {
        let mut e = Energy::default();
        e.observe("s", Sample(DEC_2026, 80, 0), Sample(DEC_2026 + H, 70, 0));
        assert!(e.devices["s"].months.is_empty());
        assert_eq!(e.devices["s"].since, DEC_2026);
    }

    #[test]
    fn electricite_selon_le_type() {
        let mut e = Energy::default();
        let mut months = BTreeMap::new();
        months.insert("2026-12".to_string(), Month(2, 170, 0, 0));
        e.insert(
            "s",
            DeviceEnergy {
                since: DEC_2026,
                months,
            },
        );
        let views = e.views(DEC_2026 + 10 * DAY, |_| Some(DeviceKind::Mouse));
        // 1,7 charge × 1,85 Wh ÷ 0,85 = 3,7 Wh.
        assert!((views["s"].months[0].wh - 3.7).abs() < 1e-9);
        assert_eq!(views["s"].capacity_wh, 1.85);
    }

    #[test]
    fn pas_de_moyenne_avant_une_semaine() {
        let mut e = Energy::default();
        let mut months = BTreeMap::new();
        months.insert("2026-12".to_string(), Month(1, 90, 1, 0));
        e.insert(
            "s",
            DeviceEnergy {
                since: DEC_2026,
                months,
            },
        );
        let view = &e.views(DEC_2026 + 3 * DAY, |_| None)["s"];
        assert_eq!(view.charges_per_month, None);
        assert_eq!(view.life_years, None);
        // Les habitudes, elles, se lisent dès la première recharge.
        assert_eq!(view.deep_share, Some(1.0));
    }

    #[test]
    fn duree_de_vie_et_habitudes() {
        let mut e = Energy::default();
        let mut months = BTreeMap::new();
        // 3 mois pleins observés, 10 cycles par mois, une recharge sur deux
        // profonde, 4 h à 100 % par recharge en moyenne.
        months.insert("2026-10".to_string(), Month(10, 1000, 5, 40 * H));
        months.insert("2026-11".to_string(), Month(10, 1000, 5, 40 * H));
        months.insert("2026-12".to_string(), Month(10, 1000, 5, 40 * H));
        // Hors fenêtre : ignoré dans les moyennes.
        months.insert("2026-09".to_string(), Month(99, 9900, 99, 0));
        e.insert("s", DeviceEnergy { since: 0, months });
        // Dernière seconde de décembre : fenêtre octobre → décembre.
        let now = month_start("2027-01") - 1;
        let view = &e.views(now, |_| None)["s"];
        // 1er oct. → 31 déc. ≈ 92 jours ≈ 3,02 mois.
        let months_observed = (now - month_start("2026-10")) as f64 / (30.44 * 86_400.0);
        let cycles = 30.0 / months_observed;
        assert!((view.cycles_per_month.unwrap() - cycles).abs() < 1e-9);
        assert_eq!(view.deep_share, Some(0.5));
        assert_eq!(view.full_hours_per_charge, Some(4.0));
        // Facteur 1 + 0,25 + 0,15 = 1,4.
        let ideal = 500.0 / cycles / 12.0;
        assert!((view.ideal_life_years.unwrap() - ideal).abs() < 1e-9);
        assert!((view.life_years.unwrap() - ideal / 1.4).abs() < 1e-9);
    }

    #[test]
    fn facteur_d_usure_borne() {
        assert_eq!(wear_factor(0.0, 0.0), 1.0);
        assert!((wear_factor(1.0, 100.0) - 1.8).abs() < 1e-9);
    }

    #[test]
    fn on_garde_24_mois() {
        let mut e = Energy::default();
        for i in 0..30 {
            let t = DEC_2026 + i * 31 * DAY;
            e.observe("s", Sample(t, 50, 0), Sample(t + H, 60, 1));
        }
        assert_eq!(e.devices["s"].months.len(), KEEP_MONTHS);
    }

    #[test]
    fn le_json_est_compact() {
        let mut e = Energy::default();
        e.observe("s", Sample(DEC_2026, 50, 0), Sample(DEC_2026 + 600, 52, 1));
        let json = serde_json::to_string(&e).unwrap();
        assert_eq!(
            json,
            r#"{"s":{"since":1796083200,"months":{"2026-12":[1,2,0,0]}}}"#
        );
    }

    #[test]
    fn premier_remplissage_depuis_l_historique() {
        let mut history = History::default();
        history.insert(
            "s",
            vec![
                Sample(DEC_2026, 15, 0),
                Sample(DEC_2026 + H, 9, 0),
                Sample(DEC_2026 + 2 * H, 60, 1),
                Sample(DEC_2026 + 3 * H, 100, 1),
                Sample(DEC_2026 + 4 * H, 100, 0),
            ],
        );
        let e = Energy::from_history(&history);
        assert_eq!(e.devices["s"].months["2026-12"], Month(1, 91, 1, 0));
    }

    #[test]
    fn le_mode_demo_n_ecrit_jamais() {
        let mut store = EnergyStore::new(Energy::default(), true);
        store.observe("s", Sample(0, 50, 0), Sample(600, 60, 1));
        assert!(store.take_pending_json(true).is_none());
    }
}
