//! Source SteelSeries : batterie des casques sans fil Arctis, via leur dongle
//! (ou la base de l'Arctis Nova Pro Wireless).
//!
//! Chaque modèle de [`MODELS`] indique son protocole (voir [`protocol`]) et
//! l'interface USB du dongle qui y répond. Ajouter un modèle qui parle un
//! protocole connu = ajouter une ligne.
//!
//! Les claviers et souris SteelSeries ne sont pas couverts : leur protocole
//! n'est pas documenté publiquement de façon fiable.
//!
//! Non vérifié sur du vrai matériel : les identifiants et les trames
//! viennent de la documentation publique de HeadsetControl.

pub mod protocol;

use super::{BatterySource, Device, DeviceKind};
use protocol::Protocol;

/// Identifiant fabricant USB de SteelSeries.
pub const STEELSERIES_VID: u16 = 0x1038;

#[derive(Debug, Clone, Copy)]
pub struct Model {
    pub pid: u16,
    /// Clé stable : les variantes d'un même casque (PS5, Xbox…) partagent
    /// la clé pour garder le même identifiant et les mêmes réglages.
    pub key: &'static str,
    pub name: &'static str,
    pub protocol: Protocol,
    /// Interface USB du dongle qui répond au protocole.
    pub interface: i32,
    /// Collection HID à utiliser (page d'usage), quand l'interface en a plusieurs.
    pub usage_page: Option<u16>,
}

/// Raccourci pour écrire le tableau [`MODELS`] sur une ligne par modèle.
const fn model(
    pid: u16,
    key: &'static str,
    name: &'static str,
    protocol: Protocol,
    interface: i32,
    usage_page: Option<u16>,
) -> Model {
    Model {
        pid,
        key,
        name,
        protocol,
        interface,
        usage_page,
    }
}

const ARCTIS_7: (Protocol, i32, Option<u16>) = (Protocol::Arctis7, 5, Some(0xff43));
const ARCTIS_1: (Protocol, i32, Option<u16>) = (Protocol::Arctis1, 3, Some(0xff43));
const ARCTIS_9: (Protocol, i32, Option<u16>) = (Protocol::Arctis9, 0, None);
const ARCTIS_7_PLUS: (Protocol, i32, Option<u16>) = (Protocol::Arctis7Plus, 3, Some(0xffc0));
const NOVA_7_STEPS: (Protocol, i32, Option<u16>) = (Protocol::Nova7Steps, 3, Some(0xffc0));
const NOVA_7_PERCENT: (Protocol, i32, Option<u16>) = (Protocol::Nova7Percent, 3, Some(0xffc0));
const NOVA_5: (Protocol, i32, Option<u16>) = (Protocol::Nova5, 3, Some(0xffc0));
const NOVA_PRO: (Protocol, i32, Option<u16>) = (Protocol::NovaProWireless, 4, None);

macro_rules! models {
    ($(($pid:expr, $key:expr, $name:expr, $family:expr)),* $(,)?) => {
        &[$(model($pid, $key, $name, $family.0, $family.1, $family.2)),*]
    };
}

