//! Santé de la batterie, mois après mois.
//!
//! Une batterie qui s'use tient moins longtemps sur une charge. Les souris
//! et casques sans fil ne donnent pas leur capacité en mAh : on mesure donc
//! ce qu'on peut mesurer, **l'autonomie réelle par charge complète**, et on
//! la suit mois par mois.
//!
//! ## Le registre
//!
//! Pour chaque appareil et chaque mois, deux nombres : les pourcentages
//! perdus sur batterie et le temps d'usage correspondant (mêmes règles que
//! le temps restant : deux points à moins de 2 h d'écart, hors charge).
//! Autonomie du mois = temps ÷ pourcentages perdus × 100.
//!
//! Le registre est minuscule (deux nombres par mois et par appareil) et
//! gardé 24 mois dans `health.json`, à côté de `history.json` qui, lui,
//! oublie tout après 7 jours.
//!
//! ## La santé
//!
//! Santé = autonomie du dernier mois mesuré ÷ meilleure autonomie mesurée.
//! 100 % : la batterie tient autant qu'à ses meilleurs jours. Il faut au
//! moins deux mois mesurés (5 h d'usage et 20 % perdus chacun) pour en
//! parler. L'usage compte aussi (éclairage, fréquence de la souris) : c'est
//! une estimation, et c'est écrit comme tel dans l'interface.
//!
//! ## La prévision de fin de vie
//!
//! Avec au moins trois mois mesurés, on trace la droite qui passe au mieux
//! par les autonomies mensuelles (moindres carrés, 12 derniers mois mesurés)
//! et on la prolonge : le mois où elle croise 70 % de la meilleure autonomie
//! est la date annoncée (« sous 70 % vers mars 2028 »). 70 % est le seuil que
//! les fabricants utilisent pour dire qu'une batterie est en fin de vie.
//! Une pente nulle ou montante, ou une date à plus de 10 ans : pas de date.
//!
//! La logique est pure et testée ; seuls `load` et `save` touchent au disque.

use crate::history::{History, Sample};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

/// Mois gardés dans le registre.
pub const KEEP_MONTHS: usize = 24;
/// Au-delà de cet écart entre deux points, l'appareil était éteint.
const MAX_GAP_SECS: u64 = 2 * 3600;
/// Minimum pour qu'un mois compte : 5 h d'usage et 20 % perdus.
const MIN_SECS: u64 = 5 * 3600;
const MIN_PERCENT: u32 = 20;
/// Santé sous laquelle une batterie est dite en fin de vie.
pub const END_OF_LIFE: f64 = 0.70;
/// Mois mesurés nécessaires pour une prévision, et mois pris en compte.
const FORECAST_MIN_MONTHS: usize = 3;
const FORECAST_MAX_MONTHS: usize = 12;
/// Au-delà, la prévision ne veut plus rien dire : on ne donne pas de date.
const FORECAST_HORIZON_MONTHS: f64 = 120.0;
/// Écart minimal entre deux écritures du fichier.
const SAVE_EVERY: Duration = Duration::from_secs(15 * 60);

const FILE_NAME: &str = "health.json";

/// Un mois : `(pourcentages perdus, secondes d'usage)`.
/// En JSON, un petit tableau `[412, 650000]`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Month(pub u32, pub u64);

impl Month {
    /// Autonomie pour une charge complète, en heures, si le mois suffit.
    pub fn hours_per_charge(&self) -> Option<f64> {
        (self.1 >= MIN_SECS && self.0 >= MIN_PERCENT)
            .then(|| self.1 as f64 / 3600.0 * 100.0 / f64::from(self.0))
    }
}

/// Registre de tous les appareils : identifiant → mois `"AAAA-MM"` → mesures.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Health {
    devices: BTreeMap<String, BTreeMap<String, Month>>,
}

