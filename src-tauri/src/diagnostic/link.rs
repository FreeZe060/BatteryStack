//! Qualité de connexion : décrochages et temps de réponse de chaque appareil.
//!
//! Rien n'est envoyé aux appareils en plus : on regarde les lectures que
//! BatteryStack fait déjà (voir `poller.rs`).
//!
//! - **Temps de réponse** : la durée de la lecture de la source, divisée par
//!   le nombre d'appareils qu'elle a trouvés. Pour un dongle, c'est surtout
//!   l'aller-retour radio entre le dongle et l'appareil (le dongle répond
//!   « occupé » tant que la souris n'a pas répondu). Le Bluetooth et les
//!   manettes Xbox sont lus dans Windows, sans aller-retour : pas de temps
//!   de réponse pour eux.
//! - **Décrochage** : l'appareil ne répond plus alors que tu utilisais le PC
//!   (clavier ou souris touchés dans les 30 dernières secondes), puis revient
//!   peu après. Une souris qui s'endort pendant que tu es absent ne compte
//!   pas : personne ne touchait le PC.
//!
//! Tout est en mémoire, depuis le lancement de l'appli : rien n'est écrit
//! sur le disque. Fichier pur, testé sur Linux.

use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Temps de réponse gardés par appareil (une heure à une lecture par minute).
pub const WINDOW: usize = 60;
/// Mesures nécessaires avant de juger la qualité.
pub const MIN_READS: u32 = 5;
/// Une absence plus courte que ça (ou qu'un intervalle de lecture et demi)
/// est un décrochage ; plus longue, l'appareil a sans doute été éteint.
pub const DROP_GAP_SECS: u64 = 180;
/// Les décrochages comptés sont ceux des dernières 24 heures.
pub const DAY_SECS: u64 = 86_400;
/// En dessous de cet écart avec le meilleur temps connu, on ne parle pas de
/// ralentissement : quelques dizaines de millisecondes, c'est du bruit USB.
const SLOW_MARGIN_MS: u32 = 40;

/// Ce qu'une source a donné à une lecture : sa durée et ses appareils.
#[derive(Debug, Clone)]
pub struct SourceRead {
    pub source: &'static str,
    pub elapsed_ms: u32,
    pub ids: Vec<String>,
}

/// Le temps de lecture de cette source mesure-t-il un aller-retour radio ?
pub fn is_radio_timed(source: &str) -> bool {
    !matches!(source, "bluetooth" | "xbox" | "demo")
}

/// Verdict sur la connexion d'un appareil.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Quality {
    /// Pas encore assez de lectures pour juger.
    Learning,
    Good,
    Fair,
    Poor,
}

impl Quality {
    pub fn is_unstable(self) -> bool {
        matches!(self, Quality::Fair | Quality::Poor)
    }
}

/// Une absence en cours.
#[derive(Debug, Clone, Copy)]
struct Absence {
    /// Première lecture sans réponse.
    since: u64,
    /// Le PC était-il utilisé à ce moment-là ?
    while_active: bool,
}

#[derive(Debug, Default)]
struct Log {
    timed: bool,
    latencies: VecDeque<u32>,
    /// Meilleure médiane vue depuis le lancement : la référence de
    /// « d'habitude » pour repérer un ralentissement.
    best_median: Option<u32>,
    reads: u32,
    /// Lectures sans réponse pendant que le PC était utilisé.
    misses: u32,
    /// Horodatages des décrochages (24 dernières heures).
    drops: Vec<u64>,
    absent: Option<Absence>,
    last_seen: u64,
}

