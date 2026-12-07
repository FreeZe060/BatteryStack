//! Décharge inhabituelle : repérer un appareil qui se vide d'un coup bien
//! plus vite que d'habitude, et suggérer pourquoi.
//!
//! ## Le calcul
//!
//! Sur l'historique de 7 jours (`history.rs`), mêmes règles que le temps
//! restant : deux points à moins de 2 h d'écart, hors charge, une hausse
//! sans charge ne compte pas.
//!
//! - **Maintenant** : la vitesse de décharge des 3 dernières heures. Il faut
//!   au moins 45 minutes d'usage et 6 % perdus pour juger.
//! - **D'habitude** : la vitesse sur les points de plus de 48 h. S'il n'y en
//!   a pas assez (appli installée depuis peu), tout ce qui précède les
//!   3 dernières heures. Il faut au moins 4 h d'usage et 8 % perdus.
//!
//! Anomalie : maintenant ≥ 2 × d'habitude, et au moins 2 % par heure de
//! plus (une souris qui passe de 0,5 à 1 %/h n'inquiète personne).
//!
//! ## La cause suggérée
//!
//! On ne voit que le pourcentage : la cause est une piste, dite comme telle.
//!
//! 1. **La batterie fatigue** : la jauge chute par à-coups (8 % ou plus en
//!    moins de 10 minutes), ou la santé mesurée (`health.rs`) est sous 80 %.
//! 2. **Firmware ou logiciel** : la hausse dure depuis plus d'un jour (la
//!    période entre 48 h et 3 h avant consomme déjà 1,6 × plus que
//!    d'habitude). Typiquement, une mise à jour qui a réactivé l'éclairage
//!    ou coupé la mise en veille.
//! 3. **Usage** sinon : changement récent, comme l'éclairage RGB à fond ou
//!    une fréquence d'interrogation élevée.
//!
//! Tout est pur et testé ; les notifications sont dans `poller.rs`.

use crate::history::Sample;
use crate::sources::DeviceKind;
use serde::Serialize;
use std::collections::HashMap;

/// Au-delà de cet écart entre deux points, l'appareil était éteint.
const MAX_GAP_SECS: u64 = 2 * 3600;
/// Fenêtre « maintenant ».
const RECENT_SECS: u64 = 3 * 3600;
const MIN_RECENT_SECS: u64 = 45 * 60;
const MIN_RECENT_PERCENT: u32 = 6;
/// Référence « d'habitude » : les points plus vieux que ça, si possible.
const USUAL_AFTER_SECS: u64 = 48 * 3600;
const MIN_USUAL_SECS: u64 = 4 * 3600;
const MIN_USUAL_PERCENT: u32 = 8;
/// Seuils de l'anomalie.
const MIN_RATIO: f64 = 2.0;
const MIN_EXTRA_RATE: f64 = 2.0;
/// Hausse qui dure : la période intermédiaire consomme déjà autant de plus.
const LASTING_RATIO: f64 = 1.6;
/// Chute brutale : 8 % en 10 minutes au plus.
const DROP_PERCENT: u8 = 8;
const DROP_SECS: u64 = 10 * 60;
/// Santé sous laquelle on soupçonne la batterie.
const TIRED_HEALTH: u8 = 80;
/// Une seule notification par appareil et par jour.
pub const NOTIFY_EVERY_SECS: u64 = 24 * 3600;

/// Cause probable, envoyée au front en `"usage"`, `"software"` ou `"battery"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Cause {
    /// Usage plus intense : éclairage, fréquence d'interrogation, volume.
    Usage,
    /// Changement qui dure depuis plus d'un jour : firmware ou logiciel.
    Software,
    /// La batterie fatigue : chutes brutales ou santé basse.
    Battery,
}

/// Une décharge inhabituelle (commande `get_anomalies`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Anomaly {
    /// Combien de fois plus vite que d'habitude (arrondi au dixième).
    pub ratio: f64,
    /// Vitesses en % par heure, arrondies au dixième.
    pub recent_rate: f64,
    pub usual_rate: f64,
    pub cause: Cause,
}

/// Pourcentages perdus et secondes, sur batterie.
#[derive(Default)]
struct Drain {
    percent: u32,
    secs: u64,
}

impl Drain {
    fn rate(&self, min_secs: u64, min_percent: u32) -> Option<f64> {
        (self.secs >= min_secs && self.percent >= min_percent)
            .then(|| f64::from(self.percent) / (self.secs as f64 / 3600.0))
    }
}

