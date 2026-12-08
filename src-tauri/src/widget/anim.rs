//! Les animations du widget, sans rien de propre à Windows : on garde, pour
//! chaque pastille, où en sont ses mouvements, et on en déduit l'apparence
//! à un instant donné (`ChipLook`). Le rendu (`render.rs`) dessine cette
//! apparence ; la fenêtre (`win32.rs`) redessine tant qu'un mouvement est
//! en cours, puis s'arrête : au repos, toujours aucun CPU.
//!
//! Les mouvements :
//! - **survol** : le fond et le liseré de la pastille apparaissent en fondu,
//!   et disparaissent un peu plus lentement (comme les boutons Fluent) ;
//! - **changement de pourcentage** : les chiffres qui changent roulent,
//!   comme un compteur (vers le haut quand ça monte, vers le bas quand ça
//!   descend), et la jauge glisse jusqu'à sa nouvelle longueur ;
//! - **charge** : un reflet de lumière parcourt la jauge de droite à
//!   gauche, puis une pause, et ainsi de suite ;
//! - **apparition** : le widget entier arrive en fondu (démarrage, sortie
//!   du plein écran).
//!
//! Les animations jouent toujours, même si Windows demande moins
//! d'animations. `Motion::new(false, …)` reste possible pour tout figer
//! (tests, futur réglage).
//!
//! Le temps est passé en paramètre (`now`) : les tests choisissent l'instant.

use super::render::{ChipLook, Item, Roll};
use crate::sources::DeviceKind;
use std::time::{Duration, Instant};

/// Durées, calées sur les animations de Windows 11 (un peu plus lentes au
/// survol : le contour doit apparaître « tout doucement »).
pub const HOVER_IN: Duration = Duration::from_millis(220);
pub const HOVER_OUT: Duration = Duration::from_millis(400);
pub const ROLL: Duration = Duration::from_millis(520);
pub const GAUGE: Duration = Duration::from_millis(700);
pub const APPEAR: Duration = Duration::from_millis(300);
/// Un passage du reflet de charge, puis la pause avant le suivant.
pub const SWEEP: Duration = Duration::from_millis(1_400);
pub const SWEEP_PAUSE: Duration = Duration::from_millis(1_800);
/// Intervalle entre deux images pendant un mouvement (environ 60 par seconde).
pub const FRAME: Duration = Duration::from_millis(16);

/// Décélération « ease out cubic » : rapide au départ, tout en douceur à
/// l'arrivée, comme la courbe des animations Fluent.
pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Une valeur qui glisse de `from` à `to` pendant `duration`.
#[derive(Debug, Clone, Copy)]
struct Tween {
    from: f32,
    to: f32,
    start: Instant,
    duration: Duration,
}

impl Tween {
    fn still(value: f32, now: Instant) -> Self {
        Tween {
            from: value,
            to: value,
            start: now,
            duration: Duration::ZERO,
        }
    }

    fn progress(&self, now: Instant) -> f32 {
        if self.duration.is_zero() {
            return 1.0;
        }
        now.saturating_duration_since(self.start).as_secs_f32() / self.duration.as_secs_f32()
    }

    fn value(&self, now: Instant) -> f32 {
        self.from + (self.to - self.from) * ease_out(self.progress(now))
    }

    fn running(&self, now: Instant) -> bool {
        self.from != self.to && self.progress(now) < 1.0
    }

    /// Repart de la valeur actuelle vers `to` : un survol interrompu
    /// s'inverse sans à-coup.
    fn retarget(&mut self, to: f32, now: Instant, duration: Duration) {
        if self.to == to {
            return;
        }
        *self = Tween {
            from: self.value(now),
            to,
            start: now,
            duration,
        };
    }
}

/// Les mouvements d'une pastille.
#[derive(Debug, Clone)]
struct ChipMotion {
    kind: DeviceKind,
    connected: bool,
    percent: u8,
    hover: Tween,
    gauge: Tween,
    /// Ancien pourcentage et début du roulement des chiffres.
    roll: Option<(u8, Instant)>,
    /// Début de la charge : cadence le reflet.
    charging_since: Option<Instant>,
}

