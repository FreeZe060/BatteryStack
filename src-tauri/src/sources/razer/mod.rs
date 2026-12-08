//! Source Razer : batterie des souris sans fil Razer, via le dongle USB.
//!
//! Le dongle (« HyperSpeed ») apparaît comme un périphérique HID avec
//! l'identifiant fabricant Razer (`0x1532`) et un identifiant produit propre
//! au modèle. On lui envoie la commande « niveau de batterie » décrite
//! dans [`protocol`], et il relaie la question à la souris.
//!
//! Ajouter un modèle Razer = ajouter une ligne dans [`MODELS`], avec son
//! identifiant produit (visible avec `cargo run --example hid_scan`).

pub mod protocol;

use super::{BatterySource, Device, DeviceKind};

/// Identifiant fabricant USB de Razer.
pub const RAZER_VID: u16 = 0x1532;

/// Un modèle Razer pris en charge.
#[derive(Debug, Clone, Copy)]
pub struct Model {
    /// Identifiant produit USB (du dongle, ou de la souris branchée en câble).
    pub pid: u16,
    /// Clé stable, partagée entre le mode dongle et le mode câble, pour que
    /// l'appareil garde le même identifiant (et donc ses réglages).
    pub key: &'static str,
    pub name: &'static str,
    pub kind: DeviceKind,
    /// Identifiant de transaction attendu par le modèle (octet 1 du rapport).
    /// Les souris sans fil récentes utilisent 0x1F.
    pub transaction_id: u8,
}

/// Modèles connus.
///
/// Vérifié sur une vraie machine : Naga V3 Pro (dongle HyperSpeed, `0x00E8`),
/// qui répond sur la collection usage `0001:0003` avec la transaction 0x1F.
/// Les autres lignes viennent de la documentation publique d'OpenRazer et
/// restent à confirmer avec `hid_scan`.
///
/// Branchée en câble, la souris n'apparaît plus sous l'identifiant du dongle
/// mais sous le sien. Chez Razer, l'identifiant câble précède d'une unité
/// celui du sans-fil (Naga Pro 0x008F / 0x0090, Naga V2 Pro 0x00A7 / 0x00A8) :
/// d'où 0x00E7 pour la Naga V3 Pro en câble. Si ce n'est pas le bon,
/// [`model_for_device`] la retrouve quand même par son nom USB.
pub const MODELS: &[Model] = &[
    Model {
        pid: 0x00e8,
        key: "naga-v3-pro",
        name: "Razer Naga V3 Pro",
        kind: DeviceKind::Mouse,
        transaction_id: 0x1f,
    },
    Model {
        pid: 0x00e7,
        key: "naga-v3-pro",
        name: "Razer Naga V3 Pro",
        kind: DeviceKind::Mouse,
        transaction_id: 0x1f,
    },
    Model {
        pid: 0x0090,
        key: "naga-pro",
        name: "Razer Naga Pro",
        kind: DeviceKind::Mouse,
        transaction_id: 0x1f,
    },
    Model {
        pid: 0x008f,
        key: "naga-pro",
        name: "Razer Naga Pro",
        kind: DeviceKind::Mouse,
        transaction_id: 0x1f,
    },
];

pub fn model_for(pid: u16) -> Option<&'static Model> {
    MODELS.iter().find(|m| m.pid == pid)
}

/// Mots qui peuvent suivre le nom du modèle dans le nom USB.
const CONNECTION_WORDS: &[&str] = &["wired", "wireless", "hyperspeed", "receiver", "dongle"];

/// Retrouve le modèle d'un périphérique Razer : d'abord par son identifiant
/// produit, sinon par le nom qu'il annonce en USB (« Razer Naga V3 Pro »,
/// parfois suivi de « (Wired) »…). Le nom sert de filet de sécurité quand
/// la souris, branchée en câble, a un identifiant qu'on ne connaît pas encore.
pub fn model_for_device(pid: u16, product: Option<&str>) -> Option<&'static Model> {
    model_for(pid).or_else(|| {
        let product = product?.trim().to_lowercase();
        MODELS.iter().find(|m| {
            let name = m.name.to_lowercase();
            // Après le nom, on n'accepte que des mentions de connexion
            // (« (Wired) », « Wireless »…) : « Razer Naga Pro » ne doit pas
            // reconnaître un autre modèle dont le nom commence pareil.
            product.strip_prefix(&name).is_some_and(|rest| {
                rest.split(|c: char| !c.is_alphanumeric())
                    .filter(|word| !word.is_empty())
                    .all(|word| CONNECTION_WORDS.contains(&word))
            })
        })
    })
}

