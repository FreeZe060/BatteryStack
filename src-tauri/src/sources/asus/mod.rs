//! Source ASUS : batterie des souris sans fil ROG et TUF Gaming, via leur
//! dongle, leur câble ou le récepteur « Omni » des modèles récents.
//!
//! Tous les modèles parlent le même protocole (voir [`protocol`]) ; ce qui
//! change : l'interface USB qui y répond, la taille des rapports et
//! l'échelle du niveau (pourcentage ou paliers de 25 %).
//!
//! Le récepteur Omni (`0b05:1ace`) est partagé par plusieurs modèles : on
//! lui demande quelle souris est appairée pour afficher son vrai nom.
//!
//! Les casques ROG (Delta, Cetra…) et les claviers ne sont pas couverts.
//!
//! Non vérifié sur du vrai matériel : identifiants et trames d'après la
//! documentation publique du projet G-Helper, code réécrit.

pub mod protocol;

use super::{BatterySource, Device};
use protocol::{Scale, LONG_REPORT, SHORT_REPORT};

/// Identifiant fabricant USB d'ASUS.
pub const ASUS_VID: u16 = 0x0b05;
/// Identifiant produit du récepteur Omni.
pub const OMNI_PID: u16 = 0x1ace;
/// Interface USB du récepteur Omni qui porte le protocole.
pub const OMNI_INTERFACE: i32 = 2;

#[derive(Debug, Clone, Copy)]
pub struct Model {
    pub pid: u16,
    /// Clé stable, partagée entre dongle, câble et Omni pour garder le même
    /// identifiant (et donc les mêmes réglages).
    pub key: &'static str,
    pub name: &'static str,
    pub scale: Scale,
    /// Interface USB qui répond au protocole.
    pub interface: i32,
    /// Taille des rapports, identifiant compris.
    pub report_len: usize,
    /// Souris branchée en câble : elle charge.
    pub wired: bool,
}

/// Les familles de modèles : échelle, interface, taille de rapport, câble.
type Family = (Scale, i32, usize, bool);
const DONGLE: Family = (Scale::Percent, 0, LONG_REPORT, false);
const DONGLE_QUARTERS: Family = (Scale::Quarters, 0, LONG_REPORT, false);
const CABLE: Family = (Scale::Percent, 0, LONG_REPORT, true);
const CABLE_QUARTERS: Family = (Scale::Quarters, 0, LONG_REPORT, true);
/// Souris récentes en câble (celles du récepteur Omni) : rapports de 64 octets.
const CABLE_RECENT: Family = (Scale::Percent, 0, SHORT_REPORT, true);

const fn model(pid: u16, key: &'static str, name: &'static str, family: Family) -> Model {
    Model {
        pid,
        key,
        name,
        scale: family.0,
        interface: family.1,
        report_len: family.2,
        wired: family.3,
    }
}