impl ChipMotion {
    fn new(item: &Item, now: Instant) -> Self {
        ChipMotion {
            kind: item.kind,
            connected: item.connected,
            percent: item.percent,
            hover: Tween::still(0.0, now),
            gauge: Tween::still(item.percent as f32, now),
            roll: None,
            charging_since: item.charging.then_some(now),
        }
    }

    fn roll_progress(&self, now: Instant) -> Option<(u8, f32)> {
        let (from, start) = self.roll?;
        let t = now.saturating_duration_since(start).as_secs_f32() / ROLL.as_secs_f32();
        (t < 1.0).then_some((from, ease_out(t)))
    }

    /// Avancement du reflet (0 à 1), ou `None` pendant la pause.
    fn sweep(&self, now: Instant) -> Option<f32> {
        let elapsed = now.saturating_duration_since(self.charging_since?);
        let cycle = (SWEEP + SWEEP_PAUSE).as_millis();
        let phase = (elapsed.as_millis() % cycle) as f32 / SWEEP.as_millis() as f32;
        (phase < 1.0).then_some(phase)
    }

    /// Temps avant le prochain passage du reflet.
    fn until_next_sweep(&self, now: Instant) -> Option<Duration> {
        let elapsed = now.saturating_duration_since(self.charging_since?);
        let cycle = (SWEEP + SWEEP_PAUSE).as_millis();
        let phase = elapsed.as_millis() % cycle;
        Some(Duration::from_millis((cycle - phase) as u64))
    }
}

/// L'état de toutes les animations du widget.
#[derive(Debug, Clone)]
pub struct Motion {
    enabled: bool,
    chips: Vec<ChipMotion>,
    hovered: Option<usize>,
    appear: Tween,
}

impl Motion {
    pub fn new(enabled: bool, now: Instant) -> Self {
        Motion {
            enabled,
            chips: Vec::new(),
            hovered: None,
            appear: Tween::still(1.0, now),
        }
    }

    fn duration(&self, d: Duration) -> Duration {
        if self.enabled {
            d
        } else {
            Duration::ZERO
        }
    }

    /// Nouvelle liste d'appareils. Une pastille qui garde le même type
    /// d'appareil à la même place anime son changement ; les autres
    /// repartent de zéro (comme celle d'un appareil qui se déconnecte ou
    /// revient : pas de chiffres qui roulent depuis l'ancienne valeur).
    pub fn sync(&mut self, items: &[Item], now: Instant) {
        let (roll, gauge) = (self.enabled, self.duration(GAUGE));
        let mut chips = Vec::with_capacity(items.len());
        for (i, item) in items.iter().enumerate() {
            let chip = match self.chips.get(i) {
                Some(old) if old.kind == item.kind && old.connected == item.connected => {
                    let mut chip = old.clone();
                    if chip.percent != item.percent {
                        if roll {
                            chip.roll = Some((chip.percent, now));
                        }
                        chip.percent = item.percent;
                        chip.gauge.retarget(item.percent as f32, now, gauge);
                    }
                    chip.charging_since = match (item.charging, chip.charging_since) {
                        (false, _) => None,
                        (true, Some(since)) => Some(since),
                        (true, None) => Some(now),
                    };
                    chip
                }
                _ => {
                    let mut chip = ChipMotion::new(item, now);
                    if self.hovered == Some(i) {
                        chip.hover = Tween::still(1.0, now);
                    }
                    chip
                }
            };
            chips.push(chip);
        }
        self.chips = chips;
        if self.hovered.is_some_and(|i| i >= self.chips.len()) {
            self.hovered = None;
        }
    }

    /// La souris est passée sur une autre pastille (ou est sortie).
    pub fn set_hovered(&mut self, hovered: Option<usize>, now: Instant) {
        self.hovered = hovered;
        let (fade_in, fade_out) = (self.duration(HOVER_IN), self.duration(HOVER_OUT));
        for (i, chip) in self.chips.iter_mut().enumerate() {
            if hovered == Some(i) {
                chip.hover.retarget(1.0, now, fade_in);
            } else {
                chip.hover.retarget(0.0, now, fade_out);
            }
        }
    }