#[derive(Default)]
pub struct RazerSource {
    #[cfg(windows)]
    hid: hid::RazerHid,
}

impl RazerSource {
    pub fn new() -> Self {
        Self::default()
    }
}

impl BatterySource for RazerSource {
    fn name(&self) -> &'static str {
        "razer"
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

/// Tout l'accès au matériel, compilé uniquement sous Windows
/// (le crate `hidapi` n'est déclaré que pour Windows dans `Cargo.toml`).
#[cfg(windows)]
pub mod hid {
    use super::protocol::{self, Command, Reply, REPORT_LEN};
    use super::{model_for_device, Model, RAZER_VID};
    use crate::sources::Device;
    use hidapi::{HidApi, HidDevice};
    use std::collections::HashMap;
    use std::ffi::CString;
    use std::thread::sleep;
    use std::time::Duration;

    /// Attente entre l'envoi d'une commande et la lecture de la réponse :
    /// le dongle doit relayer la question à la souris par radio.
    const REPLY_DELAY: Duration = Duration::from_millis(50);
    /// Nombre de relectures si le périphérique répond « occupé ».
    const BUSY_RETRIES: usize = 5;

    #[derive(Default)]
    pub struct RazerHid {
        /// Créé à la première lecture. Garder l'instance évite de la
        /// réinitialiser à chaque fois.
        api: Option<HidApi>,
        /// Un dongle expose plusieurs « collections » HID, et une seule
        /// répond aux commandes. On mémorise celle qui a marché, par modèle,
        /// pour l'essayer en premier la fois suivante.
        working_path: HashMap<&'static str, CString>,
    }

    impl RazerHid {
        pub fn read(&mut self) -> Vec<Device> {
            if self.api.is_none() {
                // `new()` liste tout le HID une fois ; les lectures suivantes
                // ne relistent que Razer (voir plus bas).
                self.api = HidApi::new().ok();
            }
            let Some(api) = self.api.as_mut() else {
                return Vec::new();
            };
            // On ne liste que les périphériques Razer : bien plus rapide que
            // de parcourir tout le HID de la machine.
            if api.reset_devices().is_err() || api.add_devices(RAZER_VID, 0).is_err() {
                return Vec::new();
            }

            // Les collections de chaque modèle présent, (modèle, chemin).
            let mut candidates: Vec<(&'static Model, CString)> = api
                .device_list()
                .filter_map(|info| {
                    let model = model_for_device(info.product_id(), info.product_string())?;
                    Some((model, info.path().to_owned()))
                })
                .collect();
            // Le chemin qui a marché la dernière fois passe en premier.
            candidates.sort_by_key(|(model, path)| self.working_path.get(model.key) != Some(path));

            let mut devices: Vec<Device> = Vec::new();
            for (model, path) in candidates {
                if devices.iter().any(|d| d.id == device_id(model)) {
                    continue; // déjà lu via une autre collection
                }
                let Ok(handle) = api.open_path(&path) else {
                    continue;
                };
                if let Some(percent) = read_battery(&handle, model.transaction_id) {
                    // Version du firmware : demandée une seule fois par
                    // session (une question de plus à la radio), sinon le
                    // numéro de révision USB du dongle.
                    let id = device_id(model);
                    if crate::firmware::get(&id).is_none() {
                        match query(&handle, model.transaction_id, protocol::GET_FIRMWARE)
                            .and_then(|args| protocol::firmware_version(&args))
                        {
                            Some(version) => crate::firmware::note(&id, version),
                            None => crate::firmware::note_hid(api, &id, &path),
                        }
                    }
                    self.working_path.insert(model.key, path);
                    devices.push(Device {
                        id: device_id(model),
                        name: model.name.to_string(),
                        percent,
                        source: "razer",
                        kind: model.kind,
                        // Une question de plus au dongle, seulement si la
                        // batterie a répondu (la souris est donc réveillée).
                        charging: query(&handle, model.transaction_id, protocol::GET_CHARGING)
                            .map(|args| protocol::is_charging(&args)),
                    });
                }
            }
            devices
        }
    }