/// Ce que l'écran « Diagnostic » montre pour un appareil.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkView {
    pub id: String,
    pub connected: bool,
    /// Faux pour le Bluetooth et les manettes Xbox (pas de temps de réponse).
    pub timed: bool,
    pub median_ms: Option<u32>,
    pub p90_ms: Option<u32>,
    /// Meilleur temps habituel depuis le lancement.
    pub best_ms: Option<u32>,
    /// Derniers temps de réponse, du plus ancien au plus récent (mini-courbe).
    pub recent_ms: Vec<u32>,
    pub drops: u32,
    /// Secondes Unix du dernier décrochage.
    pub last_drop: Option<u64>,
    pub misses: u32,
    pub reads: u32,
    /// Le temps de réponse a au moins doublé par rapport à d'habitude.
    pub slow: bool,
    /// Temps de réponse très irréguliers d'une lecture à l'autre.
    pub jittery: bool,
    pub quality: Quality,
}

/// Le suivi de tous les appareils, gardé dans l'état de l'appli.
#[derive(Debug, Default)]
pub struct LinkTracker {
    logs: BTreeMap<String, Log>,
    /// Première lecture observée (secondes Unix).
    since: Option<u64>,
}

impl LinkTracker {
    /// Note une lecture complète de toutes les sources.
    /// `interval_secs` : intervalle de lecture actuel ; `user_active` : le
    /// clavier ou la souris ont servi dans les 30 dernières secondes.
    pub fn observe(
        &mut self,
        reads: &[SourceRead],
        now: u64,
        interval_secs: u64,
        user_active: bool,
    ) {
        self.since.get_or_insert(now);
        let gap = DROP_GAP_SECS.max(interval_secs + interval_secs / 2);
        let mut present = BTreeSet::new();
        for read in reads {
            if read.ids.is_empty() {
                continue;
            }
            let share = read.elapsed_ms / read.ids.len() as u32;
            let timed = is_radio_timed(read.source);
            for id in &read.ids {
                present.insert(id.as_str());
                let log = self.logs.entry(id.clone()).or_default();
                log.timed = timed;
                log.reads += 1;
                log.last_seen = now;
                if timed {
                    log.latencies.push_back(share);
                    while log.latencies.len() > WINDOW {
                        log.latencies.pop_front();
                    }
                    // La référence ne se fixe que sur une fenêtre assez longue,
                    // pour ne pas retenir un coup de chance isolé.
                    if log.latencies.len() >= MIN_READS as usize {
                        let recent = recent_median(&log.latencies);
                        log.best_median = Some(log.best_median.map_or(recent, |b| b.min(recent)));
                    }
                }
                if let Some(absence) = log.absent.take() {
                    if absence.while_active && now.saturating_sub(absence.since) <= gap {
                        log.drops.push(now);
                    }
                }
            }
        }
        for (id, log) in self.logs.iter_mut() {
            if !present.contains(id.as_str()) && log.absent.is_none() {
                log.absent = Some(Absence {
                    since: now,
                    while_active: user_active,
                });
                if user_active {
                    log.misses += 1;
                }
            }
            log.drops.retain(|&t| now.saturating_sub(t) < DAY_SECS);
        }
        // Un appareil absent depuis plus d'un jour sort du diagnostic.
        self.logs
            .retain(|_, log| now.saturating_sub(log.last_seen) < DAY_SECS);
    }

    /// Première lecture observée.
    pub fn since(&self) -> Option<u64> {
        self.since
    }

    /// Le diagnostic de chaque appareil suivi, connectés d'abord.
    pub fn views(&self) -> Vec<LinkView> {
        let mut views: Vec<LinkView> = self.logs.iter().map(|(id, log)| view(id, log)).collect();
        views.sort_by_key(|v| !v.connected);
        views
    }
}