impl Health {
    /// Prend en compte deux points consécutifs d'un appareil. Renvoie `true`
    /// si le registre a changé.
    pub fn observe(&mut self, id: &str, a: Sample, b: Sample) -> bool {
        let dt = b.time().saturating_sub(a.time());
        if dt == 0 || dt > MAX_GAP_SECS || a.charging() || b.charging() {
            return false;
        }
        // Une hausse sans charge déclarée n'est pas de la consommation.
        if b.percent() > a.percent() {
            return false;
        }
        let months = self.devices.entry(id.to_string()).or_default();
        let month = months.entry(month_key(b.time())).or_default();
        month.0 += u32::from(a.percent() - b.percent());
        month.1 += dt;
        // On ne garde que les derniers mois (les clés sont dans l'ordre).
        while months.len() > KEEP_MONTHS {
            let oldest = months.keys().next().cloned();
            if let Some(key) = oldest {
                months.remove(&key);
            }
        }
        true
    }

    /// Premier remplissage : rejoue tout l'historique de 7 jours, pour ne
    /// pas partir de zéro le jour de la mise à jour.
    pub fn from_history(history: &History) -> Self {
        let mut health = Health::default();
        for (id, samples) in history.snapshot() {
            for pair in samples.windows(2) {
                health.observe(&id, pair[0], pair[1]);
            }
        }
        health
    }

    /// Remplace les mois d'un appareil (registre de démonstration).
    pub fn insert(&mut self, id: &str, months: BTreeMap<String, Month>) {
        self.devices.insert(id.to_string(), months);
    }

    /// Les mois d'un appareil (partage vers le comparateur, `compare.rs`).
    pub fn months(&self, id: &str) -> Option<&BTreeMap<String, Month>> {
        self.devices.get(id)
    }

    /// Oublie un appareil (bouton « Oublier »).
    pub fn forget(&mut self, id: &str) -> bool {
        self.devices.remove(id).is_some()
    }

    /// Ce qu'on montre dans les réglages, pour chaque appareil.
    pub fn views(&self) -> BTreeMap<String, HealthView> {
        self.devices
            .iter()
            .map(|(id, months)| (id.clone(), HealthView::from_months(months)))
            .collect()
    }
}

/// Un mois, tel qu'envoyé au front.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthView {
    /// `"2026-12"`.
    pub month: String,
    /// Autonomie par charge complète, en heures ; `None` si le mois ne
    /// suffit pas encore (peu d'usage).
    pub hours_per_charge: Option<f64>,
    /// Heures d'usage mesurées ce mois-là.
    pub used_hours: f64,
}

/// Santé d'un appareil, envoyée au front (`get_health`).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthView {
    /// Du plus ancien au plus récent.
    pub months: Vec<MonthView>,
    /// Santé en % (autonomie du dernier mois mesuré ÷ la meilleure).
    /// `None` tant qu'il n'y a pas deux mois mesurés.
    pub health: Option<u8>,
    /// Meilleure autonomie mesurée, en heures.
    pub best_hours: Option<f64>,
    /// Autonomie du dernier mois mesuré, en heures.
    pub latest_hours: Option<f64>,
    /// Prévision de fin de vie ; `None` avant trois mois mesurés.
    pub forecast: Option<Forecast>,
}

/// Prévision de fin de vie, envoyée au front avec la santé.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Forecast {
    /// Points de santé perdus par an, à ce rythme (0 si elle ne s'use pas).
    pub loss_per_year: f64,
    /// Mois `"AAAA-MM"` où la santé passera sous 70 %. `None` : pas d'usure
    /// mesurable, ou pas avant 10 ans.
    pub below_month: Option<String>,
    /// Déjà sous 70 % (selon la tendance, pas un seul mois bas).
    pub already_below: bool,
}

impl HealthView {
    fn from_months(months: &BTreeMap<String, Month>) -> Self {
        let months: Vec<MonthView> = months
            .iter()
            .map(|(key, m)| MonthView {
                month: key.clone(),
                hours_per_charge: m.hours_per_charge(),
                used_hours: m.1 as f64 / 3600.0,
            })
            .collect();
        let measured: Vec<f64> = months.iter().filter_map(|m| m.hours_per_charge).collect();
        let best = measured.iter().copied().fold(None, |best: Option<f64>, h| {
            Some(best.map_or(h, |b| b.max(h)))
        });
        let latest = measured.last().copied();
        let health = match (best, latest) {
            (Some(best), Some(latest)) if measured.len() >= 2 && best > 0.0 => {
                Some((latest / best * 100.0).round().min(100.0) as u8)
            }
            _ => None,
        };
        let forecast = best.and_then(|best| forecast(&months, best));
        HealthView {
            months,
            health,
            best_hours: best,
            latest_hours: latest,
            forecast,
        }
    }
}

