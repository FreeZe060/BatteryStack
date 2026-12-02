//! Source Logitech : batterie des souris, claviers et casques Logitech qui
//! parlent HID++ 2.0, derrière un récepteur (Unifying, Bolt, Lightspeed)
//! ou branchés en USB.
//!
//! Contrairement à Razer ou HyperX, pas besoin de liste de modèles :
//! l'appareil dit lui-même son nom, son type et la façon de lire sa
//! batterie (voir [`protocol`]). On ne connaît que les récepteurs, pour
//! savoir s'il faut interroger les emplacements 1 à 6 ou l'appareil direct.
//!
//! Non vérifié sur du vrai matériel : le protocole est couvert par des tests
//! sur des trames construites d'après la documentation publique.

pub mod protocol;

use super::{BatterySource, Device};

/// Identifiant fabricant USB de Logitech.
pub const LOGITECH_VID: u16 = 0x046d;

/// Identifiants produit des récepteurs sans fil connus (liste publique
/// de Solaar). Un récepteur héberge jusqu'à 6 appareils, aux index 1 à 6.
/// Tout autre périphérique Logitech qui expose une collection HID++ est
/// traité comme un appareil branché directement (index `0xFF`).
pub const RECEIVER_PIDS: &[u16] = &[
    0xc52b, 0xc532, // Unifying
    0xc548, // Bolt
    0xc534, // Nano (2 appareils)
    0xc539, 0xc53a, 0xc53d, 0xc53f, 0xc541, 0xc545, 0xc547, 0xc54d, // Lightspeed
];

pub fn is_receiver(pid: u16) -> bool {
    RECEIVER_PIDS.contains(&pid)
}

/// Identifiant stable d'un appareil, d'après son nom : `logitech:mx-master-3s`.
/// Le même appareil garde ainsi son identifiant qu'il passe par le
/// récepteur ou par le câble.
pub fn device_id(name: &str) -> String {
    let slug: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    // Retire les tirets en double ou aux extrémités.
    let slug = slug
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    format!("logitech:{slug}")
}

#[derive(Default)]
pub struct LogitechSource {
    #[cfg(windows)]
    hid: hid::LogitechHid,
}

impl LogitechSource {
    pub fn new() -> Self {
        Self::default()
    }
}

impl BatterySource for LogitechSource {
    fn name(&self) -> &'static str {
        "logitech"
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
    use super::protocol::{self, feature, Battery, Reply, Request, LONG_LEN};
    use super::{device_id, is_receiver, LOGITECH_VID};
    use crate::sources::{Device, DeviceKind};
    use hidapi::{HidApi, HidDevice};
    use std::collections::HashMap;
    use std::ffi::CString;
    use std::time::{Duration, Instant};

    /// Collections HID++ : page « vendeur » 0xFF00, usage 1 pour les rapports
    /// courts, 2 pour les rapports longs. Sous Windows, chaque collection est
    /// un périphérique à part : on écrit sur la longue, et les erreurs du
    /// récepteur arrivent sur la courte.
    const HIDPP_USAGE_PAGE: u16 = 0xff00;
    const SHORT_USAGE: u16 = 0x0001;
    const LONG_USAGE: u16 = 0x0002;

    /// Temps maximal pour une réponse. Un appareil sans fil réveillé répond
    /// en quelques dizaines de millisecondes.
    const REPLY_TIMEOUT: Duration = Duration::from_millis(500);
    /// Durée d'une lecture sur la collection longue (on boucle jusqu'au délai).
    const READ_SLICE_MS: i32 = 20;

    /// Ce qu'on a appris d'un appareil la première fois : ça ne change pas,
    /// inutile de le redemander à chaque lecture.
    #[derive(Debug, Clone)]
    struct Known {
        name: String,
        kind: DeviceKind,
        /// La feature batterie utilisée (0x1004, 0x1000 ou 0x1001)…
        battery_feature: u16,
        /// … et son index sur cet appareil.
        battery_index: u8,
    }

    #[derive(Default)]
    pub struct LogitechHid {
        api: Option<HidApi>,
        /// Appareils déjà identifiés, par (chemin de la collection, index).
        known: HashMap<(CString, u8), Known>,
    }

    /// Les deux collections HID++ d'une même interface.
    struct Link {
        long: HidDevice,
        /// Absente sur certains appareils : on attendra alors le délai
        /// complet quand le récepteur répond par une erreur.
        short: Option<HidDevice>,
    }

    impl LogitechHid {
        pub fn read(&mut self) -> Vec<Device> {
            if self.api.is_none() {
                self.api = HidApi::new().ok();
            }
            let Some(api) = self.api.as_mut() else {
                return Vec::new();
            };
            // On ne liste que les périphériques Logitech.
            if api.reset_devices().is_err() || api.add_devices(LOGITECH_VID, 0).is_err() {
                return Vec::new();
            }

            // Collections HID++ longues : (identifiant produit, interface, chemin).
            let mut long_paths: Vec<(u16, i32, CString)> = Vec::new();
            // Collections courtes, par (identifiant produit, interface).
            let mut short_paths: HashMap<(u16, i32), CString> = HashMap::new();
            for info in api.device_list() {
                if info.usage_page() != HIDPP_USAGE_PAGE {
                    continue;
                }
                let key = (info.product_id(), info.interface_number());
                match info.usage() {
                    LONG_USAGE => long_paths.push((key.0, key.1, info.path().to_owned())),
                    SHORT_USAGE => {
                        short_paths.insert(key, info.path().to_owned());
                    }
                    _ => {}
                }
            }

            let mut devices: Vec<Device> = Vec::new();
            for (pid, interface, path) in long_paths {
                let Ok(long) = api.open_path(&path) else {
                    continue;
                };
                let short = short_paths
                    .get(&(pid, interface))
                    .and_then(|p| api.open_path(p).ok());
                let link = Link { long, short };

                // Un récepteur héberge les appareils 1 à 6 ; sinon c'est
                // l'appareil lui-même, à l'index 0xFF.
                let indices: Vec<u8> = if is_receiver(pid) {
                    (1..=6).collect()
                } else {
                    vec![protocol::DIRECT_DEVICE]
                };

                for index in indices {
                    let key = (path.clone(), index);
                    if !self.known.contains_key(&key) {
                        // Premier contact : nom, type, feature batterie.
                        match identify(&link, index) {
                            Some(known) => {
                                self.known.insert(key.clone(), known);
                            }
                            None => continue, // emplacement vide ou appareil éteint
                        }
                    }
                    let known = &self.known[&key];
                    let Some(battery) = read_battery(&link, index, known) else {
                        continue;
                    };
                    let id = device_id(&known.name);
                    // Même appareil vu par le récepteur et par le câble.
                    if devices.iter().any(|d| d.id == id) {
                        continue;
                    }
                    devices.push(Device {
                        id,
                        name: known.name.clone(),
                        percent: battery.percent.min(100),
                        source: "logitech",
                        kind: known.kind,
                        charging: Some(battery.charging),
                    });
                }
            }
            devices
        }
    }

