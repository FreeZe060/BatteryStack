//! Base d'appareils participative : signaler un appareil non reconnu.
//!
//! BatteryStack ne connaît que les modèles listés dans `sources/`. Quand un
//! utilisateur a un casque ou une souris d'une autre marque (ou un modèle
//! plus récent), il peut, depuis l'écran « Tous les appareils », envoyer ses
//! identifiants USB en un clic. Aucun serveur : l'appli ouvre une issue
//! GitHub préremplie dans le navigateur, avec le modèle
//! `.github/ISSUE_TEMPLATE/device-report.yml`. L'utilisateur relit tout et
//! l'envoie lui-même avec son compte GitHub ; rien ne part sans lui.
//!
//! Ce qu'on envoie est volontairement limité à ce que le fabricant a gravé
//! dans l'appareil : identifiants fabricant et produit (VID:PID), nom du
//! fabricant et du produit, collections HID (usage page, usage, interface).
//! Jamais de numéro de série, de chemin Windows ni de nom d'appareil
//! Bluetooth (que l'utilisateur a pu renommer avec son prénom) : les
//! appareils Bluetooth sont exclus, leur batterie passe par Windows.
//!
//! Tout ce fichier est pur (testable sur Linux) sauf [`hid`] et [`open_url`],
//! compilés seulement sous Windows.

use crate::sources::{
    asus, corsair, glorious, hyperx, logitech, playstation, razer, steelseries, turtle_beach,
    DeviceKind,
};
use serde::Serialize;
use std::collections::BTreeMap;

/// Page « nouvelle issue » du dépôt. Seule adresse que l'appli accepte
/// d'ouvrir (voir [`is_issue_url`]).
pub const NEW_ISSUE_URL: &str = "https://github.com/FreeZe060/BatteryStack/issues/new";
/// Modèle d'issue dédié, dont les champs portent les `id` remplis ici.
pub const TEMPLATE: &str = "device-report.yml";

/// Identifiant fabricant de Microsoft : les manettes Xbox sont lues par
/// Windows.Gaming.Input (voir `sources/xbox.rs`), pas par une liste de modèles.
const MICROSOFT_VID: u16 = 0x045e;

/// Longueur maximale d'un nom affiché ou envoyé, en caractères.
const MAX_NAME: usize = 64;
/// Nombre maximal de collections listées dans le rapport : une souris en a
/// 3 à 6, un clavier de jeu une dizaine. Au-delà, l'adresse serait trop longue.
const MAX_COLLECTIONS: usize = 24;

/// Fabricants de périphériques de jeu ou audio sans fil. Un appareil non
/// reconnu de ces marques est montré d'office ; les autres (webcam, clé
/// USB…) seulement si l'utilisateur demande « tous les périphériques ».
const LIKELY_VENDORS: &[u16] = &[
    0x1532, // Razer
    0x046d, // Logitech
    0x1038, // SteelSeries
    0x03f0, // HP (HyperX)
    0x0951, // Kingston (anciens HyperX)
    0x1b1c, // Corsair
    0x0b05, // ASUS
    0x258a, // Sinowealth (Glorious et d'autres)
    0x1e7d, // ROCCAT (Turtle Beach)
    0x10f5, // Turtle Beach
    0x054c, // Sony
    0x045e, // Microsoft
    0x057e, // Nintendo
    0x2dc8, // 8BitDo
    0x3554, // Pulsar
    0x2516, // Cooler Master
    0x0db0, // MSI
    0x31e3, // Wooting
    0x3434, // Keychron
    0x1395, // EPOS / Sennheiser
    0x0b0e, // Jabra
    0x9886, // Astro
    0x0909, // Audio-Technica
    0x3285, // Nacon
    0x0e6f, // PDP
    0x20d6, // PowerA
    0x044f, // Thrustmaster
];

/// Mots qui trahissent un appareil sans fil, quelle que soit la marque.
const WIRELESS_WORDS: &[&str] = &[
    "wireless",
    "receiver",
    "dongle",
    "2.4",
    "headset",
    "headphone",
    "earbud",
    "controller",
    "gamepad",
    "lightspeed",
    "hyperspeed",
    "slipstream",
    "unifying",
    "sans fil",
];

