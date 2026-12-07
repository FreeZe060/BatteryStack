//! Source de démonstration : des appareils factices dont la batterie bouge
//! toute seule, pour tester l'interface (icône, couleurs, infobulle,
//! notifications, réglages) sans vrais périphériques.
//!
//! Activée par `npm run dev:demo`, ou en lançant l'appli avec l'argument
//! `--demo` ou la variable d'environnement `BATTERYSTACK_DEMO=1`.
//! En mode démo, les vraies sources sont ignorées et la lecture se fait
//! toutes les quelques secondes au lieu d'une minute.

use super::{BatterySource, Device, DeviceKind};
use crate::health::{month_key, Month};
use crate::history::Sample;
use crate::known::KnownDevice;
use crate::records::{Best, DeviceRecords, Run};
use std::time::Duration;

/// Intervalle entre deux lectures en mode démo, pour voir les changements vite.
pub const DEMO_INTERVAL: Duration = Duration::from_secs(3);

/// Le mode démo est-il demandé ?
pub fn is_enabled() -> bool {
    std::env::args().any(|arg| arg == "--demo")
        || std::env::var("BATTERYSTACK_DEMO").is_ok_and(|v| v == "1")
}

#[derive(Default)]
pub struct DemoSource {
    /// Nombre de lectures depuis le démarrage : tout le scénario en découle.
    tick: u32,
}

impl DemoSource {
    pub fn new() -> Self {
        Self::default()
    }

    /// Les appareils à la lecture numéro `tick`. Fonction pure, testée.
    fn devices_at(tick: u32) -> Vec<Device> {
        let mut devices = vec![
            // Descend de 100 % à 0 % par pas de 8, puis recommence :
            // l'icône passe par le vert, l'orange et le rouge (avec notification).
            demo_device(
                "casque",
                crate::i18n::tr("Casque démo", "Demo headset"),
                DeviceKind::Headset,
                100u32.saturating_sub((tick % 14) * 8) as u8,
                Some(false),
            ),
            Self::charging_mouse(tick),
        ];
        // Connectée 4 lectures sur 6 : montre un appareil qui disparaît du
        // tray puis revient (déconnexion, mise en veille).
        if tick % 6 < 4 {
            devices.push(demo_device(
                "manette",
                crate::i18n::tr("Manette démo", "Demo controller"),
                DeviceKind::Controller,
                35,
                // Comme une manette Bluetooth : l'état de charge est inconnu.
                None,
            ));
        }
        devices
    }

    /// La souris charge de 64 % à 100 % (éclair sur l'icône, puis
    /// notification « chargée »), reste branchée un moment, est débranchée,
    /// puis recommence. Un cycle dure 12 lectures.
    fn charging_mouse(tick: u32) -> Device {
        let phase = tick % 12;
        let percent = (64 + phase * 6).min(100) as u8;
        demo_device(
            "souris",
            crate::i18n::tr("Souris démo", "Demo mouse"),
            DeviceKind::Mouse,
            percent,
            Some(phase < 9),
        )
    }
}

fn demo_device(
    key: &str,
    name: &str,
    kind: DeviceKind,
    percent: u8,
    charging: Option<bool>,
) -> Device {
    let id = format!("demo:{key}");
    // Une version de firmware factice, pour le journal des appareils.
    crate::firmware::note(&id, "v1.04");
    Device {
        id,
        name: name.to_string(),
        percent,
        source: "demo",
        kind,
        charging,
    }
}

/// Des appareils « déjà vus » mais jamais connectés pendant la démo, pour
/// voir l'état « Non connecté » sans rien débrancher.
pub fn known_seed(now: u64) -> Vec<KnownDevice> {
    vec![
        KnownDevice {
            id: "demo:clavier".into(),
            name: crate::i18n::tr("Clavier démo", "Demo keyboard").into(),
            source: "demo".into(),
            kind: DeviceKind::Keyboard,
            percent: 58,
            charging: Some(false),
            first_seen: now - 20 * 24 * 3600,
            last_seen: now - 26 * 3600,
        },
        KnownDevice {
            id: "demo:ecouteurs".into(),
            name: crate::i18n::tr("Écouteurs démo", "Demo earbuds").into(),
            source: "demo".into(),
            kind: DeviceKind::Headset,
            percent: 12,
            charging: None,
            first_seen: now - 9 * 24 * 3600,
            last_seen: now - 3 * 3600,
        },
    ]
}

