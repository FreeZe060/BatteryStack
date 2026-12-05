//! Temps restant « à ton rythme » : combien de temps la batterie va encore
//! tenir, et dans combien de temps la charge sera finie.
//!
//! ## Le calcul
//!
//! On apprend la consommation de chaque appareil à partir de son historique
//! de 7 jours (`history.rs`) :
//!
//! - on prend chaque paire de points consécutifs, à moins de 2 h d'écart
//!   (au-delà, l'appareil était éteint ou débranché : ce temps-là ne compte
//!   pas) et hors charge ;
//! - on additionne les pourcentages perdus et le temps écoulé, y compris le
//!   temps où la batterie n'a pas bougé : c'est ton usage réel, pauses
//!   comprises ;
//! - les mesures récentes comptent plus que les anciennes (leur poids est
//!   divisé par deux toutes les 24 h) : si tu changes d'habitude (éclairage
//!   RGB, nouveau jeu), l'estimation suit en un jour ou deux.
//!
//! Temps restant = pourcentage actuel ÷ vitesse de décharge.
//! Même principe pour la charge, avec les points où l'appareil charge.
//!
//! Tant qu'il n'y a pas assez de mesures (2 h d'usage et 5 % perdus), on
//! n'affiche rien plutôt qu'un chiffre fantaisiste.
//!
//! Tout est pur et testé : ces fonctions ne lisent que les points.

use crate::history::Sample;
use serde::Serialize;

/// Au-delà de cet écart entre deux points, l'appareil était éteint.
const MAX_GAP_SECS: u64 = 2 * 3600;
/// Une mesure perd la moitié de son poids toutes les 24 h.
const HALF_LIFE_SECS: f64 = 24.0 * 3600.0;
/// Minimum pour une estimation de décharge : 2 h d'usage, 5 % perdus.
const MIN_DRAIN_SECS: u64 = 2 * 3600;
const MIN_DRAIN_PERCENT: u32 = 5;
/// Minimum pour une estimation de charge : 15 minutes, 5 % repris.
const MIN_CHARGE_SECS: u64 = 15 * 60;
const MIN_CHARGE_PERCENT: u32 = 5;
/// On ne promet pas plus d'un mois : au-delà, ça n'a plus de sens.
const MAX_MINUTES: f64 = 30.0 * 24.0 * 60.0;

/// Estimation pour un appareil, envoyée au front (`get_estimates`).
/// Les durées sont en minutes, déjà arrondies (voir [`round_minutes`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Estimate {
    /// Temps avant 0 %, à ton rythme. `None` : en charge, ou pas assez de mesures.
    pub minutes_left: Option<u32>,
    /// Temps avant 100 %, seulement pendant la charge.
    pub minutes_to_full: Option<u32>,
}

impl Estimate {
    /// Rien à dire : on n'affiche rien.
    pub fn is_empty(&self) -> bool {
        self.minutes_left.is_none() && self.minutes_to_full.is_none()
    }
}

/// Sommes pondérées : pourcentage gagné ou perdu, et secondes.
#[derive(Default)]
struct Acc {
    percent: f64,
    secs: f64,
    raw_percent: u32,
    raw_secs: u64,
}

impl Acc {
    fn add(&mut self, percent: u8, secs: u64, weight: f64) {
        self.percent += f64::from(percent) * weight;
        self.secs += secs as f64 * weight;
        self.raw_percent += u32::from(percent);
        self.raw_secs += secs;
    }

    /// Vitesse en % par heure, si les mesures suffisent.
    fn rate(&self, min_secs: u64, min_percent: u32) -> Option<f64> {
        if self.raw_secs < min_secs || self.raw_percent < min_percent || self.secs <= 0.0 {
            return None;
        }
        let rate = self.percent / (self.secs / 3600.0);
        (rate > 0.0).then_some(rate)
    }
}