    pub fn hovered(&self) -> Option<usize> {
        self.hovered
    }

    /// Le widget vient de (ré)apparaître : fondu d'entrée.
    pub fn appear(&mut self, now: Instant) {
        self.appear = Tween::still(0.0, now);
        self.appear.retarget(1.0, now, self.duration(APPEAR));
    }

    /// Opacité de tout le widget, de 0 à 1.
    pub fn opacity(&self, now: Instant) -> f32 {
        self.appear.value(now).clamp(0.0, 1.0)
    }

    /// Apparence de chaque pastille à l'instant `now`.
    pub fn looks(&self, now: Instant) -> Vec<ChipLook> {
        self.chips
            .iter()
            .map(|chip| ChipLook {
                hover: chip.hover.value(now).clamp(0.0, 1.0),
                gauge: chip.gauge.value(now).clamp(0.0, 100.0),
                roll: chip
                    .roll_progress(now)
                    .map(|(from, progress)| Roll { from, progress }),
                sweep: if self.enabled { chip.sweep(now) } else { None },
            })
            .collect()
    }

    /// Dans combien de temps redessiner ? `None` : rien ne bouge, on peut
    /// dormir jusqu'au prochain événement.
    pub fn next_frame(&self, now: Instant) -> Option<Duration> {
        let busy = self.appear.running(now)
            || self.chips.iter().any(|c| {
                c.hover.running(now) || c.gauge.running(now) || c.roll_progress(now).is_some()
            });
        if busy {
            return Some(FRAME);
        }
        if !self.enabled {
            return None;
        }
        if self.chips.iter().any(|c| c.sweep(now).is_some()) {
            return Some(FRAME);
        }
        // En pause entre deux reflets : on se réveille pour le suivant.
        self.chips
            .iter()
            .filter_map(|c| c.until_next_sweep(now))
            .min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(kind: DeviceKind, percent: u8, charging: bool) -> Item {
        Item {
            kind,
            percent,
            charging,
            connected: true,
            mic_muted: false,
        }
    }

    fn ms(v: u64) -> Duration {
        Duration::from_millis(v)
    }

    #[test]
    fn au_repos_rien_ne_bouge() {
        let t0 = Instant::now();
        let mut m = Motion::new(true, t0);
        m.sync(&[item(DeviceKind::Mouse, 50, false)], t0);
        assert_eq!(m.next_frame(t0), None);
        let look = &m.looks(t0)[0];
        assert_eq!((look.hover, look.gauge), (0.0, 50.0));
        assert!(look.roll.is_none() && look.sweep.is_none());
    }

    #[test]
    fn le_contour_apparait_en_douceur_au_survol() {
        let t0 = Instant::now();
        let mut m = Motion::new(true, t0);
        m.sync(&[item(DeviceKind::Mouse, 50, false)], t0);
        m.set_hovered(Some(0), t0);
        let mid = m.looks(t0 + ms(60))[0].hover;
        assert!(mid > 0.0 && mid < 1.0, "fondu en cours : {mid}");
        assert_eq!(m.next_frame(t0 + ms(60)), Some(FRAME));
        assert_eq!(m.looks(t0 + HOVER_IN)[0].hover, 1.0);
        assert_eq!(m.next_frame(t0 + HOVER_IN), None);
    }

    #[test]
    fn un_survol_interrompu_repart_de_la_ou_il_en_etait() {
        let t0 = Instant::now();
        let mut m = Motion::new(true, t0);
        m.sync(&[item(DeviceKind::Mouse, 50, false)], t0);
        m.set_hovered(Some(0), t0);
        let at = t0 + ms(80);
        let before = m.looks(at)[0].hover;
        m.set_hovered(None, at);
        let after = m.looks(at)[0].hover;
        assert!((before - after).abs() < 1e-4);
        assert_eq!(m.looks(at + HOVER_OUT)[0].hover, 0.0);
    }

    #[test]
    fn les_chiffres_roulent_quand_le_pourcentage_change() {
        let t0 = Instant::now();
        let mut m = Motion::new(true, t0);
        m.sync(&[item(DeviceKind::Headset, 39, false)], t0);
        m.sync(&[item(DeviceKind::Headset, 38, false)], t0);
        let look = &m.looks(t0 + ms(100))[0];
        let roll = look.roll.expect("roulement en cours");
        assert_eq!(roll.from, 39);
        assert!(roll.progress > 0.0 && roll.progress < 1.0);
        // La jauge glisse de 39 vers 38.
        assert!(look.gauge < 39.0 && look.gauge > 38.0);
        let end = t0 + GAUGE.max(ROLL);
        assert!(m.looks(end)[0].roll.is_none());
        assert_eq!(m.looks(end)[0].gauge, 38.0);
        assert_eq!(m.next_frame(end), None);
    }

    #[test]
    fn un_appareil_qui_revient_ne_roule_pas() {
        let t0 = Instant::now();
        let mut m = Motion::new(true, t0);
        let offline = Item {
            connected: false,
            ..item(DeviceKind::Headset, 60, false)
        };
        m.sync(&[offline], t0);
        m.sync(&[item(DeviceKind::Headset, 55, false)], t0);
        let look = &m.looks(t0)[0];
        assert!(look.roll.is_none());
        assert_eq!(look.gauge, 55.0);
    }

    #[test]
    fn un_autre_appareil_a_la_meme_place_ne_roule_pas() {
        let t0 = Instant::now();
        let mut m = Motion::new(true, t0);
        m.sync(&[item(DeviceKind::Headset, 39, false)], t0);
        m.sync(&[item(DeviceKind::Mouse, 80, false)], t0);
        let look = &m.looks(t0)[0];
        assert!(look.roll.is_none());
        assert_eq!(look.gauge, 80.0);
    }

    #[test]
    fn le_reflet_de_charge_passe_puis_fait_une_pause() {
        let t0 = Instant::now();
        let mut m = Motion::new(true, t0);
        m.sync(&[item(DeviceKind::Mouse, 60, false)], t0);
        m.sync(&[item(DeviceKind::Mouse, 60, true)], t0);
        assert_eq!(m.looks(t0)[0].sweep, Some(0.0));
        assert_eq!(m.next_frame(t0 + ms(500)), Some(FRAME));
        let pause = t0 + SWEEP + ms(200);
        assert_eq!(m.looks(pause)[0].sweep, None);
        // Pendant la pause, on dort jusqu'au prochain passage.
        assert_eq!(m.next_frame(pause), Some(SWEEP_PAUSE - ms(200)));
        assert!(m.looks(t0 + SWEEP + SWEEP_PAUSE)[0].sweep.is_some());
        // Débranché : plus de reflet ni de réveil.
        m.sync(&[item(DeviceKind::Mouse, 60, false)], pause);
        assert_eq!(m.next_frame(pause), None);
    }

    #[test]
    fn moins_d_animations_tout_est_instantane() {
        let t0 = Instant::now();
        let mut m = Motion::new(false, t0);
        m.sync(&[item(DeviceKind::Mouse, 39, true)], t0);
        m.sync(&[item(DeviceKind::Mouse, 38, true)], t0);
        m.set_hovered(Some(0), t0);
        m.appear(t0);
        let look = &m.looks(t0)[0];
        assert_eq!((look.hover, look.gauge), (1.0, 38.0));
        assert!(look.roll.is_none() && look.sweep.is_none());
        assert_eq!(m.opacity(t0), 1.0);
        assert_eq!(m.next_frame(t0), None);
    }

    #[test]
    fn le_widget_apparait_en_fondu() {
        let t0 = Instant::now();
        let mut m = Motion::new(true, t0);
        m.appear(t0);
        assert_eq!(m.opacity(t0), 0.0);
        assert!(m.opacity(t0 + ms(100)) > 0.0);
        assert_eq!(m.opacity(t0 + APPEAR), 1.0);
    }
}