/// Une semaine d'historique inventée pour les appareils démo, afin de voir
/// les courbes des réglages sans attendre 7 jours. Simulée par pas de
/// 30 minutes : l'appareil se vide pendant les heures où on s'en sert, et
/// on le recharge quand il descend trop bas.
pub fn history_seed(now: u64) -> Vec<(String, Vec<Sample>)> {
    // (clé, % perdus par heure d'utilisation, heures d'utilisation, recharge sous, % repris par heure)
    let profiles: [(&str, f32, std::ops::Range<u64>, f32, f32); 3] = [
        ("casque", 6.5, 9..23, 15.0, 45.0),
        ("souris", 2.2, 8..24, 20.0, 60.0),
        ("manette", 9.0, 19..23, 10.0, 35.0),
    ];
    const STEP: u64 = 30 * 60;
    let start = now - crate::history::RETENTION_SECS;
    profiles
        .into_iter()
        .map(|(key, drain, hours, recharge_below, charge_rate)| {
            let mut percent: f32 = 85.0;
            let mut charging = false;
            let mut samples = Vec::new();
            let mut t = start;
            while t <= now {
                let hour = (t / 3600) % 24;
                if charging {
                    percent += charge_rate / 2.0;
                    if percent >= 100.0 {
                        percent = 100.0;
                        charging = false;
                    }
                } else if hours.contains(&hour) {
                    // Petite variation d'une heure à l'autre, sans hasard :
                    // la même semaine à chaque lancement.
                    let wobble = ((t / STEP) % 5) as f32 * 0.1 + 0.8;
                    percent = (percent - drain / 2.0 * wobble).max(0.0);
                    if percent <= recharge_below {
                        charging = true;
                    }
                }
                samples.push(Sample(t, percent.round() as u8, u8::from(charging)));
                t += STEP;
            }
            (format!("demo:{key}"), samples)
        })
        .collect()
}

/// Un an de santé inventé pour les appareils démo : la souris s'use
/// doucement (46 h par charge au début, 41 h aujourd'hui), le casque
/// davantage, et le mois en cours n'a pas encore assez de mesures.
pub fn health_seed(now: u64) -> Vec<(String, std::collections::BTreeMap<String, Month>)> {
    const H: u64 = 3600;
    const MONTH: u64 = 30 * 24 * H;
    // (clé, autonomie du 1er mois en h, perte par mois en h, usage par mois en h)
    let profiles: [(&str, f64, f64, u64); 2] =
        [("souris", 46.0, 0.45, 120), ("casque", 15.0, 0.3, 90)];
    profiles
        .into_iter()
        .map(|(key, first, loss, used)| {
            let months = (0..12u64)
                .map(|i| {
                    let t = now - (11 - i) * MONTH;
                    // Petite variation d'un mois à l'autre, sans hasard.
                    let wobble = [0.0, 0.6, -0.4, 0.3, -0.2][(i % 5) as usize];
                    let hours = first - loss * i as f64 + wobble;
                    let used = if i == 11 { 3 } else { used };
                    let dropped = (used as f64 / hours * 100.0).round() as u32;
                    (month_key(t), Month(dropped, used * H))
                })
                .collect();
            (format!("demo:{key}"), months)
        })
        .collect()
}

/// Deux mois de records inventés pour les appareils démo, avec des badges
/// à des paliers différents (or, argent, bronze, encore verrouillé).
pub fn records_seed(now: u64) -> Vec<(String, DeviceRecords)> {
    const H: u64 = 3600;
    const D: u64 = 24 * H;
    // Un carnet de départ : suivi depuis `since`, série en cours depuis
    // `streak`, plus longue décharge (`span` en calendrier, `usage` en
    // heures) terminée il y a `ago`, et une décharge en cours de 2 jours.
    let base = |since: u64, streak: u64, span: u64, usage: u64, ago: u64| DeviceRecords {
        since: now - since,
        last: now,
        streak_from: now - streak,
        longest_span: Some(Best(span, now - ago)),
        longest_use: Some(Best(usage, now - ago)),
        run: Some(Run {
            from: now - 2 * D,
            used: 9 * H,
            dropped: 24,
        }),
        ..DeviceRecords::default()
    };
    let mouse = DeviceRecords {
        used: 210 * H,
        charges: 9,
        zen_charges: 8,
        close_calls: 1,
        ..base(64 * D, 41 * D, 269 * H, 52 * H, 9 * D)
    };
    let headset = DeviceRecords {
        best_streak: 23 * D,
        flats: 2,
        used: 96 * H,
        charges: 38,
        zen_charges: 11,
        close_calls: 3,
        ..base(64 * D, 12 * D, 50 * H, 26 * H, 3 * D)
    };
    let controller = DeviceRecords {
        used: 14 * H,
        charges: 5,
        zen_charges: 2,
        ..base(20 * D, 20 * D, 79 * H, 11 * H, 6 * D)
    };
    [
        ("souris", mouse),
        ("casque", headset),
        ("manette", controller),
    ]
    .into_iter()
    .map(|(key, records)| (format!("demo:{key}"), records))
    .collect()
}

