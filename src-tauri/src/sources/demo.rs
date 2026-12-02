//! Source de démonstration : des appareils factices dont la batterie bouge
//! toute seule, pour tester l'interface (icône, couleurs, infobulle,
//! notifications, réglages) sans vrais périphériques.
//!
//! Activée par `npm run dev:demo`, ou en lançant l'appli avec l'argument
//! `--demo` ou la variable d'environnement `BATTERYSTACK_DEMO=1`.
//! En mode démo, les vraies sources sont ignorées et la lecture se fait
//! toutes les quelques secondes au lieu d'une minute.

use super::{BatterySource, Device, DeviceKind};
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
                "Casque démo",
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
                "Manette démo",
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
            "Souris démo",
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
    Device {
        id: format!("demo:{key}"),
        name: name.to_string(),
        percent,
        source: "demo",
        kind,
        charging,
    }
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
    fn la_manette_se_deconnecte_par_moments() {
        assert!(percent_of(&DemoSource::devices_at(0), "demo:manette").is_some());
        assert!(percent_of(&DemoSource::devices_at(4), "demo:manette").is_none());
        assert!(percent_of(&DemoSource::devices_at(6), "demo:manette").is_some());
    }
}