/// Modèles connus avec un dongle dédié ou branchés en câble.
pub const MODELS: &[Model] = &[
    // Keris
    model(
        0x1960,
        "rog-keris-wireless",
        "ASUS ROG Keris Wireless",
        DONGLE_QUARTERS,
    ),
    model(
        0x195e,
        "rog-keris-wireless",
        "ASUS ROG Keris Wireless",
        CABLE_QUARTERS,
    ),
    model(
        0x1a59,
        "rog-keris-eva",
        "ASUS ROG Keris EVA Edition",
        DONGLE_QUARTERS,
    ),
    model(
        0x1a57,
        "rog-keris-eva",
        "ASUS ROG Keris EVA Edition",
        CABLE_QUARTERS,
    ),
    model(
        0x1a68,
        "rog-keris-aimpoint",
        "ASUS ROG Keris Wireless AimPoint",
        DONGLE,
    ),
    model(
        0x1a66,
        "rog-keris-aimpoint",
        "ASUS ROG Keris Wireless AimPoint",
        CABLE,
    ),
    model(
        0x1b16,
        "rog-keris-ii-ace",
        "ASUS ROG Keris II Ace",
        CABLE_RECENT,
    ),
    model(
        0x1c0c,
        "rog-keris-ii-origin",
        "ASUS ROG Keris II Origin",
        CABLE_RECENT,
    ),
    model(
        0x1d4c,
        "rog-keris-ii-origin",
        "ASUS ROG Keris II Origin",
        CABLE_RECENT,
    ),
    // Gladius
    model(
        0x18a0,
        "rog-gladius-ii-wireless",
        "ASUS ROG Gladius II Wireless",
        (Scale::Quarters, 2, LONG_REPORT, false),
    ),
    model(
        0x197f,
        "rog-gladius-iii-wireless",
        "ASUS ROG Gladius III Wireless",
        DONGLE,
    ),
    model(
        0x197d,
        "rog-gladius-iii-wireless",
        "ASUS ROG Gladius III Wireless",
        CABLE,
    ),
    model(
        0x1a72,
        "rog-gladius-iii-aimpoint",
        "ASUS ROG Gladius III Wireless AimPoint",
        DONGLE,
    ),
    model(
        0x1a70,
        "rog-gladius-iii-aimpoint",
        "ASUS ROG Gladius III Wireless AimPoint",
        CABLE,
    ),
    model(
        0x1b0c,
        "rog-gladius-iii-eva-2",
        "ASUS ROG Gladius III EVA 2",
        DONGLE,
    ),
    model(
        0x1b0a,
        "rog-gladius-iii-eva-2",
        "ASUS ROG Gladius III EVA 2",
        CABLE,
    ),
    // Chakram
    model(0x18e5, "rog-chakram", "ASUS ROG Chakram", DONGLE_QUARTERS),
    model(0x18e3, "rog-chakram", "ASUS ROG Chakram", CABLE_QUARTERS),
    model(0x1a1a, "rog-chakram-x", "ASUS ROG Chakram X", DONGLE),
    model(0x1a18, "rog-chakram-x", "ASUS ROG Chakram X", CABLE),
    // Harpe
    model(
        0x1a94,
        "rog-harpe-ace",
        "ASUS ROG Harpe Ace Aim Lab Edition",
        DONGLE,
    ),
    model(
        0x1a92,
        "rog-harpe-ace",
        "ASUS ROG Harpe Ace Aim Lab Edition",
        CABLE,
    ),
    model(
        0x1b67,
        "rog-harpe-ace-extreme",
        "ASUS ROG Harpe Ace Extreme",
        CABLE,
    ),
    model(
        0x1b63,
        "rog-harpe-ace-mini",
        "ASUS ROG Harpe Ace Mini",
        CABLE_RECENT,
    ),
    model(
        0x1c69,
        "rog-harpe-ii-ace",
        "ASUS ROG Harpe II Ace",
        CABLE_RECENT,
    ),
    // Pugio, Spatha, Strix
    model(0x1908, "rog-pugio-ii", "ASUS ROG Pugio II", DONGLE_QUARTERS),
    model(0x1906, "rog-pugio-ii", "ASUS ROG Pugio II", CABLE_QUARTERS),
    model(0x1979, "rog-spatha-x", "ASUS ROG Spatha X", DONGLE),
    model(0x1977, "rog-spatha-x", "ASUS ROG Spatha X", CABLE),
    model(
        0x1949,
        "rog-strix-impact-ii-wireless",
        "ASUS ROG Strix Impact II Wireless",
        DONGLE_QUARTERS,
    ),
    model(
        0x1947,
        "rog-strix-impact-ii-wireless",
        "ASUS ROG Strix Impact II Wireless",
        CABLE_QUARTERS,
    ),
    model(
        0x18b4,
        "rog-strix-carry",
        "ASUS ROG Strix Carry",
        (Scale::CarryQuarters, 1, LONG_REPORT, false),
    ),
    // TUF Gaming
    model(
        0x19f4,
        "tuf-m4-wireless",
        "ASUS TUF Gaming M4 Wireless",
        DONGLE,
    ),
    model(0x1a8d, "tx-gaming-mouse", "ASUS TX Gaming Mouse", DONGLE),
    model(
        0x1af5,
        "tx-gaming-mouse-mini",
        "ASUS TX Gaming Mouse Mini",
        DONGLE,
    ),
    model(
        0x1af3,
        "tx-gaming-mouse-mini",
        "ASUS TX Gaming Mouse Mini",
        CABLE,
    ),
    model(
        0x1c57,
        "tuf-gaming-mini-miku",
        "ASUS TUF Gaming Mini Miku Edition",
        DONGLE,
    ),
    model(
        0x1c56,
        "tuf-gaming-mini-miku",
        "ASUS TUF Gaming Mini Miku Edition",
        CABLE,
    ),
];