fn view(id: &str, log: &Log) -> LinkView {
    let mut sorted: Vec<u32> = log.latencies.iter().copied().collect();
    sorted.sort_unstable();
    let median = percentile(&sorted, 50);
    let p90 = percentile(&sorted, 90);
    let recent = (log.latencies.len() >= MIN_READS as usize).then(|| recent_median(&log.latencies));
    let slow = match (recent, log.best_median) {
        (Some(recent), Some(best)) => recent >= best * 2 && recent - best >= SLOW_MARGIN_MS,
        _ => false,
    };
    let jittery = match (median, p90) {
        (Some(m), Some(p)) if sorted.len() >= MIN_READS as usize => {
            p >= m * 2 && p - m >= SLOW_MARGIN_MS * 2
        }
        _ => false,
    };
    let drops = log.drops.len() as u32;
    let much_slower = match (recent, log.best_median) {
        (Some(recent), Some(best)) => slow && recent >= best * 3,
        _ => false,
    };
    let quality = if drops >= 3 || much_slower {
        Quality::Poor
    } else if drops > 0 || slow || jittery {
        Quality::Fair
    } else if log.reads < MIN_READS {
        Quality::Learning
    } else {
        Quality::Good
    };
    LinkView {
        id: id.to_string(),
        connected: log.absent.is_none(),
        timed: log.timed,
        median_ms: median,
        p90_ms: p90,
        best_ms: log.best_median,
        recent_ms: log.latencies.iter().copied().collect(),
        drops,
        last_drop: log.drops.last().copied(),
        misses: log.misses,
        reads: log.reads,
        slow,
        jittery,
        quality,
    }
}

/// Médiane des 5 dernières mesures : le temps de réponse « en ce moment ».
fn recent_median(latencies: &VecDeque<u32>) -> u32 {
    let mut last: Vec<u32> = latencies
        .iter()
        .rev()
        .take(MIN_READS as usize)
        .copied()
        .collect();
    last.sort_unstable();
    last[last.len() / 2]
}

