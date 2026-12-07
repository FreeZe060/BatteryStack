//! Source Turtle Beach : batterie de la souris Kone Pro Air (gamme ROCCAT,
//! rachetée par Turtle Beach), via son dongle ou son câble.
//!
//! Les périphériques ROCCAT gardent l'identifiant fabricant `0x1E7D`. Le
//! dialogue passe par l'interface USB des LED (n° 2 sur le dongle, n° 1 en
//! câble) : on y écrit une requête, puis on lit les rapports qui arrivent
//! jusqu'à trouver la réponse (voir [`protocol`]).
//!
//! Les autres souris (Kone XP Air, Burst Pro Air, Kain 200…) et les casques
//! (Stealth, Elo 7.1 Air) ne sont pas couverts : leur batterie n'est pas
//! documentée publiquement de façon fiable, ou n'arrive que par des
//! rapports spontanés.
//!
//! Non vérifié sur du vrai matériel : identifiants et trames d'après la
//! documentation publique du projet Eruption, code réécrit.

pub mod protocol;

use super::{BatterySource, Device};

/// Identifiant fabricant USB de ROCCAT (Turtle Beach).
pub const ROCCAT_VID: u16 = 0x1e7d;

#[derive(Debug, Clone, Copy)]
pub struct Model {
    pub pid: u16,
    /// Clé stable, partagée entre le dongle et le câble.
    pub key: &'static str,
    pub name: &'static str,
    /// Interface USB qui répond au protocole.
    pub interface: i32,
    /// Souris branchée en câble : elle charge.
    pub wired: bool,
}

/// Modèles connus : une ligne pour le dongle, une pour le câble.
pub const MODELS: &[Model] = &[
    Model {
        pid: 0x2c8e,
        key: "kone-pro-air",
        name: "Turtle Beach Kone Pro Air",
        interface: 2,
        wired: false,
    },
    Model {
        pid: 0x2c92,
        key: "kone-pro-air",
        name: "Turtle Beach Kone Pro Air",
        interface: 1,
        wired: true,
    },
];

pub fn model_for(pid: u16) -> Option<&'static Model> {
    MODELS.iter().find(|m| m.pid == pid)
}

#[derive(Default)]
pub struct TurtleBeachSource {
    #[cfg(windows)]
    hid: hid::TurtleBeachHid,
}

impl TurtleBeachSource {
    pub fn new() -> Self {
        Self::default()
    }
}

impl BatterySource for TurtleBeachSource {
    fn name(&self) -> &'static str {
        "turtle-beach"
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

/// Tout l'accès au matériel, compilé uniquement sous Windows.
#[cfg(windows)]
pub mod hid {
    use super::protocol::{self, Command};
    use super::{model_for, Model, ROCCAT_VID};
    use crate::sources::{Device, DeviceKind};
    use hidapi::{HidApi, HidDevice};
    use std::collections::HashMap;
    use std::ffi::CString;
    use std::time::{Duration, Instant};

    /// Temps maximal pour obtenir une réponse.
    const REPLY_TIMEOUT: Duration = Duration::from_millis(500);
    /// Durée d'une lecture individuelle (on boucle jusqu'à `REPLY_TIMEOUT`).
    const READ_SLICE_MS: i32 = 100;

    #[derive(Default)]
    pub struct TurtleBeachHid {
        api: Option<HidApi>,
        /// Collection qui a répondu la dernière fois, par modèle.
        working_path: HashMap<&'static str, CString>,
    }

    impl TurtleBeachHid {
        pub fn read(&mut self) -> Vec<Device> {
            if self.api.is_none() {
                self.api = HidApi::new().ok();
            }
            let Some(api) = self.api.as_mut() else {
                return Vec::new();
            };
            if api.reset_devices().is_err() || api.add_devices(ROCCAT_VID, 0).is_err() {
                return Vec::new();
            }

            let mut candidates: Vec<(&'static Model, CString)> = api
                .device_list()
                .filter_map(|info| {
                    let model = model_for(info.product_id())?;
                    (info.interface_number() == model.interface)
                        .then(|| (model, info.path().to_owned()))
                })
                .collect();
            // Le câble d'abord (il sait que la souris charge), puis la
            // collection qui a répondu la dernière fois.
            candidates.sort_by_key(|(model, path)| {
                (!model.wired, self.working_path.get(model.key) != Some(path))
            });

            let mut devices: Vec<Device> = Vec::new();
            for (model, path) in candidates {
                let id = format!("turtle-beach:{}", model.key);
                if devices.iter().any(|d| d.id == id) {
                    continue;
                }
                let Ok(handle) = api.open_path(&path) else {
                    continue;
                };
                if let Some(percent) = read_battery(&handle, model) {
                    crate::firmware::note_hid(api, &id, &path);
                    self.working_path.insert(model.key, path);
                    devices.push(Device {
                        id,
                        name: model.name.to_string(),
                        percent,
                        source: "turtle-beach",
                        kind: DeviceKind::Mouse,
                        // En câble, la souris charge ; par le dongle, le
                        // protocole ne dit rien de la charge.
                        charging: model.wired.then_some(true),
                    });
                }
            }
            devices
        }
    }

    /// Écrit une commande et renvoie le premier rapport qui y répond.
    pub fn query_raw(handle: &HidDevice, command: Command) -> Option<Vec<u8>> {
        handle.write(&protocol::build_request(command)).ok()?;
        let deadline = Instant::now() + REPLY_TIMEOUT;
        let mut buf = [0u8; 128];
        while Instant::now() < deadline {
            let read = handle.read_timeout(&mut buf, READ_SLICE_MS).ok()?;
            if protocol::is_reply(&buf[..read], command) {
                return Some(buf[..read].to_vec());
            }
        }
        None
    }

    /// Souris éteinte ou hors de portée → `None` (elle disparaît du tray au
    /// lieu d'afficher une valeur périmée).
    fn read_battery(handle: &HidDevice, model: &Model) -> Option<u8> {
        if !model.wired {
            let link = query_raw(handle, Command::Link).and_then(|r| protocol::parse_link(&r));
            if link == Some(false) {
                return None;
            }
        }
        query_raw(handle, Command::Battery).and_then(|r| protocol::parse_battery(&r))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dongle_et_cable_partagent_la_meme_cle() {
        let dongle = model_for(0x2c8e).expect("dongle Kone Pro Air connu");
        let cable = model_for(0x2c92).expect("câble Kone Pro Air connu");
        assert_eq!(dongle.key, cable.key);
        assert_eq!((dongle.interface, cable.interface), (2, 1));
        assert!(!dongle.wired && cable.wired);
    }
}