/// Vitesses apprises : `(décharge, charge)`, en % par heure.
pub fn rates(samples: &[Sample], now: u64) -> (Option<f64>, Option<f64>) {
    let mut drain = Acc::default();
    let mut charge = Acc::default();
    for pair in samples.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let dt = b.time().saturating_sub(a.time());
        if dt == 0 || dt > MAX_GAP_SECS {
            continue;
        }
        let age = now.saturating_sub(b.time()) as f64;
        let weight = 0.5f64.powf(age / HALF_LIFE_SECS);
        match (a.charging(), b.charging()) {
            // Sur batterie : une hausse sans charge déclarée (Bluetooth qui ne
            // dit rien, recalibrage) n'est pas de la consommation, on l'ignore.
            (false, false) if b.percent() <= a.percent() => {
                drain.add(a.percent() - b.percent(), dt, weight);
            }
            // En charge, tant qu'on n'est pas déjà plein.
            (true, true) if b.percent() >= a.percent() && a.percent() < 100 => {
                charge.add(b.percent() - a.percent(), dt, weight);
            }
            _ => {}
        }
    }
    (
        drain.rate(MIN_DRAIN_SECS, MIN_DRAIN_PERCENT),
        charge.rate(MIN_CHARGE_SECS, MIN_CHARGE_PERCENT),
    )
}

/// Estimation pour un appareil, à partir de sa lecture actuelle et de son
/// historique.
pub fn estimate(percent: u8, charging: bool, samples: &[Sample], now: u64) -> Estimate {
    let (drain, charge) = rates(samples, now);
    let minutes = |percent: f64, rate: f64| round_minutes((percent / rate * 60.0).min(MAX_MINUTES));
    if charging {
        Estimate {
            minutes_left: None,
            minutes_to_full: (percent < 100)
                .then_some(charge)
                .flatten()
                .map(|rate| minutes(f64::from(100 - percent), rate)),
        }
    } else {
        Estimate {
            minutes_left: (percent > 0)
                .then_some(drain)
                .flatten()
                .map(|rate| minutes(f64::from(percent), rate)),
            minutes_to_full: None,
        }
    }
}

/// Arrondi lisible : on ne prétend pas à la minute près.
/// - moins d'une heure : 5 minutes près (au moins 5) ;
/// - moins de 10 h : 10 minutes près (« 6 h 20 ») ;
/// - au-delà : l'heure près.
pub fn round_minutes(minutes: f64) -> u32 {
    let m = minutes.max(0.0);
    let step = if m < 60.0 {
        5.0
    } else if m < 600.0 {
        10.0
    } else {
        60.0
    };
    ((m / step).round() * step).max(5.0) as u32
}

/// « 40 min », « 6 h 20 », « 14 h », « 2 j 5 h » (en anglais « 40 min »,
/// « 6h 20m », « 14h », « 2d 5h »). Même rendu que `duration` dans
/// `src/i18n.ts`.
pub fn format_minutes(minutes: u32, french: bool) -> String {
    let (days, hours, mins) = (minutes / 1440, minutes % 1440 / 60, minutes % 60);
    match (days, hours, mins, french) {
        (0, 0, m, _) => format!("{m} min"),
        (0, h, 0, true) => format!("{h} h"),
        (0, h, 0, false) => format!("{h}h"),
        (0, h, m, true) => format!("{h} h {m:02}"),
        (0, h, m, false) => format!("{h}h {m:02}m"),
        (d, 0, _, true) => format!("{d} j"),
        (d, 0, _, false) => format!("{d}d"),
        (d, h, _, true) => format!("{d} j {h} h"),
        (d, h, _, false) => format!("{d}d {h}h"),
    }
}

