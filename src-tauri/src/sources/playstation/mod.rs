//! Source PlayStation : batterie des manettes DualShock 4 et DualSense,
//! en USB, par l'adaptateur sans fil DualShock 4, ou en Bluetooth quand la
//! manette envoie déjà ses rapports complets (voir [`protocol`]).
//!
//! On ne fait que lire un rapport d'entrée : rien n'est envoyé à la manette.
//!
//! Non vérifié sur du vrai matériel : le format des rapports est couvert par
//! des tests sur des trames construites d'après la documentation publique.

pub mod protocol;

use super::{BatterySource, Device, DeviceKind};
use protocol::Family;

/// Identifiant fabricant USB de Sony.
pub const SONY_VID: u16 = 0x054c;

#[derive(Debug, Clone, Copy)]
pub struct Model {
    pub pid: u16,
    pub key: &'static str,
    pub name: &'static str,
    pub family: Family,
}

/// Modèles connus. L'adaptateur sans fil DualShock 4 se comporte comme une
/// manette branchée en USB.
pub const MODELS: &[Model] = &[
    Model {
        pid: 0x05c4,
        key: "dualshock-4",
        name: "DualShock 4",
        family: Family::DualShock4,
    },
    Model {
        pid: 0x09cc,
        key: "dualshock-4",
        name: "DualShock 4",
        family: Family::DualShock4,
    },
    Model {
        pid: 0x0ba0,
        key: "dualshock-4",
        name: "DualShock 4",
        family: Family::DualShock4,
    },
    Model {
        pid: 0x0ce6,
        key: "dualsense",
        name: "DualSense",
        family: Family::DualSense,
    },
    Model {
        pid: 0x0df2,
        key: "dualsense-edge",
        name: "DualSense Edge",
        family: Family::DualSense,
    },
];

pub fn model_for(pid: u16) -> Option<&'static Model> {
    MODELS.iter().find(|m| m.pid == pid)
}

#[derive(Default)]
pub struct PlayStationSource {
    #[cfg(windows)]
    hid: hid::PlayStationHid,
}

impl PlayStationSource {
    pub fn new() -> Self {
        Self::default()
    }
}

impl BatterySource for PlayStationSource {
    fn name(&self) -> &'static str {
        "playstation"
    }

    fn read(&mut self) -> Vec<Device> {
        #[cfg(windows)]
        {
            self.hid.read()
        }
        #[cfg(not(windows))]
        {
            Vec::new()
        }
    }
}

pub const KIND: DeviceKind = DeviceKind::Controller;

/// Tout l'accès au matériel, compilé uniquement sous Windows.
#[cfg(windows)]
pub mod hid {
    use super::protocol::{self, Reading};
    use super::{model_for, KIND, SONY_VID};
    use crate::sources::Device;
    use hidapi::HidApi;

    /// Collection « manette » (page d'usage Generic Desktop, usage Game Pad).
    const GAMEPAD_USAGE_PAGE: u16 = 0x0001;
    const GAMEPAD_USAGE: u16 = 0x0005;
    /// Nombre de rapports lus au plus par manette. Elles en envoient au moins
    /// un toutes les quelques millisecondes ; l'adaptateur DualShock 4 sans
    /// manette appairée n'en envoie pas, d'où le délai court.
    const MAX_REPORTS: usize = 4;
    const READ_TIMEOUT_MS: i32 = 50;
    /// Le plus long des rapports (DualSense en Bluetooth).
    const REPORT_LEN: usize = 128;

    #[derive(Default)]
    pub struct PlayStationHid {
        api: Option<HidApi>,
    }

    impl PlayStationHid {
        pub fn read(&mut self) -> Vec<Device> {
            if self.api.is_none() {
                self.api = HidApi::new().ok();
            }
            let Some(api) = self.api.as_mut() else {
                return Vec::new();
            };
            if api.reset_devices().is_err() || api.add_devices(SONY_VID, 0).is_err() {
                return Vec::new();
            }

            let mut devices: Vec<Device> = Vec::new();
            for info in api.device_list() {
                let Some(model) = model_for(info.product_id()) else {
                    continue;
                };
                if info.usage_page() != GAMEPAD_USAGE_PAGE || info.usage() != GAMEPAD_USAGE {
                    continue;
                }
                let id = format!("playstation:{}", model.key);
                if devices.iter().any(|d| d.id == id) {
                    continue;
                }
                let Ok(handle) = api.open_path(info.path()) else {
                    continue;
                };
                let mut buf = [0u8; REPORT_LEN];
                for _ in 0..MAX_REPORTS {
                    let Ok(read) = handle.read_timeout(&mut buf, READ_TIMEOUT_MS) else {
                        break;
                    };
                    if read == 0 {
                        break; // rien reçu : manette absente ou en veille
                    }
                    match protocol::parse_report(model.family, &buf[..read]) {
                        Reading::Battery { percent, charging } => {
                            devices.push(Device {
                                id,
                                name: model.name.to_string(),
                                percent,
                                source: "playstation",
                                kind: KIND,
                                charging: Some(charging),
                            });
                            break;
                        }
                        Reading::Error => break,
                        Reading::Unavailable => {}
                    }
                }
            }
            devices
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modeles_connus() {
        assert_eq!(model_for(0x0ce6).map(|m| m.family), Some(Family::DualSense));
        assert_eq!(
            model_for(0x09cc).map(|m| m.family),
            Some(Family::DualShock4)
        );
        assert!(model_for(0x0268).is_none()); // DualShock 3 : non pris en charge
    }
}