/// Numéro du mois depuis l'an 0 (`"2026-12"` → 2026 × 12 + 11), pour
/// compter des écarts en mois. `None` si la clé est mal formée.
fn month_index(key: &str) -> Option<i64> {
    let (year, month) = key.split_once('-')?;
    let (year, month): (i64, i64) = (year.parse().ok()?, month.parse().ok()?);
    (1..=12).contains(&month).then_some(year * 12 + month - 1)
}

fn month_from_index(index: i64) -> String {
    format!(
        "{:04}-{:02}",
        index.div_euclid(12),
        index.rem_euclid(12) + 1
    )
}

/// Prolonge la tendance des autonomies mensuelles jusqu'à 70 % de la
/// meilleure. Droite des moindres carrés : `heures = a + pente × mois`.
fn forecast(months: &[MonthView], best: f64) -> Option<Forecast> {
    let points: Vec<(f64, f64)> = months
        .iter()
        .filter_map(|m| Some((month_index(&m.month)? as f64, m.hours_per_charge?)))
        .collect();
    let points = &points[points.len().saturating_sub(FORECAST_MAX_MONTHS)..];
    if points.len() < FORECAST_MIN_MONTHS || best <= 0.0 {
        return None;
    }
    let n = points.len() as f64;
    let mean_x = points.iter().map(|p| p.0).sum::<f64>() / n;
    let mean_y = points.iter().map(|p| p.1).sum::<f64>() / n;
    let sxx: f64 = points.iter().map(|p| (p.0 - mean_x).powi(2)).sum();
    if sxx == 0.0 {
        return None;
    }
    let slope = points
        .iter()
        .map(|p| (p.0 - mean_x) * (p.1 - mean_y))
        .sum::<f64>()
        / sxx;
    let last_x = points[points.len() - 1].0;
    // Valeur de la droite au dernier mois mesuré (plus stable que la mesure
    // brute, qui dépend des habitudes du mois).
    let now_hours = mean_y + slope * (last_x - mean_x);
    let target = best * END_OF_LIFE;
    let loss_per_year = (-slope * 12.0 / best * 100.0).max(0.0);
    let mut forecast = Forecast {
        loss_per_year: (loss_per_year * 10.0).round() / 10.0,
        below_month: None,
        already_below: now_hours <= target,
    };
    if forecast.already_below || slope >= 0.0 {
        return Some(forecast);
    }
    let months_left = (now_hours - target) / -slope;
    if months_left <= FORECAST_HORIZON_MONTHS {
        forecast.below_month = Some(month_from_index(last_x as i64 + months_left.ceil() as i64));
    }
    Some(forecast)
}

/// `"AAAA-MM"` du mois d'un horodatage Unix (UTC : à quelques heures près
/// en fin de mois, ça ne change rien à une moyenne mensuelle).
pub fn month_key(unix: u64) -> String {
    let (year, month) = year_month(unix / 86_400);
    format!("{year:04}-{month:02}")
}

/// Année et mois d'un nombre de jours depuis le 1er janvier 1970.
/// Algorithme « civil_from_days » de Howard Hinnant (domaine public).
fn year_month(days: u64) -> (i64, u32) {
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month)
}

/// Registre + ce qu'il faut pour l'écrire au bon moment (même principe que
/// `HistoryStore`).
#[derive(Debug, Default)]
pub struct HealthStore {
    pub health: Health,
    dirty: bool,
    last_save: Option<Instant>,
    /// En mode démo, on ne touche pas au vrai fichier.
    in_memory_only: bool,
}