    /// Envoie une requête et attend sa réponse. `None` si l'appareil répond
    /// par une erreur ou ne répond pas à temps.
    fn transact(link: &Link, request: Request) -> Option<[u8; 16]> {
        link.long.write(&request.to_report()).ok()?;
        let deadline = Instant::now() + REPLY_TIMEOUT;
        let mut buf = [0u8; LONG_LEN];
        while Instant::now() < deadline {
            let read = link.long.read_timeout(&mut buf, READ_SLICE_MS).ok()?;
            match protocol::parse_reply(&buf[..read], &request) {
                Reply::Ok(params) => return Some(params),
                Reply::Error => return None,
                Reply::Unrelated => {}
            }
            // Le récepteur signale « personne à cet index » en rapport court.
            if let Some(short) = &link.short {
                let read = short.read_timeout(&mut buf, 0).ok()?;
                if protocol::parse_reply(&buf[..read], &request) == Reply::Error {
                    return None;
                }
            }
        }
        None
    }

    /// Index de la feature `id` sur l'appareil, s'il l'a.
    fn feature_index(link: &Link, device: u8, id: u16) -> Option<u8> {
        let params = transact(link, protocol::get_feature(device, id))?;
        protocol::feature_index_from(&params)
    }

    /// Premier contact avec un appareil : trouve sa feature batterie, son nom
    /// et son type. `None` s'il n'y a personne, ou pas de batterie.
    fn identify(link: &Link, device: u8) -> Option<Known> {
        // La première feature batterie présente, dans l'ordre de préférence.
        let (battery_feature, battery_index) =
            protocol::BATTERY_FEATURES.iter().find_map(|&feature| {
                feature_index(link, device, feature).map(|index| (feature, index))
            })?;

        let (name, kind) = match feature_index(link, device, feature::DEVICE_NAME) {
            Some(index) => (
                read_name(link, device, index).unwrap_or_else(|| "Appareil Logitech".into()),
                read_kind(link, device, index).unwrap_or(DeviceKind::Other),
            ),
            None => ("Appareil Logitech".into(), DeviceKind::Other),
        };
        Some(Known {
            name,
            kind,
            battery_feature,
            battery_index,
        })
    }

    /// Le nom arrive par morceaux de 16 octets au plus.
    fn read_name(link: &Link, device: u8, index: u8) -> Option<String> {
        let call = |function, offset| Request {
            device,
            feature_index: index,
            function,
            params: [offset, 0, 0],
        };
        let length = usize::from(transact(link, call(protocol::NAME_LENGTH, 0))?[0]);
        let mut name: Vec<u8> = Vec::with_capacity(length);
        while name.len() < length {
            let params = transact(link, call(protocol::NAME_CHUNK, name.len() as u8))?;
            let chunk = protocol::name_chunk(&params, length - name.len());
            if chunk.is_empty() {
                break; // l'appareil a annoncé un nom plus long qu'il n'est
            }
            name.extend_from_slice(chunk);
        }
        let name = String::from_utf8_lossy(&name).trim().to_string();
        (!name.is_empty()).then_some(name)
    }

    fn read_kind(link: &Link, device: u8, index: u8) -> Option<DeviceKind> {
        let params = transact(
            link,
            Request {
                device,
                feature_index: index,
                function: protocol::DEVICE_TYPE,
                params: [0; 3],
            },
        )?;
        Some(protocol::device_kind(params[0]))
    }

    fn read_battery(link: &Link, device: u8, known: &Known) -> Option<Battery> {
        let params = transact(
            link,
            Request {
                device,
                feature_index: known.battery_index,
                function: protocol::battery_function(known.battery_feature),
                params: [0; 3],
            },
        )?;
        protocol::parse_battery(known.battery_feature, &params)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiant_stable_d_apres_le_nom() {
        assert_eq!(device_id("MX Master 3S"), "logitech:mx-master-3s");
        assert_eq!(
            device_id("PRO X SUPERLIGHT 2"),
            "logitech:pro-x-superlight-2"
        );
        assert_eq!(device_id("  G502 X / PLUS "), "logitech:g502-x-plus");
    }

    #[test]
    fn reconnait_les_recepteurs() {
        assert!(is_receiver(0xc52b)); // Unifying
        assert!(is_receiver(0xc548)); // Bolt
        assert!(is_receiver(0xc547)); // Lightspeed
        assert!(!is_receiver(0xc08b)); // souris G502 branchée en USB
    }
}