/// Paires de points utilisables (sur batterie, sans trou, sans hausse) :
/// `(point de départ, point d'arrivée)`.
fn drain_pairs(samples: &[Sample]) -> impl Iterator<Item = (Sample, Sample)> + '_ {
    samples.windows(2).filter_map(|w| {
        let (a, b) = (w[0], w[1]);
        let dt = b.time().saturating_sub(a.time());
        let ok = dt > 0
            && dt <= MAX_GAP_SECS
            && !a.charging()
            && !b.charging()
            && b.percent() <= a.percent();
        ok.then_some((a, b))
    })
}

/// Décharge des paires dont le point d'arrivée tombe dans `[from, to)`.
fn drain_between(samples: &[Sample], from: u64, to: u64) -> Drain {
    let mut drain = Drain::default();
    for (a, b) in drain_pairs(samples) {
        if b.time() >= from && b.time() < to {
            drain.percent += u32::from(a.percent() - b.percent());
            drain.secs += b.time() - a.time();
        }
    }
    drain
}

fn round1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

/// Cherche une décharge inhabituelle. `health` : santé mesurée de la
/// batterie en %, si on la connaît.
pub fn detect(samples: &[Sample], now: u64, health: Option<u8>) -> Option<Anomaly> {
    let recent_from = now.saturating_sub(RECENT_SECS);
    let recent =
        drain_between(samples, recent_from, u64::MAX).rate(MIN_RECENT_SECS, MIN_RECENT_PERCENT)?;

    let old_before = now.saturating_sub(USUAL_AFTER_SECS);
    let (usual, has_middle) =
        match drain_between(samples, 0, old_before).rate(MIN_USUAL_SECS, MIN_USUAL_PERCENT) {
            Some(rate) => (rate, true),
            None => (
                drain_between(samples, 0, recent_from).rate(MIN_USUAL_SECS, MIN_USUAL_PERCENT)?,
                false,
            ),
        };
    if usual <= 0.0 || recent < usual * MIN_RATIO || recent - usual < MIN_EXTRA_RATE {
        return None;
    }

    let sudden_drops = drain_pairs(samples).any(|(a, b)| {
        b.time() >= recent_from
            && b.time() - a.time() <= DROP_SECS
            && a.percent() - b.percent() >= DROP_PERCENT
    });
    let lasting = has_middle
        && drain_between(samples, old_before, recent_from)
            .rate(MIN_USUAL_SECS, MIN_USUAL_PERCENT)
            .is_some_and(|middle| middle >= usual * LASTING_RATIO);
    let cause = if sudden_drops || health.is_some_and(|h| h < TIRED_HEALTH) {
        Cause::Battery
    } else if lasting {
        Cause::Software
    } else {
        Cause::Usage
    };

    Some(Anomaly {
        ratio: round1(recent / usual),
        recent_rate: round1(recent),
        usual_rate: round1(usual),
        cause,
    })
}

/// Cause probable en clair, pour la notification. Le front a ses propres
/// textes (`src/i18n.ts`), un peu plus longs.
pub fn cause_text(cause: Cause, kind: DeviceKind, french: bool) -> &'static str {
    match (cause, kind, french) {
        (Cause::Battery, _, true) => "la batterie fatigue, la jauge chute par à-coups",
        (Cause::Battery, _, false) => "the battery is wearing out, the gauge drops in jumps",
        (Cause::Software, _, true) => {
            "une mise à jour du firmware ou du logiciel a peut-être changé un réglage (éclairage, mise en veille)"
        }
        (Cause::Software, _, false) => {
            "a firmware or software update may have changed a setting (lighting, sleep mode)"
        }
        (Cause::Usage, DeviceKind::Mouse, true) => {
            "éclairage RGB à fond ou fréquence d'interrogation élevée"
        }
        (Cause::Usage, DeviceKind::Mouse, false) => "RGB lighting at full or a high polling rate",
        (Cause::Usage, DeviceKind::Headset, true) => {
            "éclairage RGB, volume très fort ou réduction de bruit"
        }
        (Cause::Usage, DeviceKind::Headset, false) => {
            "RGB lighting, very loud volume or noise cancelling"
        }
        (Cause::Usage, _, true) => "éclairage RGB à fond ou usage plus intense",
        (Cause::Usage, _, false) => "RGB lighting at full or heavier use",
    }
}

