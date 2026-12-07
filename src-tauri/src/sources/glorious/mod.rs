//! Source Glorious : batterie des souris Glorious sans fil de première
//! génération (Model O, O-, D et D- Wireless), via leur dongle ou leur câble.
//!
//! Le dongle et la souris branchée en câble utilisent l'identifiant
//! fabricant de Sinowealth (`0x258A`), avec un identifiant produit par mode.
//! Le dialogue passe par l'interface USB n° 2, en *feature reports*
//! (voir [`protocol`]).
//!
//! Les modèles plus récents (Model O 2, Model D 2…) utilisent une autre puce
//! et un autre protocole, pas encore documenté publiquement : ils ne sont
//! pas couverts.
//!
//! Non vérifié sur du vrai matériel : identifiants et trames d'après le
//! projet `mxw` (licence MIT), code réécrit.

pub mod protocol;

use super::{BatterySource, Device};

/// Identifiant fabricant USB de Sinowealth (la puce des souris Glorious).
pub const SINOWEALTH_VID: u16 = 0x258a;

/// Interface USB qui répond au protocole (sur le dongle comme en câble).
pub const INTERFACE: i32 = 2;

#[derive(Debug, Clone, Copy)]
pub struct Model {
    pub pid: u16,
    /// Clé stable, partagée entre le dongle et le câble pour garder le même
    /// identifiant (et donc les mêmes réglages).
    pub key: &'static str,
    pub name: &'static str,
    /// Souris branchée en câble : elle charge.
    pub wired: bool,
}

const fn model(pid: u16, key: &'static str, name: &'static str, wired: bool) -> Model {
    Model {
        pid,
        key,
        name,
        wired,
    }
}

/// Modèles connus : une ligne pour le dongle, une pour le câble.
pub const MODELS: &[Model] = &[
    model(
        0x2022,
        "model-o-wireless",
        "Glorious Model O Wireless",
        false,
    ),
    model(
        0x2011,
        "model-o-wireless",
        "Glorious Model O Wireless",
        true,
    ),
    model(
        0x2024,
        "model-o-minus-wireless",
        "Glorious Model O- Wireless",
        false,
    ),
    model(
        0x2013,
        "model-o-minus-wireless",
        "Glorious Model O- Wireless",
        true,
    ),
    model(
        0x2023,
        "model-d-wireless",
        "Glorious Model D Wireless",
        false,
    ),
    model(
        0x2012,
        "model-d-wireless",
        "Glorious Model D Wireless",
        true,
    ),
    model(
        0x2025,
        "model-d-minus-wireless",
        "Glorious Model D- Wireless",
        false,
    ),
    model(
        0x2014,
        "model-d-minus-wireless",
        "Glorious Model D- Wireless",
        true,
    ),
];

pub fn model_for(pid: u16) -> Option<&'static Model> {
    MODELS.iter().find(|m| m.pid == pid)
}

#[derive(Default)]
pub struct GloriousSource {
    #[cfg(windows)]
    hid: hid::GloriousHid,
}

impl GloriousSource {
    pub fn new() -> Self {
        Self::default()
    }
}

impl BatterySource for GloriousSource {
    fn name(&self) -> &'static str {
        "glorious"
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
    use super::protocol::{self, Status, REPORT_LEN};
    use super::{model_for, Model, INTERFACE, SINOWEALTH_VID};
    use crate::sources::{Device, DeviceKind};
    use hidapi::{HidApi, HidDevice};
    use std::collections::HashMap;
    use std::ffi::CString;
    use std::time::Duration;

    /// Temps laissé à la souris pour préparer sa réponse avant de la relire.
    const REPLY_DELAY: Duration = Duration::from_millis(50);

    #[derive(Default)]
    pub struct GloriousHid {
        api: Option<HidApi>,
        /// Dernier niveau lu, par modèle. La souris s'endort après quelques
        /// minutes sans bouger : on garde alors ce niveau plutôt que de la
        /// faire disparaître du tray à chaque sieste.
        last_percent: HashMap<&'static str, u8>,
    }

    impl GloriousHid {
        pub fn read(&mut self) -> Vec<Device> {
            if self.api.is_none() {
                self.api = HidApi::new().ok();
            }
            let Some(api) = self.api.as_mut() else {
                return Vec::new();
            };
            if api.reset_devices().is_err() || api.add_devices(SINOWEALTH_VID, 0).is_err() {
                return Vec::new();
            }

            let mut candidates: Vec<(&'static Model, CString)> = api
                .device_list()
                .filter(|info| info.interface_number() == INTERFACE)
                .filter_map(|info| Some((model_for(info.product_id())?, info.path().to_owned())))
                .collect();
            // Le câble d'abord : si le dongle est aussi branché, c'est la
            // lecture en câble qui gagne (elle sait que la souris charge).
            candidates.sort_by_key(|(model, _)| !model.wired);

            let mut devices: Vec<Device> = Vec::new();
            for (model, path) in candidates {
                let id = format!("glorious:{}", model.key);
                if devices.iter().any(|d| d.id == id) {
                    continue;
                }
                let Ok(handle) = api.open_path(&path) else {
                    continue;
                };
                let percent = match query(&handle) {
                    Status::Battery(percent) => {
                        self.last_percent.insert(model.key, percent);
                        Some(percent)
                    }
                    Status::Asleep => self.last_percent.get(model.key).copied(),
                    Status::Unknown => None,
                };
                if let Some(percent) = percent {
                    crate::firmware::note_hid(api, &id, &path);
                    devices.push(Device {
                        id,
                        name: model.name.to_string(),
                        percent,
                        source: "glorious",
                        kind: DeviceKind::Mouse,
                        // En câble, la souris est sur secteur : elle charge
                        // (« Charge terminée » s'affiche à 100 %). Par le
                        // dongle, le protocole ne dit rien de la charge.
                        charging: model.wired.then_some(true),
                    });
                }
            }
            devices
        }
    }

    /// Envoie la requête batterie et relit la réponse.
    pub fn query(handle: &HidDevice) -> Status {
        if handle
            .send_feature_report(&protocol::build_request())
            .is_err()
        {
            return Status::Unknown;
        }
        std::thread::sleep(REPLY_DELAY);
        // Le premier octet indique l'identifiant du rapport à relire (0).
        let mut buf = [0u8; REPORT_LEN];
        match handle.get_feature_report(&mut buf) {
            Ok(read) => protocol::parse_reply(&buf[..read.min(REPORT_LEN)]),
            Err(_) => Status::Unknown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaque_identifiant_produit_est_unique() {
        for (i, a) in MODELS.iter().enumerate() {
            assert!(
                MODELS[i + 1..].iter().all(|b| b.pid != a.pid),
                "PID {:04x} en double",
                a.pid
            );
        }
    }

    #[test]
    fn dongle_et_cable_partagent_la_meme_cle() {
        let dongle = model_for(0x2022).expect("dongle Model O connu");
        let cable = model_for(0x2011).expect("câble Model O connu");
        assert_eq!(dongle.key, cable.key);
        assert!(!dongle.wired && cable.wired);
        assert!(model_for(0x1234).is_none());
    }
}