/// Comment l'appareil est relié au PC, d'après Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bus {
    Usb,
    Bluetooth,
    /// I²C, SPI (pavé tactile d'un portable…) ou inconnu.
    Other,
}

/// Une collection HID : Windows expose chaque « fonction » d'un appareil
/// (pointeur, touches multimédia, canal du fabricant…) comme un
/// périphérique à part. C'est ce qui permet de trouver par où lire la batterie.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Collection {
    pub usage_page: u16,
    pub usage: u16,
    pub interface: i32,
}

/// Une ligne de la liste HID de Windows, réduite à ce qu'on a le droit
/// d'envoyer. `hid::entries` la remplit ; les tests la construisent à la main.
#[derive(Debug, Clone)]
pub struct HidEntry {
    pub vid: u16,
    pub pid: u16,
    pub manufacturer: Option<String>,
    pub product: Option<String>,
    pub bus: Bus,
    pub collection: Collection,
}

/// Version de l'appli et de Windows, ajoutées au rapport.
#[derive(Debug, Clone)]
pub struct Env {
    pub app_version: String,
    pub windows: String,
}

/// Un appareil que BatteryStack ne sait pas encore lire, prêt à être signalé.
/// Envoyé tel quel au front (`camelCase`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnknownDevice {
    /// « 1532:00c1 », unique dans la liste.
    pub key: String,
    pub name: String,
    pub manufacturer: Option<String>,
    pub kind: DeviceKind,
    /// Probablement un appareil sans fil de jeu ou audio : montré d'office.
    pub likely: bool,
    /// Le texte exact envoyé dans l'issue, affiché avant l'envoi.
    pub report: String,
    /// L'adresse de l'issue préremplie.
    pub issue_url: String,
}

/// Retire les caractères de contrôle et les espaces superflus, et coupe les
/// noms trop longs. Une chaîne vide devient `None`.
fn clean(text: Option<&str>) -> Option<String> {
    let text: String = text?
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if text.is_empty() {
        return None;
    }
    Some(text.chars().take(MAX_NAME).collect())
}

/// Vrai si une source de BatteryStack sait déjà lire cet appareil.
pub fn is_supported(vid: u16, pid: u16, product: Option<&str>, collections: &[Collection]) -> bool {
    match vid {
        razer::RAZER_VID => razer::model_for_device(pid, product).is_some(),
        hyperx::HP_VID => hyperx::model_for(pid).is_some(),
        steelseries::STEELSERIES_VID => steelseries::model_for(pid).is_some(),
        corsair::CORSAIR_VID => corsair::model_for(pid).is_some(),
        asus::ASUS_VID => pid == asus::OMNI_PID || asus::model_for(pid).is_some(),
        glorious::SINOWEALTH_VID => glorious::model_for(pid).is_some(),
        turtle_beach::ROCCAT_VID => turtle_beach::model_for(pid).is_some(),
        playstation::SONY_VID => playstation::model_for(pid).is_some(),
        // Logitech n'a pas de liste de modèles : tout ce qui parle HID++
        // (page vendeur 0xFF00, usage 1 ou 2) est lu par la source.
        logitech::LOGITECH_VID => {
            logitech::is_receiver(pid)
                || collections
                    .iter()
                    .any(|c| c.usage_page == 0xff00 && matches!(c.usage, 1 | 2))
        }
        // Manettes Xbox : lues par Windows.Gaming.Input.
        MICROSOFT_VID => collections.iter().any(is_gamepad),
        _ => false,
    }
}

fn is_gamepad(c: &Collection) -> bool {
    c.usage_page == 0x0001 && matches!(c.usage, 0x04 | 0x05)
}

