//! Source Corsair : batterie des casques sans fil Corsair, via leur dongle.
//!
//! Deux familles (voir [`protocol`]) : l'ancien protocole des Void / HS70,
//! et le protocole « Bragi » des modèles récents. Chaque modèle de
//! [`MODELS`] indique la sienne.
//!
//! Les souris et claviers sans fil Corsair (Slipstream) ne sont pas encore
//! couverts : ils parlent aussi Bragi, mais leurs identifiants et leur
//! séquence d'initialisation restent à documenter.
//!
//! Non vérifié sur du vrai matériel : identifiants et trames d'après la
//! documentation publique de HeadsetControl.

pub mod protocol;

use super::{BatterySource, Device, DeviceKind};

/// Identifiant fabricant USB de Corsair.
pub const CORSAIR_VID: u16 = 0x1b1c;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// Requête `C9 64` sur la collection `FFC5:0001` de l'interface 3.
    Legacy,
    /// Messages Bragi sur l'interface 4.
    Bragi,
}

impl Family {
    /// Interface USB du dongle qui répond.
    pub fn interface(self) -> i32 {
        match self {
            Family::Legacy => 3,
            Family::Bragi => 4,
        }
    }

    /// Page d'usage de la collection à utiliser, quand elle est connue.
    pub fn usage_page(self) -> Option<u16> {
        match self {
            Family::Legacy => Some(0xffc5),
            Family::Bragi => None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Model {
    pub pid: u16,
    /// Nom affiché quand Windows ne donne pas celui du produit.
    pub name: &'static str,
    pub family: Family,
}

const fn legacy(pid: u16) -> Model {
    Model {
        pid,
        name: "Casque Corsair",
        family: Family::Legacy,
    }
}

/// Modèles connus (identifiants publiés par HeadsetControl). Pour l'ancien
/// protocole, la liste couvre les Void, Void Pro, Void Elite et HS70 ; le
/// nom exact est celui que Windows donne au dongle.
pub const MODELS: &[Model] = &[
    legacy(0x1b1c),
    legacy(0x1b27),
    legacy(0x1b23),
    legacy(0x1b29),
    legacy(0x1b2a),
    legacy(0x0a14),
    legacy(0x0a16),
    legacy(0x0a17),
    legacy(0x0a1a),
    legacy(0x0a1d),
    legacy(0x0a2b),
    legacy(0x0a38),
    legacy(0x0a4f),
    legacy(0x0a51),
    legacy(0x0a52),
    legacy(0x0a55),
    legacy(0x0a56),
    legacy(0x0a75),
    Model {
        pid: 0x2a08,
        name: "Corsair Void Wireless v2",
        family: Family::Bragi,
    },
    Model {
        pid: 0x2a02,
        name: "Corsair Virtuoso Max Wireless",
        family: Family::Bragi,
    },
    Model {
        pid: 0x0a97,
        name: "Corsair HS80 Max Wireless",
        family: Family::Bragi,
    },
];

pub fn model_for(pid: u16) -> Option<&'static Model> {
    MODELS.iter().find(|m| m.pid == pid)
}

/// Identifiant stable : par identifiant produit du dongle.
pub fn device_id(model: &Model) -> String {
    format!("corsair:{:04x}", model.pid)
}

/// Nom affiché : celui que le dongle annonce à Windows, nettoyé, sinon
/// celui de la liste. Les dongles ajoutent souvent « Receiver » ou
/// « Wireless Gaming Headset » qui alourdissent l'infobulle.
pub fn display_name(model: &Model, product: Option<&str>) -> String {
    let Some(product) = product.map(str::trim).filter(|p| !p.is_empty()) else {
        return model.name.to_string();
    };
    let mut name = product.to_string();
    for suffix in [" Receiver", " Gaming Headset", " Headset"] {
        if let Some(stripped) = name.strip_suffix(suffix) {
            name = stripped.to_string();
        }
    }
    // « CORSAIR VOID PRO » → « Corsair VOID PRO » : la marque en casse normale.
    if let Some(rest) = name.strip_prefix("CORSAIR ") {
        name = format!("Corsair {rest}");
    }
    name
}

#[derive(Default)]
pub struct CorsairSource {
    #[cfg(windows)]
    hid: hid::CorsairHid,
}

impl CorsairSource {
    pub fn new() -> Self {
        Self::default()
    }
}

impl BatterySource for CorsairSource {
    fn name(&self) -> &'static str {
        "corsair"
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

/// Tous les modèles connus sont des casques.
pub const KIND: DeviceKind = DeviceKind::Headset;

/// Tout l'accès au matériel, compilé uniquement sous Windows.
#[cfg(windows)]
pub mod hid {
    use super::protocol::{self, property, Endpoint, Status};
    use super::{device_id, display_name, model_for, Family, Model, CORSAIR_VID, KIND};
    use crate::sources::Device;
    use hidapi::{HidApi, HidDevice};
    use std::collections::HashMap;
    use std::ffi::CString;

    /// Délai d'attente d'une réponse du dongle.
    const REPLY_TIMEOUT_MS: i32 = 500;
    /// Le récepteur Bragi glisse parfois une valeur hors plage : on relit
    /// quelques fois avant d'abandonner.
    const BRAGI_ATTEMPTS: usize = 3;

    #[derive(Default)]
    pub struct CorsairHid {
        api: Option<HidApi>,
        working_path: HashMap<u16, CString>,
    }

    impl CorsairHid {
        pub fn read(&mut self) -> Vec<Device> {
            if self.api.is_none() {
                self.api = HidApi::new().ok();
            }
            let Some(api) = self.api.as_mut() else {
                return Vec::new();
            };
            if api.reset_devices().is_err() || api.add_devices(CORSAIR_VID, 0).is_err() {
                return Vec::new();
            }

            // (modèle, chemin, nom du produit annoncé à Windows)
            let mut candidates: Vec<(&'static Model, CString, Option<String>)> = api
                .device_list()
                .filter_map(|info| {
                    let model = model_for(info.product_id())?;
                    let family = model.family;
                    let interface_ok = info.interface_number() == family.interface();
                    let page_ok = family.usage_page().map_or(true, |p| p == info.usage_page());
                    (interface_ok && page_ok).then(|| {
                        (
                            model,
                            info.path().to_owned(),
                            info.product_string().map(str::to_string),
                        )
                    })
                })
                .collect();
            candidates
                .sort_by_key(|(model, path, _)| self.working_path.get(&model.pid) != Some(path));

            let mut devices: Vec<Device> = Vec::new();
            for (model, path, product) in candidates {
                let id = device_id(model);
                if devices.iter().any(|d| d.id == id) {
                    continue;
                }
                let Ok(handle) = api.open_path(&path) else {
                    continue;
                };
                let status = match model.family {
                    Family::Legacy => query_legacy(&handle),
                    Family::Bragi => query_bragi(&handle),
                };
                if let Status::Battery { percent, charging } = status {
                    crate::firmware::note_hid(api, &id, &path);
                    self.working_path.insert(model.pid, path);
                    devices.push(Device {
                        id,
                        name: display_name(model, product.as_deref()),
                        percent,
                        source: "corsair",
                        kind: KIND,
                        charging,
                    });
                }
            }
            devices
        }
    }

    fn query_legacy(handle: &HidDevice) -> Status {
        if handle.write(&protocol::LEGACY_REQUEST).is_err() {
            return Status::Invalid;
        }
        let mut buf = [0u8; protocol::LEGACY_REPLY_LEN];
        match handle.read_timeout(&mut buf, REPLY_TIMEOUT_MS) {
            Ok(read) if read > 0 => protocol::parse_legacy(&buf[..read]),
            _ => Status::Invalid,
        }
    }

    /// Écrit un message Bragi et renvoie la réponse (vide si rien n'arrive).
    fn bragi(handle: &HidDevice, endpoint: Endpoint, prop: u8) -> Option<Vec<u8>> {
        handle.write(&protocol::bragi_get(endpoint, prop)).ok()?;
        let mut buf = [0u8; protocol::BRAGI_READ_LEN];
        let read = handle.read_timeout(&mut buf, REPLY_TIMEOUT_MS).ok()?;
        Some(buf[..read].to_vec())
    }

    /// Vide les réponses en attente pour ne pas les confondre avec la suivante.
    fn flush(handle: &HidDevice) {
        let mut buf = [0u8; protocol::BRAGI_READ_LEN];
        while matches!(handle.read_timeout(&mut buf, 0), Ok(n) if n > 0) {}
    }

    /// Séquence minimale avant de lire la batterie, sans passer le casque en
    /// « mode logiciel » (ce qui provoquerait un clic audible) : version du
    /// récepteur, battement de cœur au récepteur puis au casque. Si le
    /// casque ne répond pas au sien, il est éteint.
    fn query_bragi(handle: &HidDevice) -> Status {
        let wake = (|| {
            bragi(handle, Endpoint::Receiver, property::FIRMWARE)?;
            bragi(handle, Endpoint::Receiver, property::HEARTBEAT)?;
            flush(handle);
            bragi(handle, Endpoint::Headset, property::HEARTBEAT)
        })();
        match wake {
            None => return Status::Invalid,
            Some(reply) if reply.is_empty() => return Status::Offline,
            Some(_) => {}
        }
        flush(handle);
        for _ in 0..BRAGI_ATTEMPTS {
            let Some(reply) = bragi(handle, Endpoint::Headset, property::BATTERY) else {
                return Status::Invalid;
            };
            if let Some(percent) = protocol::parse_bragi_battery(&reply) {
                // Le protocole Bragi a une propriété d'état de charge, mais
                // ses valeurs ne sont pas documentées de façon fiable.
                return Status::Battery {
                    percent,
                    charging: None,
                };
            }
        }
        Status::Invalid
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaque_identifiant_produit_est_unique() {
        for (i, a) in MODELS.iter().enumerate() {
            assert!(MODELS[i + 1..].iter().all(|b| b.pid != a.pid));
        }
    }

    #[test]
    fn famille_par_modele() {
        assert_eq!(model_for(0x0a14).map(|m| m.family), Some(Family::Legacy));
        assert_eq!(model_for(0x2a08).map(|m| m.family), Some(Family::Bragi));
        assert!(model_for(0x1234).is_none());
    }

    #[test]
    fn nom_affiche() {
        let void = model_for(0x0a14).unwrap();
        assert_eq!(
            display_name(void, Some("CORSAIR VOID PRO Wireless Gaming Headset")),
            "Corsair VOID PRO Wireless"
        );
        assert_eq!(display_name(void, None), "Casque Corsair");
        assert_eq!(display_name(void, Some("  ")), "Casque Corsair");
        let v2 = model_for(0x2a08).unwrap();
        assert_eq!(
            display_name(v2, Some("CORSAIR VOID WIRELESS v2 Receiver")),
            "Corsair VOID WIRELESS v2"
        );
    }
}
