//! Source HyperX : batterie des casques sans fil HyperX, via leur dongle USB.
//!
//! Depuis le rachat par HP, les dongles HyperX récents utilisent
//! l'identifiant fabricant HP (`0x03F0`). Le dialogue passe par une
//! collection HID « vendeur » (usage page `0xFF43` pour le Cloud Alpha
//! Wireless) : on y écrit une requête, puis on lit les rapports qui
//! arrivent jusqu'à trouver la réponse (voir [`protocol`]).
//!
//! Ajouter un modèle HyperX qui parle le même protocole = ajouter une ligne
//! dans [`MODELS`]. Un modèle avec un autre protocole aura son propre fichier.

pub mod protocol;

use super::{BatterySource, Device, DeviceKind};

/// Identifiant fabricant USB de HP (dongles HyperX récents).
pub const HP_VID: u16 = 0x03f0;

#[derive(Debug, Clone, Copy)]
pub struct Model {
    pub pid: u16,
    pub key: &'static str,
    pub name: &'static str,
    pub kind: DeviceKind,
}

/// Modèles connus. Cloud Alpha Wireless (`03f0:098d`) vérifié avec
/// `hid_scan` sur une vraie machine : collection `FF43:0202`, batterie lue.
pub const MODELS: &[Model] = &[Model {
    pid: 0x098d,
    key: "cloud-alpha-wireless",
    name: "HyperX Cloud Alpha Wireless",
    kind: DeviceKind::Headset,
}];

pub fn model_for(pid: u16) -> Option<&'static Model> {
    MODELS.iter().find(|m| m.pid == pid)
}

#[derive(Default)]
pub struct HyperXSource {
    #[cfg(windows)]
    hid: hid::HyperXHid,
}

impl HyperXSource {
    pub fn new() -> Self {
        Self::default()
    }
}

impl BatterySource for HyperXSource {
    fn name(&self) -> &'static str {
        "hyperx"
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

#[cfg(windows)]
pub mod hid {
    use super::protocol::{self, Command, REPORT_LEN};
    use super::{model_for, Model, HP_VID};
    use crate::sources::Device;
    use hidapi::{HidApi, HidDevice};
    use std::collections::HashMap;
    use std::ffi::CString;
    use std::time::{Duration, Instant};

    /// Temps maximal pour obtenir une réponse. Le dongle répond en général
    /// en quelques dizaines de millisecondes.
    const REPLY_TIMEOUT: Duration = Duration::from_millis(1000);
    /// Durée d'une lecture individuelle (on boucle jusqu'à `REPLY_TIMEOUT`).
    const READ_SLICE_MS: i32 = 100;
    /// Les collections HID « vendeur » commencent à l'usage page 0xFF00.
    const VENDOR_USAGE_PAGE: u16 = 0xff00;

    #[derive(Default)]
    pub struct HyperXHid {
        api: Option<HidApi>,
        working_path: HashMap<&'static str, CString>,
    }

    impl HyperXHid {
        pub fn read(&mut self) -> Vec<Device> {
            if self.api.is_none() {
                self.api = HidApi::new().ok();
            }
            let Some(api) = self.api.as_mut() else {
                return Vec::new();
            };
            if api.reset_devices().is_err() || api.add_devices(HP_VID, 0).is_err() {
                return Vec::new();
            }

            // Seules les collections « vendeur » parlent ce protocole.
            let mut candidates: Vec<(&'static Model, CString)> = api
                .device_list()
                .filter(|info| info.usage_page() >= VENDOR_USAGE_PAGE)
                .filter_map(|info| Some((model_for(info.product_id())?, info.path().to_owned())))
                .collect();
            candidates.sort_by_key(|(model, path)| self.working_path.get(model.key) != Some(path));

            let mut devices: Vec<Device> = Vec::new();
            for (model, path) in candidates {
                let id = format!("hyperx:{}", model.key);
                if devices.iter().any(|d| d.id == id) {
                    continue;
                }
                let Ok(handle) = api.open_path(&path) else {
                    continue;
                };
                if let Some(percent) = read_battery(&handle) {
                    crate::firmware::note_hid(api, &id, &path);
                    self.working_path.insert(model.key, path);
                    devices.push(Device {
                        id,
                        name: model.name.to_string(),
                        percent,
                        source: "hyperx",
                        kind: model.kind,
                        charging: query(&handle, Command::Charging).map(|v| v == 0x01),
                    });
                }
            }
            devices
        }
    }

    /// Écrit des réglages sur chaque casque HyperX branché qui les
    /// comprend. `Err` si aucun casque n'a pu les recevoir.
    pub fn write_settings(settings: &[protocol::Setting]) -> Result<(), String> {
        let mut api = HidApi::new().map_err(|e| e.to_string())?;
        api.reset_devices().map_err(|e| e.to_string())?;
        api.add_devices(HP_VID, 0).map_err(|e| e.to_string())?;
        let paths: Vec<CString> = api
            .device_list()
            .filter(|info| info.usage_page() >= VENDOR_USAGE_PAGE)
            .filter(|info| model_for(info.product_id()).is_some())
            .map(|info| info.path().to_owned())
            .collect();
        let mut written = false;
        for path in paths {
            let Ok(handle) = api.open_path(&path) else {
                continue;
            };
            // Casque éteint : le dongle accepterait l'écriture, mais elle
            // serait perdue. On le dit plutôt que de faire semblant.
            if query(&handle, Command::Connection) == Some(protocol::NOT_CONNECTED) {
                continue;
            }
            let ok = settings
                .iter()
                .all(|s| handle.write(&protocol::build_setting(*s)).is_ok());
            written |= ok;
            if ok {
                break;
            }
        }
        if written {
            Ok(())
        } else {
            Err(
                crate::i18n::tr("casque éteint ou introuvable", "headset off or not found")
                    .to_string(),
            )
        }
    }

    /// Envoie une commande et renvoie la valeur de la réponse.
    pub fn query(handle: &HidDevice, command: Command) -> Option<u8> {
        query_raw(handle, command).and_then(|report| protocol::parse_reply(&report, command))
    }

    /// Envoie une commande et renvoie le rapport de réponse complet
    /// (utilisé aussi par l'outil `hid_scan` pour le diagnostic).
    pub fn query_raw(handle: &HidDevice, command: Command) -> Option<Vec<u8>> {
        handle.write(&protocol::build_request(command)).ok()?;
        let deadline = Instant::now() + REPLY_TIMEOUT;
        let mut buf = [0u8; REPORT_LEN + 1];
        while Instant::now() < deadline {
            let read = handle.read_timeout(&mut buf, READ_SLICE_MS).ok()?;
            if protocol::parse_reply(&buf[..read], command).is_some() {
                return Some(buf[..read].to_vec());
            }
        }
        None
    }

    /// Casque éteint ou hors de portée → `None` (il disparaît du tray
    /// au lieu d'afficher une valeur périmée ou 0 %).
    fn read_battery(handle: &HidDevice) -> Option<u8> {
        if query(handle, Command::Connection)? == protocol::NOT_CONNECTED {
            return None;
        }
        query(handle, Command::Battery).map(|p| p.min(100))
    }
}