/// Centile d'une liste triée (méthode du rang le plus proche).
fn percentile(sorted: &[u32], p: usize) -> Option<u32> {
    if sorted.is_empty() {
        return None;
    }
    let rank = (p * sorted.len()).div_ceil(100).max(1);
    Some(sorted[rank - 1])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(source: &'static str, ms: u32, ids: &[&str]) -> SourceRead {
        SourceRead {
            source,
            elapsed_ms: ms,
            ids: ids.iter().map(|s| s.to_string()).collect(),
        }
    }

    fn feed(tracker: &mut LinkTracker, start: u64, count: u64, ms: u32) -> u64 {
        for i in 0..count {
            tracker.observe(
                &[read("razer", ms, &["razer:naga"])],
                start + i * 60,
                60,
                true,
            );
        }
        start + count * 60
    }

    #[test]
    fn connexion_stable() {
        let mut t = LinkTracker::default();
        feed(&mut t, 1_000, 10, 110);
        let v = &t.views()[0];
        assert_eq!(v.quality, Quality::Good);
        assert_eq!(v.median_ms, Some(110));
        assert_eq!(v.drops, 0);
        assert!(v.timed && v.connected);
    }

    #[test]
    fn apprend_avant_de_juger() {
        let mut t = LinkTracker::default();
        feed(&mut t, 1_000, 2, 110);
        assert_eq!(t.views()[0].quality, Quality::Learning);
    }

    #[test]
    fn absence_pendant_l_usage_puis_retour_rapide_est_un_decrochage() {
        let mut t = LinkTracker::default();
        let now = feed(&mut t, 1_000, 6, 110);
        // Plus de réponse alors que le PC est utilisé…
        t.observe(&[read("razer", 5, &[])], now, 60, true);
        assert!(!t.views()[0].connected);
        assert_eq!(t.views()[0].misses, 1);
        // … puis retour une minute plus tard.
        t.observe(&[read("razer", 110, &["razer:naga"])], now + 60, 60, true);
        let v = &t.views()[0];
        assert_eq!(v.drops, 1);
        assert_eq!(v.last_drop, Some(now + 60));
        assert_eq!(v.quality, Quality::Fair);
    }

    #[test]
    fn la_veille_pendant_une_absence_ne_compte_pas() {
        let mut t = LinkTracker::default();
        let now = feed(&mut t, 1_000, 6, 110);
        // Personne ne touche le PC : la souris s'endort.
        t.observe(&[read("razer", 5, &[])], now, 60, false);
        t.observe(&[read("razer", 110, &["razer:naga"])], now + 60, 60, true);
        assert_eq!(t.views()[0].drops, 0);
        assert_eq!(t.views()[0].misses, 0);
    }

    #[test]
    fn une_longue_absence_n_est_pas_un_decrochage() {
        let mut t = LinkTracker::default();
        let now = feed(&mut t, 1_000, 6, 110);
        t.observe(&[read("hyperx", 5, &[])], now, 60, true);
        // Casque éteint pendant une heure.
        t.observe(
            &[read("razer", 110, &["razer:naga"])],
            now + 3_600,
            60,
            true,
        );
        assert_eq!(t.views()[0].drops, 0);
    }

    #[test]
    fn trois_decrochages_donnent_une_mauvaise_connexion() {
        let mut t = LinkTracker::default();
        let mut now = feed(&mut t, 1_000, 6, 110);
        for _ in 0..3 {
            t.observe(&[], now, 60, true);
            now = feed(&mut t, now + 60, 2, 110);
        }
        let v = &t.views()[0];
        assert_eq!(v.drops, 3);
        assert_eq!(v.quality, Quality::Poor);
    }

    #[test]
    fn les_decrochages_de_plus_d_un_jour_sont_oublies() {
        let mut t = LinkTracker::default();
        let now = feed(&mut t, 1_000, 6, 110);
        t.observe(&[], now, 60, true);
        let now = feed(&mut t, now + 60, 1, 110);
        assert_eq!(t.views()[0].drops, 1);
        feed(&mut t, now + DAY_SECS, 6, 110);
        assert_eq!(t.views()[0].drops, 0);
    }

    #[test]
    fn repere_un_ralentissement() {
        let mut t = LinkTracker::default();
        let now = feed(&mut t, 1_000, 10, 60);
        feed(&mut t, now, 5, 150);
        let v = &t.views()[0];
        assert!(v.slow);
        assert_eq!(v.best_ms, Some(60));
        assert_eq!(v.quality, Quality::Fair);
        // Trois fois plus lent : mauvaise connexion.
        let mut t = LinkTracker::default();
        let now = feed(&mut t, 1_000, 10, 60);
        feed(&mut t, now, 5, 250);
        assert_eq!(t.views()[0].quality, Quality::Poor);
    }

    #[test]
    fn quelques_millisecondes_de_plus_ne_sont_pas_un_ralentissement() {
        let mut t = LinkTracker::default();
        let now = feed(&mut t, 1_000, 10, 8);
        feed(&mut t, now, 5, 30);
        assert!(!t.views()[0].slow);
    }

    #[test]
    fn le_bluetooth_n_a_pas_de_temps_de_reponse() {
        let mut t = LinkTracker::default();
        for i in 0..6 {
            t.observe(
                &[read("bluetooth", 40, &["bluetooth:x"])],
                1_000 + i * 60,
                60,
                true,
            );
        }
        let v = &t.views()[0];
        assert!(!v.timed);
        assert_eq!(v.median_ms, None);
        assert_eq!(v.quality, Quality::Good);
    }

    #[test]
    fn le_temps_est_partage_entre_les_appareils_d_une_source() {
        let mut t = LinkTracker::default();
        t.observe(
            &[read("logitech", 200, &["logi:a", "logi:b"])],
            1_000,
            60,
            true,
        );
        assert_eq!(t.views()[0].median_ms, Some(100));
    }

    #[test]
    fn centiles() {
        let data: Vec<u32> = (1..=10).collect();
        assert_eq!(percentile(&data, 50), Some(5));
        assert_eq!(percentile(&data, 90), Some(9));
        assert_eq!(percentile(&[], 50), None);
    }
}