    /// Ouvre la souris `id` (« razer:naga-v3-pro ») sur la collection qui
    /// répond aux commandes, et y exécute `f`.
    fn with_mouse<T>(id: &str, f: impl Fn(&HidDevice, u8) -> Option<T>) -> Option<T> {
        let mut api = HidApi::new().ok()?;
        api.reset_devices().ok()?;
        api.add_devices(RAZER_VID, 0).ok()?;
        let candidates: Vec<(&'static Model, CString)> = api
            .device_list()
            .filter_map(|info| {
                let model = model_for_device(info.product_id(), info.product_string())?;
                (device_id(model) == id).then(|| (model, info.path().to_owned()))
            })
            .collect();
        candidates.into_iter().find_map(|(model, path)| {
            let handle = api.open_path(&path).ok()?;
            f(&handle, model.transaction_id)
        })
    }

    /// Sensibilité actuelle de la souris, en DPI.
    pub fn get_dpi(id: &str) -> Option<u16> {
        with_mouse(id, |handle, tid| {
            protocol::parse_dpi(&query(handle, tid, protocol::GET_DPI)?)
        })
    }

    /// Change la sensibilité ; renvoie la valeur relue (celle que la souris
    /// a vraiment prise).
    pub fn set_dpi(id: &str, dpi: u16) -> Option<u16> {
        with_mouse(id, |handle, tid| {
            query_with(handle, tid, protocol::SET_DPI, &protocol::dpi_args(dpi))?;
            protocol::parse_dpi(&query(handle, tid, protocol::GET_DPI)?)
        })
    }

    fn device_id(model: &Model) -> String {
        format!("razer:{}", model.key)
    }

    /// Envoie une commande et attend la réponse. `None` si le périphérique ne
    /// répond pas correctement (souris éteinte ou endormie, mauvaise collection…).
    pub fn query(handle: &HidDevice, transaction_id: u8, command: Command) -> Option<[u8; 80]> {
        query_with(handle, transaction_id, command, &[])
    }

    /// Comme [`query`], avec des arguments.
    pub fn query_with(
        handle: &HidDevice,
        transaction_id: u8,
        command: Command,
        args: &[u8],
    ) -> Option<[u8; 80]> {
        // hidapi attend l'identifiant de rapport HID en premier octet
        // (0 : le périphérique n'utilise pas de rapports numérotés),
        // suivi des 90 octets du rapport Razer.
        let mut request = [0u8; REPORT_LEN + 1];
        request[1..].copy_from_slice(&protocol::build_request_with(transaction_id, command, args));
        handle.send_feature_report(&request).ok()?;

        for _ in 0..BUSY_RETRIES {
            sleep(REPLY_DELAY);
            let mut reply = [0u8; REPORT_LEN + 1];
            let read = handle.get_feature_report(&mut reply).ok()?;
            if read < REPORT_LEN + 1 {
                return None;
            }
            match protocol::parse_reply(&reply[1..], command) {
                Reply::Ok(args) => return Some(args),
                Reply::Busy => continue,
                Reply::Invalid => return None,
            }
        }
        None
    }

    fn read_battery(handle: &HidDevice, transaction_id: u8) -> Option<u8> {
        let args = query(handle, transaction_id, protocol::GET_BATTERY)?;
        Some(protocol::battery_percent(&args))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dongle_et_cable_partagent_la_meme_cle() {
        let dongle = model_for(0x00e8).unwrap();
        let cable = model_for(0x00e7).unwrap();
        assert_eq!(dongle.key, cable.key);
    }

    #[test]
    fn reconnait_un_identifiant_inconnu_par_son_nom() {
        let m = model_for_device(0x1234, Some("Razer Naga V3 Pro")).unwrap();
        assert_eq!(m.key, "naga-v3-pro");
        let m = model_for_device(0x1234, Some("Razer Naga V3 Pro (Wired)")).unwrap();
        assert_eq!(m.key, "naga-v3-pro");
    }

    #[test]
    fn ne_confond_pas_deux_modeles_proches() {
        assert!(model_for_device(0x1234, Some("Razer Naga V3 Pro Wireless")).is_some());
        assert!(model_for_device(0x1234, Some("Razer Naga V3 Pro X")).is_none());
        assert_eq!(
            model_for_device(0x1234, Some("Razer Naga Pro"))
                .unwrap()
                .key,
            "naga-pro"
        );
        assert!(model_for_device(0x1234, Some("Razer Naga Pro V2")).is_none());
        assert!(model_for_device(0x1234, None).is_none());
        assert!(model_for_device(0x1234, Some("Razer BlackWidow")).is_none());
    }
}