/// Type probable : d'après le nom d'abord (« headset »), sinon d'après les
/// collections HID standard (souris 01:02, clavier 01:06, manette 01:04/05).
pub fn guess_kind(name: &str, collections: &[Collection]) -> DeviceKind {
    let by_name = DeviceKind::guess_from_name(name);
    if by_name != DeviceKind::Other {
        return by_name;
    }
    let has = |page: u16, usage: u16| {
        collections
            .iter()
            .any(|c| c.usage_page == page && c.usage == usage)
    };
    if collections.iter().any(is_gamepad) {
        DeviceKind::Controller
    } else if has(0x0001, 0x02) {
        DeviceKind::Mouse
    } else if has(0x0001, 0x06) {
        DeviceKind::Keyboard
    } else if has(0x000b, 0x05) {
        // Page « téléphonie », usage « casque » : micro-casques.
        DeviceKind::Headset
    } else {
        DeviceKind::Other
    }
}

fn is_likely(vid: u16, name: &str) -> bool {
    let name = name.to_lowercase();
    LIKELY_VENDORS.contains(&vid) || WIRELESS_WORDS.iter().any(|w| name.contains(w))
}

fn kind_word(kind: DeviceKind) -> &'static str {
    match kind {
        DeviceKind::Headset => "headset",
        DeviceKind::Mouse => "mouse",
        DeviceKind::Keyboard => "keyboard",
        DeviceKind::Controller => "controller",
        DeviceKind::Other => "unknown",
    }
}

/// Le texte du rapport, en anglais pour tous les contributeurs. C'est
/// exactement ce que l'utilisateur voit avant d'envoyer.
pub fn report_text(
    vid: u16,
    pid: u16,
    name: &str,
    manufacturer: Option<&str>,
    kind: DeviceKind,
    collections: &[Collection],
) -> String {
    let mut lines = vec![
        format!("Device:        {name}"),
        format!("Manufacturer:  {}", manufacturer.unwrap_or("?")),
        format!("USB ID:        {vid:04x}:{pid:04x}"),
        format!("Guessed type:  {}", kind_word(kind)),
        "HID collections (usage_page:usage  interface):".to_string(),
    ];
    for c in collections.iter().take(MAX_COLLECTIONS) {
        lines.push(format!(
            "  {:04x}:{:04x}  if {}",
            c.usage_page, c.usage, c.interface
        ));
    }
    if collections.len() > MAX_COLLECTIONS {
        lines.push(format!("  … {} more", collections.len() - MAX_COLLECTIONS));
    }
    lines.join("\n")
}

/// Encode un texte pour une adresse web (RFC 3986) : tout sauf les
/// caractères « non réservés » devient `%XX`, octet par octet en UTF-8.
pub fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 3);
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// L'adresse de l'issue préremplie. GitHub remplit chaque champ du modèle
/// dont l'`id` est passé en paramètre (`device`, `report`…).
pub fn issue_url(title: &str, device: &str, report: &str, env: &Env) -> String {
    let fields = [
        ("template", TEMPLATE),
        ("title", title),
        ("device", device),
        ("report", report),
        ("version", env.app_version.as_str()),
        ("windows", env.windows.as_str()),
    ];
    let query: Vec<String> = fields
        .iter()
        .map(|(key, value)| format!("{key}={}", encode(value)))
        .collect();
    format!("{NEW_ISSUE_URL}?{}", query.join("&"))
}