/// Modèles connus (identifiants publiés par HeadsetControl).
pub const MODELS: &[Model] = models![
    (0x1260, "arctis-7", "SteelSeries Arctis 7", ARCTIS_7),
    (0x12ad, "arctis-7", "SteelSeries Arctis 7", ARCTIS_7),
    (
        0x12b3,
        "arctis-1-wireless",
        "SteelSeries Arctis 1 Wireless",
        ARCTIS_1
    ),
    (
        0x12b6,
        "arctis-1-wireless",
        "SteelSeries Arctis 1 Wireless",
        ARCTIS_1
    ),
    (0x12d7, "arctis-7x", "SteelSeries Arctis 7X", ARCTIS_1),
    (0x12d5, "arctis-7p", "SteelSeries Arctis 7P", ARCTIS_1),
    (0x12c2, "arctis-9", "SteelSeries Arctis 9", ARCTIS_9),
    (0x12c4, "arctis-9", "SteelSeries Arctis 9", ARCTIS_9),
    (
        0x220e,
        "arctis-7-plus",
        "SteelSeries Arctis 7+",
        ARCTIS_7_PLUS
    ),
    (
        0x2212,
        "arctis-7-plus",
        "SteelSeries Arctis 7+",
        ARCTIS_7_PLUS
    ),
    (
        0x2216,
        "arctis-7-plus",
        "SteelSeries Arctis 7+",
        ARCTIS_7_PLUS
    ),
    (
        0x2236,
        "arctis-7-plus",
        "SteelSeries Arctis 7+",
        ARCTIS_7_PLUS
    ),
    (
        0x2202,
        "arctis-nova-7",
        "SteelSeries Arctis Nova 7",
        NOVA_7_STEPS
    ),
    (
        0x223a,
        "arctis-nova-7",
        "SteelSeries Arctis Nova 7",
        NOVA_7_STEPS
    ),
    (
        0x227a,
        "arctis-nova-7",
        "SteelSeries Arctis Nova 7",
        NOVA_7_STEPS
    ),
    (
        0x22a1,
        "arctis-nova-7",
        "SteelSeries Arctis Nova 7",
        NOVA_7_PERCENT
    ),
    (
        0x22a9,
        "arctis-nova-7",
        "SteelSeries Arctis Nova 7",
        NOVA_7_PERCENT
    ),
    (
        0x227e,
        "arctis-nova-7-gen-2",
        "SteelSeries Arctis Nova 7 Gen 2",
        NOVA_7_PERCENT
    ),
    (
        0x2206,
        "arctis-nova-7x",
        "SteelSeries Arctis Nova 7X",
        NOVA_7_STEPS
    ),
    (
        0x22a4,
        "arctis-nova-7x",
        "SteelSeries Arctis Nova 7X",
        NOVA_7_STEPS
    ),
    (
        0x22a5,
        "arctis-nova-7x",
        "SteelSeries Arctis Nova 7X",
        NOVA_7_PERCENT
    ),
    (
        0x2258,
        "arctis-nova-7x",
        "SteelSeries Arctis Nova 7X",
        NOVA_7_PERCENT
    ),
    (
        0x229e,
        "arctis-nova-7x",
        "SteelSeries Arctis Nova 7X",
        NOVA_7_PERCENT
    ),
    (
        0x22ad,
        "arctis-nova-7x",
        "SteelSeries Arctis Nova 7X",
        NOVA_7_PERCENT
    ),
    (
        0x220a,
        "arctis-nova-7p",
        "SteelSeries Arctis Nova 7P",
        NOVA_7_STEPS
    ),
    (
        0x22a7,
        "arctis-nova-7p",
        "SteelSeries Arctis Nova 7P",
        NOVA_7_PERCENT
    ),
    (
        0x2298,
        "arctis-nova-7p",
        "SteelSeries Arctis Nova 7P",
        NOVA_7_PERCENT
    ),
    (0x2232, "arctis-nova-5", "SteelSeries Arctis Nova 5", NOVA_5),
    (
        0x2253,
        "arctis-nova-5x",
        "SteelSeries Arctis Nova 5X",
        NOVA_5
    ),
    (
        0x12e0,
        "arctis-nova-pro-wireless",
        "SteelSeries Arctis Nova Pro Wireless",
        NOVA_PRO
    ),
    (
        0x12e5,
        "arctis-nova-pro-wireless-x",
        "SteelSeries Arctis Nova Pro Wireless X",
        NOVA_PRO
    ),
];

pub fn model_for(pid: u16) -> Option<&'static Model> {
    MODELS.iter().find(|m| m.pid == pid)
}

#[derive(Default)]
pub struct SteelSeriesSource {
    #[cfg(windows)]
    hid: hid::SteelSeriesHid,
}