/// Souris que le récepteur Omni peut annoncer : identifiant produit tel
/// qu'il figure dans sa liste d'appairage, clé et nom.
pub const OMNI_MICE: &[(u16, &str, &str)] = &[
    (0x1b65, "rog-harpe-ace-mini", "ASUS ROG Harpe Ace Mini"),
    (0x1c0e, "rog-keris-ii-origin", "ASUS ROG Keris II Origin"),
    (0x1d4e, "rog-keris-ii-origin", "ASUS ROG Keris II Origin"),
    (
        0x1a94,
        "rog-harpe-ace",
        "ASUS ROG Harpe Ace Aim Lab Edition",
    ),
    (
        0x1ad7,
        "rog-strix-impact-iii-wireless",
        "ASUS ROG Strix Impact III Wireless",
    ),
    (
        0x1a72,
        "rog-gladius-iii-aimpoint",
        "ASUS ROG Gladius III Wireless AimPoint",
    ),
    (
        0x1a68,
        "rog-keris-aimpoint",
        "ASUS ROG Keris Wireless AimPoint",
    ),
    (
        0x1a6a,
        "rog-keris-aimpoint",
        "ASUS ROG Keris Wireless AimPoint",
    ),
    (0x1b1a, "rog-keris-ii-ace", "ASUS ROG Keris II Ace"),
    (0x1b18, "rog-keris-ii-ace", "ASUS ROG Keris II Ace"),
    (
        0x1b68,
        "rog-harpe-ace-extreme",
        "ASUS ROG Harpe Ace Extreme",
    ),
    (
        0x1b69,
        "rog-harpe-ace-extreme",
        "ASUS ROG Harpe Ace Extreme",
    ),
];

/// Nom affiché quand le récepteur Omni annonce une souris inconnue.
pub const OMNI_FALLBACK: (&str, &str) = ("rog-omni-mouse", "Souris ASUS ROG (récepteur Omni)");

pub fn model_for(pid: u16) -> Option<&'static Model> {
    MODELS.iter().find(|m| m.pid == pid)
}

/// La première souris connue de la liste d'appairage du récepteur Omni.
pub fn omni_mouse(paired: &[u16]) -> (&'static str, &'static str) {
    paired
        .iter()
        .find_map(|pid| OMNI_MICE.iter().find(|(p, _, _)| p == pid))
        .map_or(OMNI_FALLBACK, |&(_, key, name)| (key, name))
}

#[derive(Default)]
pub struct AsusSource {
    #[cfg(windows)]
    hid: hid::AsusHid,
}

impl AsusSource {
    pub fn new() -> Self {
        Self::default()
    }
}

impl BatterySource for AsusSource {
    fn name(&self) -> &'static str {
        "asus"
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
    use super::protocol::{
        self, Scale, Status, OMNI_MOUSE_REPORT_ID, OMNI_RECEIVER_REPORT_ID, SHORT_REPORT,
    };
    use super::{model_for, omni_mouse, ASUS_VID, OMNI_INTERFACE, OMNI_PID};
    use crate::sources::{Device, DeviceKind};
    use hidapi::{HidApi, HidDevice};
    use std::collections::HashMap;
    use std::ffi::CString;
    use std::time::{Duration, Instant};