/// Vrai seulement pour une issue préremplie de ce dépôt : la commande
/// `open_device_report` refuse d'ouvrir toute autre adresse.
pub fn is_issue_url(url: &str) -> bool {
    url.strip_prefix(NEW_ISSUE_URL)
        .is_some_and(|rest| rest.starts_with('?'))
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// Regroupe les collections par appareil (VID:PID), écarte ce que
/// BatteryStack lit déjà et le Bluetooth, et prépare un rapport pour chacun.
/// Les appareils probables viennent d'abord, puis par nom.
pub fn unknown_devices(entries: &[HidEntry], env: &Env) -> Vec<UnknownDevice> {
    struct Group {
        manufacturer: Option<String>,
        product: Option<String>,
        bluetooth: bool,
        collections: Vec<Collection>,
    }
    let mut groups: BTreeMap<(u16, u16), Group> = BTreeMap::new();
    for entry in entries {
        // VID 0 : périphérique virtuel ou mal décrit, rien à signaler.
        if entry.vid == 0 {
            continue;
        }
        let group = groups.entry((entry.vid, entry.pid)).or_insert(Group {
            manufacturer: None,
            product: None,
            bluetooth: false,
            collections: Vec::new(),
        });
        group.manufacturer = group
            .manufacturer
            .take()
            .or_else(|| clean(entry.manufacturer.as_deref()));
        group.product = group
            .product
            .take()
            .or_else(|| clean(entry.product.as_deref()));
        group.bluetooth |= entry.bus == Bus::Bluetooth;
        if !group.collections.contains(&entry.collection) {
            group.collections.push(entry.collection);
        }
    }

    let mut devices: Vec<UnknownDevice> = groups
        .into_iter()
        .filter(|(_, g)| !g.bluetooth)
        .filter(|((vid, pid), g)| !is_supported(*vid, *pid, g.product.as_deref(), &g.collections))
        .map(|((vid, pid), mut g)| {
            g.collections.sort();
            let key = format!("{vid:04x}:{pid:04x}");
            let name = g.product.clone().unwrap_or_else(|| key.clone());
            let kind = guess_kind(&name, &g.collections);
            let report = report_text(
                vid,
                pid,
                &name,
                g.manufacturer.as_deref(),
                kind,
                &g.collections,
            );
            // Le nom contient souvent déjà la marque (« Razer Viper V3 Pro »).
            let device = match &g.manufacturer {
                Some(m) if !name.to_lowercase().contains(&m.to_lowercase()) => {
                    format!("{m} {name}")
                }
                _ => name.clone(),
            };
            let title = format!("[Device] {device} ({key})");
            UnknownDevice {
                likely: is_likely(vid, &name),
                issue_url: issue_url(&title, &device, &report, env),
                key,
                name,
                manufacturer: g.manufacturer,
                kind,
                report,
            }
        })
        .collect();
    devices.sort_by(|a, b| {
        b.likely
            .cmp(&a.likely)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    devices
}

/// Deux faux appareils pour le mode démo (captures d'écran, aperçu).
pub fn demo_entries() -> Vec<HidEntry> {
    let entry = |vid, pid, manufacturer: &str, product: &str, page, usage, interface| HidEntry {
        vid,
        pid,
        manufacturer: Some(manufacturer.to_string()),
        product: Some(product.to_string()),
        bus: Bus::Usb,
        collection: Collection {
            usage_page: page,
            usage,
            interface,
        },
    };
    vec![
        entry(0x3554, 0xf58a, "Pulsar", "X2 V2 Wireless", 0x0001, 0x02, 0),
        entry(0x3554, 0xf58a, "Pulsar", "X2 V2 Wireless", 0x000c, 0x01, 1),
        entry(0x3554, 0xf58a, "Pulsar", "X2 V2 Wireless", 0xff02, 0x02, 2),
        entry(0x1395, 0x0300, "EPOS", "EPOS H3PRO Hybrid", 0x000c, 0x01, 3),
        entry(0x1395, 0x0300, "EPOS", "EPOS H3PRO Hybrid", 0x000b, 0x05, 3),
        entry(0x0c45, 0x6366, "Microdia", "Webcam C270", 0x000c, 0x01, 4),
    ]
}

/// Lecture de la liste HID de Windows, compilée uniquement sous Windows.
#[cfg(windows)]
pub mod hid {
    use super::{Bus, Collection, HidEntry};
    use hidapi::{BusType, HidApi};

    /// Toutes les collections HID visibles, sans numéro de série ni chemin.
    pub fn entries() -> Vec<HidEntry> {
        let Ok(api) = HidApi::new() else {
            return Vec::new();
        };
        api.device_list()
            .map(|info| HidEntry {
                vid: info.vendor_id(),
                pid: info.product_id(),
                manufacturer: info.manufacturer_string().map(str::to_string),
                product: info.product_string().map(str::to_string),
                bus: match info.bus_type() {
                    BusType::Usb => Bus::Usb,
                    BusType::Bluetooth => Bus::Bluetooth,
                    _ => Bus::Other,
                },
                collection: Collection {
                    usage_page: info.usage_page(),
                    usage: info.usage(),
                    interface: info.interface_number(),
                },
            })
            .collect()
    }

    /// « Windows 11 24H2 (build 26100) », lu dans le registre.
    pub fn windows_version() -> String {
        use windows_registry::LOCAL_MACHINE;
        let Ok(key) = LOCAL_MACHINE.open(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion") else {
            return "Windows".to_string();
        };
        let build = key.get_string("CurrentBuild").unwrap_or_default();
        let display = key.get_string("DisplayVersion").unwrap_or_default();
        // Windows 11 se déclare encore « Windows 10 » dans ProductName :
        // c'est le numéro de build qui fait foi (22000 et plus).
        let major = match build.parse::<u32>() {
            Ok(n) if n >= 22000 => "Windows 11",
            Ok(_) => "Windows 10",
            Err(_) => "Windows",
        };
        format!("{major} {display} (build {build})")
            .replace("  ", " ")
            .replace(" (build )", "")
    }
}

/// Ouvre l'adresse dans le navigateur par défaut (ShellExecute).
#[cfg(windows)]
pub fn open_url(url: &str) -> Result<(), String> {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let url = HSTRING::from(url);
    // SAFETY: les deux chaînes vivent jusqu'au retour de l'appel.
    let result = unsafe {
        ShellExecuteW(
            None,
            &HSTRING::from("open"),
            &url,
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    // ShellExecute renvoie une valeur > 32 en cas de succès.
    if result.0 as isize > 32 {
        Ok(())
    } else {
        Err(format!("ShellExecute : code {}", result.0 as isize))
    }
}

#[cfg(not(windows))]
pub fn open_url(_url: &str) -> Result<(), String> {
    Err("Windows uniquement".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env() -> Env {
        Env {
            app_version: "0.3.0".into(),
            windows: "Windows 11 24H2 (build 26100)".into(),
        }
    }

    fn entry(vid: u16, pid: u16, product: &str, bus: Bus, c: (u16, u16, i32)) -> HidEntry {
        HidEntry {
            vid,
            pid,
            manufacturer: Some("Maker".into()),
            product: Some(product.into()),
            bus,
            collection: Collection {
                usage_page: c.0,
                usage: c.1,
                interface: c.2,
            },
        }
    }

    #[test]
    fn regroupe_les_collections_d_un_meme_appareil() {
        let entries = vec![
            entry(0x3554, 0xf58a, "X2 Wireless", Bus::Usb, (1, 2, 0)),
            entry(0x3554, 0xf58a, "X2 Wireless", Bus::Usb, (0xff02, 2, 2)),
            entry(0x3554, 0xf58a, "X2 Wireless", Bus::Usb, (1, 2, 0)),
        ];
        let list = unknown_devices(&entries, &env());
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].key, "3554:f58a");
        assert_eq!(list[0].kind, DeviceKind::Mouse);
        assert!(list[0].likely);
        assert!(list[0].report.contains("0001:0002  if 0"));
        assert!(list[0].report.contains("ff02:0002  if 2"));
        assert_eq!(list[0].report.matches("if 0").count(), 1);
    }

    #[test]
    fn ecarte_les_appareils_deja_lus_et_le_bluetooth() {
        let entries = vec![
            // Naga V3 Pro, déjà connue.
            entry(0x1532, 0x00e8, "Razer Naga V3 Pro", Bus::Usb, (1, 2, 0)),
            // Cloud Alpha Wireless, déjà connu.
            entry(
                0x03f0,
                0x098d,
                "Cloud Alpha Wireless",
                Bus::Usb,
                (0xff43, 0x0202, 0),
            ),
            // Récepteur Logitech : lu par HID++.
            entry(0x046d, 0xc547, "USB Receiver", Bus::Usb, (0xff00, 2, 2)),
            // Manette Xbox : lue par Windows.
            entry(0x045e, 0x0b12, "Controller", Bus::Usb, (1, 5, 0)),
            // Écouteurs Bluetooth : pourraient porter un prénom.
            entry(
                0x004c,
                0x2002,
                "AirPods de Tim",
                Bus::Bluetooth,
                (0xc, 1, -1),
            ),
            // Razer inconnue : à signaler.
            entry(0x1532, 0x00c0, "Razer Viper V3 Pro", Bus::Usb, (1, 2, 0)),
        ];
        let keys: Vec<_> = unknown_devices(&entries, &env())
            .into_iter()
            .map(|d| d.key)
            .collect();
        assert_eq!(keys, vec!["1532:00c0"]);
    }

    #[test]
    fn les_appareils_probables_passent_devant() {
        let entries = vec![
            entry(0x0c45, 0x6366, "Webcam C270", Bus::Usb, (0xc, 1, 0)),
            entry(
                0x1234,
                0x0001,
                "Acme Wireless Headset",
                Bus::Usb,
                (0xc, 1, 3),
            ),
        ];
        let list = unknown_devices(&entries, &env());
        assert_eq!(list[0].name, "Acme Wireless Headset");
        assert_eq!(list[0].kind, DeviceKind::Headset);
        assert!(list[0].likely);
        assert!(!list[1].likely);
    }

    #[test]
    fn le_rapport_ne_contient_ni_serie_ni_chemin() {
        let list = unknown_devices(
            &[entry(
                0x1234,
                0x0001,
                "Pad\u{0}\n  Pro",
                Bus::Usb,
                (1, 5, 0),
            )],
            &env(),
        );
        let d = &list[0];
        assert_eq!(d.name, "Pad Pro");
        assert!(!d.report.contains('\0'));
        assert!(!d.report.to_lowercase().contains("serial"));
        assert!(!d.report.contains("\\\\?\\"));
    }

    #[test]
    fn adresse_preremplie_et_encodee() {
        let list = unknown_devices(
            &[entry(0x1234, 0x0001, "Souris é & co", Bus::Usb, (1, 2, 0))],
            &env(),
        );
        let url = &list[0].issue_url;
        assert!(url.starts_with(
            "https://github.com/FreeZe060/BatteryStack/issues/new?template=device-report.yml&title="
        ));
        assert!(url.contains("&device=Maker%20Souris%20%C3%A9%20%26%20co&"));
        assert!(url.contains("&version=0.3.0&"));
        assert!(is_issue_url(url));
        assert!(url.len() < 4000);
    }

    #[test]
    fn n_ouvre_que_les_issues_du_depot() {
        assert!(is_issue_url(
            "https://github.com/FreeZe060/BatteryStack/issues/new?title=x"
        ));
        assert!(!is_issue_url(
            "https://github.com/FreeZe060/BatteryStack/issues/new"
        ));
        assert!(!is_issue_url(
            "https://github.com/FreeZe060/BatteryStack/issues/newx?a"
        ));
        assert!(!is_issue_url("https://evil.example/?https://github.com"));
        assert!(!is_issue_url("file:///C:/Windows/System32/calc.exe"));
        assert!(!is_issue_url(
            "https://github.com/FreeZe060/BatteryStack/issues/new?a b"
        ));
    }

    #[test]
    fn devine_le_type_par_les_collections() {
        let c = |page, usage| Collection {
            usage_page: page,
            usage,
            interface: 0,
        };
        assert_eq!(guess_kind("X2", &[c(1, 2)]), DeviceKind::Mouse);
        assert_eq!(guess_kind("K70", &[c(1, 6)]), DeviceKind::Keyboard);
        assert_eq!(guess_kind("Pad", &[c(1, 5)]), DeviceKind::Controller);
        assert_eq!(guess_kind("H3", &[c(0xb, 5)]), DeviceKind::Headset);
        assert_eq!(guess_kind("Box", &[c(0xc, 1)]), DeviceKind::Other);
    }

    #[test]
    fn le_mode_demo_donne_des_appareils_a_signaler() {
        let list = unknown_devices(&demo_entries(), &env());
        assert_eq!(list.len(), 3);
        assert!(list[0].likely && list[1].likely && !list[2].likely);
    }
}