impl HealthStore {
    pub fn new(health: Health, in_memory_only: bool) -> Self {
        HealthStore {
            health,
            // Registre tout juste rempli depuis l'historique : à écrire.
            dirty: !in_memory_only,
            in_memory_only,
            ..Default::default()
        }
    }

    pub fn observe(&mut self, id: &str, a: Sample, b: Sample) {
        if self.health.observe(id, a, b) {
            self.dirty = true;
        }
    }

    pub fn forget(&mut self, id: &str) {
        if self.health.forget(id) {
            self.dirty = true;
            // Oublier doit se voir tout de suite sur le disque.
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
        serde_json::to_string(&self.health).ok()
    }
}

fn health_path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join(FILE_NAME))
}

/// Charge le registre. `None` si le fichier n'existe pas encore (premier
/// lancement de cette version) ; abîmé → registre vide.
pub fn load(app: &AppHandle) -> Option<Health> {
    let json = std::fs::read_to_string(health_path(app)?).ok()?;
    Some(serde_json::from_str(&json).unwrap_or_default())
}

/// Écrit le fichier via un fichier temporaire (voir `history::save`).
pub fn save(app: &AppHandle, json: &str) {
    let Some(path) = health_path(app) else {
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
    /// 1er décembre 2026, 00:00 UTC.
    const DEC_2026: u64 = 1_796_083_200;

    #[test]
    fn mois_d_un_horodatage() {
        assert_eq!(month_key(0), "1970-01");
        assert_eq!(month_key(DEC_2026), "2026-12");
        assert_eq!(month_key(DEC_2026 - 1), "2026-11");
        // 29 février 2024.
        assert_eq!(month_key(1_709_164_800), "2024-02");
    }

    #[test]
    fn la_decharge_est_comptee_dans_le_bon_mois() {
        let mut h = Health::default();
        assert!(h.observe(
            "souris",
            Sample(DEC_2026, 80, 0),
            Sample(DEC_2026 + H, 76, 0)
        ));
        let view = &h.views()["souris"];
        assert_eq!(view.months.len(), 1);
        assert_eq!(view.months[0].month, "2026-12");
        assert!((view.months[0].used_hours - 1.0).abs() < 1e-9);
    }

    #[test]
    fn charge_trous_et_hausses_sont_ignores() {
        let mut h = Health::default();
        assert!(!h.observe("s", Sample(0, 80, 1), Sample(600, 85, 1)));
        assert!(!h.observe("s", Sample(0, 80, 0), Sample(3 * H, 70, 0)));
        assert!(!h.observe("s", Sample(0, 80, 0), Sample(600, 81, 0)));
        assert!(h.views().is_empty());
    }

    #[test]
    fn autonomie_par_charge() {
        // 10 h d'usage pour 25 % : 40 h par charge.
        assert_eq!(Month(25, 10 * H).hours_per_charge(), Some(40.0));
        // Trop peu d'usage ce mois-là.
        assert_eq!(Month(10, 2 * H).hours_per_charge(), None);
    }

    #[test]
    fn la_sante_compare_au_meilleur_mois() {
        let mut h = Health::default();
        let months = BTreeMap::from([
            ("2026-09".to_string(), Month(100, 40 * H)), // 40 h
            ("2026-10".to_string(), Month(100, 38 * H)),
            ("2026-11".to_string(), Month(100, 36 * H)), // 36 h
            ("2026-12".to_string(), Month(5, H)),        // pas encore assez
        ]);
        h.insert("s", months);
        let view = &h.views()["s"];
        assert_eq!(view.health, Some(90));
        assert_eq!(view.best_hours, Some(40.0));
        assert_eq!(view.latest_hours, Some(36.0));
        assert_eq!(view.months.len(), 4);
        assert_eq!(view.months[3].hours_per_charge, None);
    }

    #[test]
    fn un_seul_mois_ne_suffit_pas() {
        let mut h = Health::default();
        h.insert(
            "s",
            BTreeMap::from([("2026-12".to_string(), Month(100, 40 * H))]),
        );
        assert_eq!(h.views()["s"].health, None);
    }

    #[test]
    fn on_garde_24_mois() {
        let mut h = Health::default();
        let month = 31 * 24 * H;
        for i in 0..30 {
            let t = DEC_2026 + i * month;
            h.observe("s", Sample(t, 80, 0), Sample(t + H, 79, 0));
        }
        assert_eq!(h.views()["s"].months.len(), KEEP_MONTHS);
    }

    #[test]
    fn premier_remplissage_depuis_l_historique() {
        let mut history = History::default();
        history.insert(
            "s",
            vec![
                Sample(DEC_2026, 90, 0),
                Sample(DEC_2026 + H, 85, 0),
                Sample(DEC_2026 + 2 * H, 80, 0),
            ],
        );
        let health = Health::from_history(&history);
        assert_eq!(health.views()["s"].months[0].used_hours, 2.0);
    }

    #[test]
    fn le_json_est_compact() {
        let mut h = Health::default();
        h.observe("s", Sample(DEC_2026, 80, 0), Sample(DEC_2026 + 600, 79, 0));
        let json = serde_json::to_string(&h).unwrap();
        assert_eq!(json, r#"{"s":{"2026-12":[1,600]}}"#);
    }

    fn months_of(hours: &[f64]) -> BTreeMap<String, Month> {
        hours
            .iter()
            .enumerate()
            .map(|(i, h)| {
                // Une charge complète vidée en `h` heures.
                let secs = (h * 3600.0).round() as u64;
                (month_from_index(2026 * 12 + i as i64), Month(100, secs))
            })
            .collect()
    }

    #[test]
    fn numero_de_mois_aller_retour() {
        assert_eq!(month_index("2026-12"), Some(2026 * 12 + 11));
        assert_eq!(month_from_index(2026 * 12 + 11), "2026-12");
        assert_eq!(month_from_index(2027 * 12), "2027-01");
        assert_eq!(month_index("2026-13"), None);
        assert_eq!(month_index("abc"), None);
    }

    #[test]
    fn prevision_d_une_batterie_qui_s_use() {
        // 40 h puis 1 h de moins par mois : 70 % de 40 h = 28 h, atteint
        // 12 mois après janvier 2026, en janvier 2027.
        let mut h = Health::default();
        h.insert("s", months_of(&[40.0, 39.0, 38.0, 37.0]));
        let f = h.views()["s"].forecast.clone().unwrap();
        assert_eq!(f.below_month.as_deref(), Some("2027-01"));
        assert!(!f.already_below);
        // 1 h sur 40 par mois : 30 points par an.
        assert!((f.loss_per_year - 30.0).abs() < 0.5);
    }

    #[test]
    fn pas_de_prevision_avant_trois_mois() {
        let mut h = Health::default();
        h.insert("s", months_of(&[40.0, 39.0]));
        assert_eq!(h.views()["s"].forecast, None);
    }

    #[test]
    fn une_batterie_stable_n_a_pas_de_date() {
        let mut h = Health::default();
        h.insert("s", months_of(&[40.0, 39.0, 41.0, 40.0]));
        let f = h.views()["s"].forecast.clone().unwrap();
        assert_eq!(f.below_month, None);
        assert!(!f.already_below);
    }

    #[test]
    fn une_usure_tres_lente_ne_donne_pas_de_date() {
        // 0,05 h par mois sur 40 h : plus de 10 ans avant 70 %.
        let mut h = Health::default();
        h.insert("s", months_of(&[40.0, 39.95, 39.9, 39.85]));
        assert_eq!(h.views()["s"].forecast.clone().unwrap().below_month, None);
    }

    #[test]
    fn deja_sous_70_pour_cent() {
        let mut h = Health::default();
        h.insert("s", months_of(&[40.0, 34.0, 28.0, 22.0]));
        let f = h.views()["s"].forecast.clone().unwrap();
        assert!(f.already_below);
        assert_eq!(f.below_month, None);
    }

    #[test]
    fn le_mode_demo_n_ecrit_jamais() {
        let mut store = HealthStore::new(Health::default(), true);
        store.observe("s", Sample(0, 80, 0), Sample(600, 79, 0));
        assert!(store.take_pending_json(true).is_none());
    }
}