    /// Temps maximal pour obtenir une réponse.
    const REPLY_TIMEOUT: Duration = Duration::from_millis(500);
    /// Durée d'une lecture individuelle (on boucle jusqu'à `REPLY_TIMEOUT`).
    const READ_SLICE_MS: i32 = 100;

    /// Ce qu'on va interroger : une souris en direct, ou un récepteur Omni.
    enum Target {
        Direct(&'static super::Model),
        /// Chemins des collections « récepteur » (col01) et « souris » (col03).
        Omni {
            receiver: CString,
            mouse: CString,
        },
    }

    #[derive(Default)]
    pub struct AsusHid {
        api: Option<HidApi>,
        /// Collection qui a répondu la dernière fois, par modèle.
        working_path: HashMap<&'static str, CString>,
        /// Dernier état lu, par clé. La souris s'endort après quelques
        /// minutes sans bouger : on garde alors ce niveau plutôt que de la
        /// faire disparaître du tray à chaque sieste.
        last: HashMap<&'static str, (u8, bool)>,
    }

    impl AsusHid {
        pub fn read(&mut self) -> Vec<Device> {
            if self.api.is_none() {
                self.api = HidApi::new().ok();
            }
            let Some(api) = self.api.as_mut() else {
                return Vec::new();
            };
            if api.reset_devices().is_err() || api.add_devices(ASUS_VID, 0).is_err() {
                return Vec::new();
            }

            let mut direct: Vec<(&'static super::Model, CString)> = Vec::new();
            // Collections du récepteur Omni, regroupées par récepteur.
            let mut omni: HashMap<String, (Option<CString>, Option<CString>)> = HashMap::new();
            for info in api.device_list() {
                if info.product_id() == OMNI_PID {
                    if info.interface_number() != OMNI_INTERFACE {
                        continue;
                    }
                    let path = info.path().to_string_lossy().to_lowercase();
                    let entry = omni.entry(receiver_instance(&path)).or_default();
                    if path.contains("&col01") {
                        entry.0 = Some(info.path().to_owned());
                    } else if path.contains("&col03") {
                        entry.1 = Some(info.path().to_owned());
                    }
                } else if let Some(model) = model_for(info.product_id()) {
                    if info.interface_number() == model.interface {
                        direct.push((model, info.path().to_owned()));
                    }
                }
            }
            // Le câble d'abord (il sait que la souris charge), puis la
            // collection qui a répondu la dernière fois.
            direct.sort_by_key(|(model, path)| {
                (!model.wired, self.working_path.get(model.key) != Some(path))
            });

            let mut targets: Vec<(Target, CString)> = direct
                .into_iter()
                .map(|(model, path)| (Target::Direct(model), path))
                .collect();
            for (receiver, mouse) in omni.into_values() {
                if let (Some(receiver), Some(mouse)) = (receiver, mouse) {
                    let path = mouse.clone();
                    targets.push((Target::Omni { receiver, mouse }, path));
                }
            }

            let mut devices: Vec<Device> = Vec::new();
            for (target, path) in targets {
                let (key, name, status, wired) = match &target {
                    Target::Direct(model) => {
                        if devices
                            .iter()
                            .any(|d| d.id == format!("asus:{}", model.key))
                        {
                            continue;
                        }
                        let Ok(handle) = api.open_path(&path) else {
                            continue;
                        };
                        let status = query(&handle, 0, model.report_len, model.scale);
                        if status != Status::Invalid {
                            self.working_path.insert(model.key, path.clone());
                        }
                        (model.key, model.name, status, model.wired)
                    }
                    Target::Omni { receiver, mouse } => {
                        let paired = api
                            .open_path(receiver)
                            .ok()
                            .map(|h| read_paired(&h))
                            .unwrap_or_default();
                        let (key, name) = omni_mouse(&paired);
                        let Ok(handle) = api.open_path(mouse) else {
                            continue;
                        };
                        let status =
                            query(&handle, OMNI_MOUSE_REPORT_ID, SHORT_REPORT, Scale::Percent);
                        (key, name, status, false)
                    }
                };
                let id = format!("asus:{key}");
                if devices.iter().any(|d| d.id == id) {
                    continue;
                }
                let reading = match status {
                    Status::Battery { percent, charging } => {
                        let reading = (percent, charging || wired);
                        self.last.insert(key, reading);
                        Some(reading)
                    }
                    Status::Asleep => self.last.get(key).copied(),
                    Status::Invalid => None,
                };
                if let Some((percent, charging)) = reading {
                    devices.push(Device {
                        id,
                        name: name.to_string(),
                        percent,
                        source: "asus",
                        kind: DeviceKind::Mouse,
                        charging: Some(charging),
                    });
                }
            }
            devices
        }
    }