/// Six mois de bilan énergie inventés : la souris est rechargée sagement,
/// le casque souvent à plat et laissé branché la nuit (de quoi montrer les
/// conseils sur les habitudes).
pub fn energy_seed(now: u64) -> Vec<(String, crate::energy::DeviceEnergy)> {
    use crate::energy::Month as EnergyMonth;
    const H: u64 = 3600;
    const MONTH: u64 = 30 * 24 * H;
    // (clé, recharges par mois, % repris par recharge, profondes sur 10, h à 100 % par recharge)
    let profiles: [(&str, u32, u32, u32, u64); 3] = [
        ("souris", 5, 78, 1, 1),
        ("casque", 11, 88, 6, 6),
        ("manette", 4, 85, 4, 0),
    ];
    profiles
        .into_iter()
        .map(|(key, charges, each, deep, full)| {
            let months = (0..6u64)
                .map(|i| {
                    let t = now - (5 - i) * MONTH;
                    // Petite variation d'un mois à l'autre, sans hasard.
                    let wobble = [0, 1, -1, 2, 0, -2][i as usize];
                    let n = (charges as i32 + wobble).max(1) as u32;
                    let n = if i == 5 { n / 3 + 1 } else { n };
                    let month = EnergyMonth(n, n * each, n * deep / 10, u64::from(n) * full * H);
                    (month_key(t), month)
                })
                .collect();
            let device = crate::energy::DeviceEnergy {
                since: now - 6 * MONTH,
                months,
            };
            (format!("demo:{key}"), device)
        })
        .collect()
}

impl BatterySource for DemoSource {
    fn name(&self) -> &'static str {
        "demo"
    }

    fn read(&mut self) -> Vec<Device> {
        let devices = Self::devices_at(self.tick);
        self.tick = self.tick.wrapping_add(1);
        devices
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn percent_of(devices: &[Device], id: &str) -> Option<u8> {
        devices.iter().find(|d| d.id == id).map(|d| d.percent)
    }

    #[test]
    fn le_casque_descend_puis_repart_a_100() {
        assert_eq!(
            percent_of(&DemoSource::devices_at(0), "demo:casque"),
            Some(100)
        );
        assert_eq!(
            percent_of(&DemoSource::devices_at(10), "demo:casque"),
            Some(20)
        );
        assert_eq!(
            percent_of(&DemoSource::devices_at(13), "demo:casque"),
            Some(0)
        );
        assert_eq!(
            percent_of(&DemoSource::devices_at(14), "demo:casque"),
            Some(100)
        );
    }

    #[test]
    fn la_souris_charge_jusqu_a_100_puis_est_debranchee() {
        let mouse = |tick| {
            DemoSource::devices_at(tick)
                .into_iter()
                .find(|d| d.id == "demo:souris")
                .unwrap()
        };
        assert_eq!((mouse(0).percent, mouse(0).charging), (64, Some(true)));
        assert_eq!((mouse(6).percent, mouse(6).charging), (100, Some(true)));
        assert_eq!((mouse(9).percent, mouse(9).charging), (100, Some(false)));
        assert_eq!(mouse(12).percent, 64);
    }

    #[test]
    fn l_historique_demo_couvre_7_jours() {
        let now = 1_733_150_000;
        let seed = history_seed(now);
        assert_eq!(seed.len(), 3);
        for (_, samples) in seed {
            assert_eq!(samples.len(), 7 * 48 + 1);
            assert!(samples.iter().all(|s| s.percent() <= 100));
            // Au moins une recharge dans la semaine.
            assert!(samples.iter().any(Sample::charging));
        }
    }

    #[test]
    fn la_manette_se_deconnecte_par_moments() {
        assert!(percent_of(&DemoSource::devices_at(0), "demo:manette").is_some());
        assert!(percent_of(&DemoSource::devices_at(4), "demo:manette").is_none());
        assert!(percent_of(&DemoSource::devices_at(6), "demo:manette").is_some());
    }
}