impl SteelSeriesSource {
    pub fn new() -> Self {
        Self::default()
    }
}

impl BatterySource for SteelSeriesSource {
    fn name(&self) -> &'static str {
        "steelseries"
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

/// Le type de tous les modèles connus (des casques).
pub const KIND: DeviceKind = DeviceKind::Headset;

/// Tout l'accès au matériel, compilé uniquement sous Windows.
#[cfg(windows)]
pub mod hid {
    use super::protocol::Status;
    use super::{model_for, Model, KIND, STEELSERIES_VID};
    use crate::sources::Device;
    use hidapi::{HidApi, HidDevice};
    use std::collections::HashMap;
    use std::ffi::CString;

    /// Délai d'attente de la réponse du dongle.
    const REPLY_TIMEOUT_MS: i32 = 500;
    /// Les réponses font au plus 64 octets (128 par sécurité).
    const REPLY_LEN: usize = 128;

    #[derive(Default)]
    pub struct SteelSeriesHid {
        api: Option<HidApi>,
        /// Collection qui a répondu la dernière fois, par modèle.
        working_path: HashMap<&'static str, CString>,
    }

    impl SteelSeriesHid {
        pub fn read(&mut self) -> Vec<Device> {
            if self.api.is_none() {
                self.api = HidApi::new().ok();
            }
            let Some(api) = self.api.as_mut() else {
                return Vec::new();
            };
            if api.reset_devices().is_err() || api.add_devices(STEELSERIES_VID, 0).is_err() {
                return Vec::new();
            }

            // Les collections qui correspondent à l'interface (et à la page
            // d'usage, si elle est connue) d'un modèle de la liste.
            let mut candidates: Vec<(&'static Model, CString)> = api
                .device_list()
                .filter_map(|info| {
                    let model = model_for(info.product_id())?;
                    let interface_ok = info.interface_number() == model.interface;
                    let page_ok = model.usage_page.map_or(true, |p| p == info.usage_page());
                    (interface_ok && page_ok).then(|| (model, info.path().to_owned()))
                })
                .collect();
            candidates.sort_by_key(|(model, path)| self.working_path.get(model.key) != Some(path));

            let mut devices: Vec<Device> = Vec::new();
            for (model, path) in candidates {
                let id = format!("steelseries:{}", model.key);
                if devices.iter().any(|d| d.id == id) {
                    continue;
                }
                let Ok(handle) = api.open_path(&path) else {
                    continue;
                };
                // Casque éteint ou réponse illisible : il n'apparaît pas.
                if let Status::Battery { percent, charging } = query(&handle, model) {
                    crate::firmware::note_hid(api, &id, &path);
                    self.working_path.insert(model.key, path);
                    devices.push(Device {
                        id,
                        name: model.name.to_string(),
                        percent,
                        source: "steelseries",
                        kind: KIND,
                        charging,
                    });
                }
            }
            devices
        }
    }

    /// Écrit la requête du modèle et lit la première réponse.
    pub fn query(handle: &HidDevice, model: &Model) -> Status {
        if handle.write(&model.protocol.request()).is_err() {
            return Status::Invalid;
        }
        let mut buf = [0u8; REPLY_LEN];
        match handle.read_timeout(&mut buf, REPLY_TIMEOUT_MS) {
            Ok(read) if read > 0 => model.protocol.parse(&buf[..read]),
            _ => Status::Invalid,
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
    fn trouve_le_modele_et_son_protocole() {
        let nova7 = model_for(0x2202).expect("Nova 7 connu");
        assert_eq!(nova7.protocol, Protocol::Nova7Steps);
        assert_eq!(nova7.usage_page, Some(0xffc0));
        assert_eq!(model_for(0x12e0).map(|m| m.interface), Some(4));
        // Clavier Apex Pro filaire : pas de batterie, pas dans la liste.
        assert!(model_for(0x1610).is_none());
    }
}