    /// Partie du chemin Windows commune à toutes les collections d'un même
    /// récepteur : `\\?\hid#vid_0b05&pid_1ace&mi_02&col03#<instance>&0002#{…}`
    /// donne `<instance>` sans le numéro de collection final.
    fn receiver_instance(path: &str) -> String {
        let instance = path.split('#').nth(2).unwrap_or(path);
        match instance.rfind('&') {
            Some(cut) if cut > 0 => instance[..cut].to_string(),
            _ => instance.to_string(),
        }
    }

    /// Écrit une requête et renvoie le premier rapport qui y répond.
    fn exchange(
        handle: &HidDevice,
        request: &[u8],
        mut parse: impl FnMut(&[u8]) -> bool,
    ) -> Option<Vec<u8>> {
        handle.write(request).ok()?;
        let deadline = Instant::now() + REPLY_TIMEOUT;
        let mut buf = [0u8; 128];
        while Instant::now() < deadline {
            let read = handle.read_timeout(&mut buf, READ_SLICE_MS).ok()?;
            if read > 0 && parse(&buf[..read]) {
                return Some(buf[..read].to_vec());
            }
        }
        None
    }

    /// Demande l'état d'énergie de la souris.
    pub fn query(handle: &HidDevice, report_id: u8, len: usize, scale: Scale) -> Status {
        let request = protocol::battery_request(report_id, len);
        exchange(handle, &request, |r| {
            protocol::parse_battery(r, report_id, scale) != Status::Invalid
        })
        .map_or(Status::Invalid, |r| {
            protocol::parse_battery(&r, report_id, scale)
        })
    }

    /// Demande au récepteur Omni la liste de ses appareils appairés.
    fn read_paired(handle: &HidDevice) -> Vec<u16> {
        exchange(handle, &protocol::paired_request(), |r| {
            r.first() == Some(&OMNI_RECEIVER_REPORT_ID)
        })
        .map(|r| protocol::parse_paired(&r))
        .unwrap_or_default()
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
        let dongle = model_for(0x1960).expect("Keris Wireless connue");
        let cable = model_for(0x195e).expect("Keris Wireless en câble connue");
        assert_eq!(dongle.key, cable.key);
        assert_eq!(dongle.scale, Scale::Quarters);
        assert!(!dongle.wired && cable.wired);
        assert_eq!(model_for(0x18b4).map(|m| m.interface), Some(1));
        // Le récepteur Omni n'est pas un modèle : il a son propre traitement.
        assert!(model_for(OMNI_PID).is_none());
    }

    #[test]
    fn la_souris_omni_garde_la_cle_de_son_modele() {
        // Une Harpe Ace par le récepteur Omni ou en câble : même appareil.
        let (key, _) = omni_mouse(&[0x1a94]);
        assert_eq!(Some(key), model_for(0x1a92).map(|m| m.key));
        // Un clavier appairé avant la souris est ignoré.
        assert_eq!(omni_mouse(&[0x1234, 0x1b18]).0, "rog-keris-ii-ace");
        assert_eq!(omni_mouse(&[]), OMNI_FALLBACK);
    }
}