/// Se souvient de la dernière notification de chaque appareil, pour ne pas
/// prévenir plus d'une fois par jour.
#[derive(Debug, Default)]
pub struct AnomalyAlerts {
    notified: HashMap<String, u64>,
}

impl AnomalyAlerts {
    /// `true` s'il faut notifier cet appareil maintenant (et le note).
    pub fn should_notify(&mut self, id: &str, now: u64) -> bool {
        match self.notified.get(id) {
            Some(&last) if now.saturating_sub(last) < NOTIFY_EVERY_SECS => false,
            _ => {
                self.notified.insert(id.to_string(), now);
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: u64 = 3600;
    const NOW: u64 = 10 * 24 * H;

    /// Points toutes les 10 minutes de `from` à `to` (secondes avant NOW),
    /// à `rate` % par heure, en partant de `start` %.
    fn run(from: u64, to: u64, start: f64, rate: f64) -> Vec<Sample> {
        let mut out = Vec::new();
        let mut t = NOW - from;
        while t <= NOW - to {
            let elapsed = (t - (NOW - from)) as f64 / 3600.0;
            let p = (start - rate * elapsed).max(0.0);
            out.push(Sample(t, p.round() as u8, 0));
            t += 600;
        }
        out
    }

    /// Habitude à 2 %/h il y a 4 à 3 jours, puis `days` jours plus
    /// récents à `middle` %/h, puis les 3 dernières heures à `recent` %/h.
    fn scenario(middle: f64, recent: f64) -> Vec<Sample> {
        let mut s = run(4 * 24 * H, 3 * 24 * H, 100.0, 2.0);
        // Nuit sans points (trou), puis période intermédiaire.
        s.extend(run(40 * H, 30 * H, 100.0, middle));
        s.extend(run(3 * H, 0, 90.0, recent));
        s
    }

    #[test]
    fn une_decharge_normale_n_alerte_pas() {
        assert_eq!(detect(&scenario(2.0, 2.2), NOW, None), None);
    }

    #[test]
    fn decharge_soudaine_cause_usage() {
        let a = detect(&scenario(2.0, 7.0), NOW, None).unwrap();
        assert_eq!(a.cause, Cause::Usage);
        assert!(a.ratio >= 3.0, "{a:?}");
    }

    #[test]
    fn hausse_qui_dure_cause_logiciel() {
        let a = detect(&scenario(5.0, 7.0), NOW, None).unwrap();
        assert_eq!(a.cause, Cause::Software);
    }

    #[test]
    fn sante_basse_cause_batterie() {
        let a = detect(&scenario(2.0, 7.0), NOW, Some(72)).unwrap();
        assert_eq!(a.cause, Cause::Battery);
    }

    #[test]
    fn chute_brutale_cause_batterie() {
        let mut s = scenario(2.0, 2.0);
        // La jauge décroche de 12 % en 5 minutes.
        let last = *s.last().unwrap();
        s.push(Sample(last.time() + 300, last.percent() - 12, 0));
        let a = detect(&s, last.time() + 300, None).unwrap();
        assert_eq!(a.cause, Cause::Battery);
    }

    #[test]
    fn pas_assez_de_recul_pas_d_alerte() {
        // Seulement 3 h de mesures : pas d'habitude connue.
        assert_eq!(detect(&run(3 * H, 0, 90.0, 8.0), NOW, None), None);
    }

    #[test]
    fn une_petite_hausse_absolue_ne_compte_pas() {
        // 0,5 → 1,5 %/h : trois fois plus, mais 1 %/h de plus seulement.
        let mut s = run(4 * 24 * H, 3 * 24 * H, 100.0, 0.5);
        s.extend(run(3 * H, 0, 90.0, 1.5));
        assert_eq!(detect(&s, NOW, None), None);
    }

    #[test]
    fn la_charge_n_est_pas_une_decharge() {
        let mut s = scenario(2.0, 2.0);
        let last = *s.last().unwrap();
        s.push(Sample(last.time() + 300, 100, 1));
        s.push(Sample(last.time() + 600, 99, 1));
        assert_eq!(detect(&s, last.time() + 600, None), None);
    }

    #[test]
    fn une_notification_par_jour() {
        let mut alerts = AnomalyAlerts::default();
        assert!(alerts.should_notify("s", NOW));
        assert!(!alerts.should_notify("s", NOW + H));
        assert!(alerts.should_notify("autre", NOW + H));
        assert!(alerts.should_notify("s", NOW + 25 * H));
    }
}