/// Fin de l'infobulle d'un appareil : « ≈ 6 h 20 restantes » ou
/// « plein dans ≈ 40 min ». Vide s'il n'y a rien à dire.
pub fn tooltip_suffix(estimate: &Estimate, french: bool) -> String {
    if let Some(m) = estimate.minutes_to_full {
        let d = format_minutes(m, french);
        return if french {
            format!(", plein dans ≈ {d}")
        } else {
            format!(", full in ≈ {d}")
        };
    }
    if let Some(m) = estimate.minutes_left {
        let d = format_minutes(m, french);
        return if french {
            format!(" · ≈ {d} restantes")
        } else {
            format!(" · ≈ {d} left")
        };
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: u64 = 3600;

    /// Décharge régulière : `per_hour` % par heure, un point toutes les
    /// 10 minutes pendant `hours` heures, en partant de `start` %.
    fn steady(from: u64, start: f64, per_hour: f64, hours: u64) -> Vec<Sample> {
        (0..=hours * 6)
            .map(|i| {
                let t = from + i * 600;
                let p = start - per_hour * (i as f64 / 6.0);
                Sample(t, p.round() as u8, 0)
            })
            .collect()
    }

    #[test]
    fn la_vitesse_de_decharge_est_apprise() {
        let samples = steady(0, 90.0, 5.0, 6);
        let (drain, charge) = rates(&samples, 6 * H);
        assert!((drain.unwrap() - 5.0).abs() < 0.2, "{drain:?}");
        assert_eq!(charge, None);
    }

    #[test]
    fn pas_d_estimation_sans_assez_de_mesures() {
        // 1 h seulement.
        let samples = steady(0, 90.0, 5.0, 1);
        assert_eq!(estimate(85, false, &samples, H), Estimate::default());
        assert_eq!(estimate(85, false, &[], H), Estimate::default());
    }

    #[test]
    fn temps_restant_a_ton_rythme() {
        // 5 %/h, il reste 60 % : 12 h.
        let samples = steady(0, 90.0, 5.0, 6);
        let e = estimate(60, false, &samples, 6 * H);
        assert_eq!(e.minutes_left, Some(720));
        assert_eq!(e.minutes_to_full, None);
    }

    #[test]
    fn les_nuits_eteintes_ne_comptent_pas() {
        // Deux sessions de 3 h à 4 %/h, séparées par 10 h éteint.
        let mut samples = steady(0, 90.0, 4.0, 3);
        samples.extend(steady(13 * H, 78.0, 4.0, 3));
        let (drain, _) = rates(&samples, 16 * H);
        assert!((drain.unwrap() - 4.0).abs() < 0.3, "{drain:?}");
    }

    #[test]
    fn les_mesures_recentes_comptent_plus() {
        // Il y a 3 jours : 2 %/h. Aujourd'hui : 8 %/h (RGB allumé).
        let mut samples = steady(0, 100.0, 2.0, 6);
        samples.extend(steady(3 * 24 * H, 100.0, 8.0, 6));
        let now = 3 * 24 * H + 6 * H;
        let (drain, _) = rates(&samples, now);
        assert!(drain.unwrap() > 7.0, "{drain:?}");
    }

    #[test]
    fn temps_avant_la_fin_de_la_charge() {
        // Charge de 40 à 70 % en 30 min : 60 %/h ; il reste 30 % → 30 min.
        let samples: Vec<Sample> = (0..=6)
            .map(|i| Sample(i * 300, 40 + i as u8 * 5, 1))
            .collect();
        let e = estimate(70, true, &samples, 1800);
        assert_eq!(e.minutes_to_full, Some(30));
        assert_eq!(e.minutes_left, None);
        // Déjà plein : plus rien à attendre.
        assert_eq!(estimate(100, true, &samples, 1800), Estimate::default());
    }

    #[test]
    fn une_hausse_sans_charge_est_ignoree() {
        let mut samples = steady(0, 90.0, 5.0, 6);
        let last = *samples.last().unwrap();
        samples.push(Sample(last.time() + 600, 95, 0));
        let (drain, _) = rates(&samples, last.time() + 600);
        assert!((drain.unwrap() - 5.0).abs() < 0.2);
    }

    #[test]
    fn arrondis_lisibles() {
        assert_eq!(round_minutes(1.0), 5);
        assert_eq!(round_minutes(42.0), 40);
        assert_eq!(round_minutes(379.0), 380);
        assert_eq!(round_minutes(14.0 * 60.0 + 25.0), 840);
    }

    #[test]
    fn durees_en_francais_et_en_anglais() {
        assert_eq!(format_minutes(40, true), "40 min");
        assert_eq!(format_minutes(380, true), "6 h 20");
        assert_eq!(format_minutes(380, false), "6h 20m");
        assert_eq!(format_minutes(360, true), "6 h");
        assert_eq!(format_minutes(1440 + 300, true), "1 j 5 h");
        assert_eq!(format_minutes(2 * 1440, false), "2d");
    }

    #[test]
    fn suffixe_de_l_infobulle() {
        let left = Estimate {
            minutes_left: Some(380),
            minutes_to_full: None,
        };
        assert_eq!(tooltip_suffix(&left, true), " · ≈ 6 h 20 restantes");
        assert_eq!(tooltip_suffix(&left, false), " · ≈ 6h 20m left");
        let full = Estimate {
            minutes_left: None,
            minutes_to_full: Some(40),
        };
        assert_eq!(tooltip_suffix(&full, true), ", plein dans ≈ 40 min");
        assert_eq!(tooltip_suffix(&Estimate::default(), true), "");
    }
}
