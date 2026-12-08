//! Dongle au mauvais endroit : hub USB chargé, port en façade, disque USB
//! juste à côté.
//!
//! Pour chaque dongle que BatteryStack sait lire, on remonte l'arbre des
//! périphériques de Windows (CfgMgr32) : la collection HID, puis l'appareil
//! USB, puis le hub sur lequel il est branché. On regarde :
//! - si ce hub est celui du PC (« root hub », port de la carte mère) ou un
//!   hub ajouté, et combien d'appareils il porte (webcam, disque, casque…) ;
//! - l'emplacement physique du port, que le fabricant du PC décrit dans le
//!   firmware (`_PLD` en ACPI : façade, arrière, côté). Beaucoup de cartes
//!   mères ne le renseignent pas : on se tait alors ;
//! - les disques USB sur le même hub : l'USB 3 émet du bruit autour de
//!   2,4 GHz, juste dans la bande des dongles (documenté par Intel).
//!
//! Tout est pur ici sauf le module `windows`, qui lit l'arbre.

use serde::Serialize;

/// Face du PC où se trouve le port, d'après le firmware.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Panel {
    Front,
    Back,
    Side,
    Top,
    Unknown,
}

/// Lit la face du port dans un tampon `_PLD` (ACPI 6, « Physical Location
/// of Device ») : bits 67 à 69, soit les bits 3 à 5 de l'octet 8. Le bit 64
/// dit si le port est visible de l'extérieur ; un port interne (connecteur
/// de la carte mère, souvent relié à la façade) n'a pas de face fiable.
pub fn panel_from_pld(pld: &[u8]) -> Panel {
    if pld.len() < 16 {
        return Panel::Unknown;
    }
    let visible = pld[8] & 1 == 1;
    match (visible, (pld[8] >> 3) & 0b111) {
        (true, 0) => Panel::Top,
        (true, 2 | 3) => Panel::Side,
        (true, 4) => Panel::Front,
        (true, 5) => Panel::Back,
        _ => Panel::Unknown,
    }
}

/// Type d'un voisin sur le même hub, d'après son pilote.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum NeighborKind {
    /// Disque ou clé USB : gros débit, bruit à 2,4 GHz en USB 3.
    Storage,
    /// Webcam ou carte d'acquisition : gros débit continu.
    Camera,
    /// Carte son, micro, casque filaire : débit continu.
    Audio,
    Hub,
    Other,
}

impl NeighborKind {
    /// Les pilotes Windows qui trahissent le type (en minuscules).
    pub fn from_services(services: &[String]) -> Self {
        let has = |names: &[&str]| {
            services
                .iter()
                .any(|s| names.contains(&s.to_lowercase().as_str()))
        };
        if has(&["usbstor", "uaspstor"]) {
            NeighborKind::Storage
        } else if has(&["usbvideo"]) {
            NeighborKind::Camera
        } else if has(&["usbaudio", "usbaudio2"]) {
            NeighborKind::Audio
        } else if has(&["usbhub", "usbhub3"]) {
            NeighborKind::Hub
        } else {
            NeighborKind::Other
        }
    }

    /// Appareil qui charge le hub (débit continu ou élevé).
    pub fn is_heavy(self) -> bool {
        matches!(
            self,
            NeighborKind::Storage | NeighborKind::Camera | NeighborKind::Audio
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Neighbor {
    pub name: String,
    pub kind: NeighborKind,
}

/// Où est branché un dongle, tel que lu dans Windows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Port {
    /// Nom du dongle (« Razer Naga V3 Pro »).
    pub name: String,
    /// Branché sur un hub ajouté plutôt que directement sur le PC.
    pub on_hub: bool,
    /// Nom du hub, s'il en est un (« USB2.0 Hub »).
    pub hub_name: Option<String>,
    /// Les autres appareils branchés sur le même hub.
    pub neighbors: Vec<Neighbor>,
    pub panel: Panel,
}

/// Un défaut d'emplacement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "code",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Issue {
    /// Sur un hub qui porte beaucoup d'appareils, ou des appareils gourmands.
    CrowdedHub { count: usize, heavy: Vec<String> },
    /// Port en façade.
    FrontPanel,
    /// Un disque USB sur le même hub (bruit USB 3 à 2,4 GHz). Seulement
    /// pour un hub ajouté : sur le PC, « même hub » veut dire « même
    /// contrôleur », pas forcément le port d'à côté.
    NextToStorage { names: Vec<String> },
}

/// À partir de combien d'autres appareils un hub est « chargé ».
pub const CROWDED: usize = 3;

/// Ce que l'écran montre pour un dongle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlacementView {
    pub name: String,
    pub on_hub: bool,
    pub hub_name: Option<String>,
    pub neighbors: Vec<Neighbor>,
    pub panel: Panel,
    pub issues: Vec<Issue>,
}

/// Les défauts d'un emplacement.
pub fn assess(port: &Port) -> Vec<Issue> {
    let mut issues = Vec::new();
    if port.on_hub {
        let heavy: Vec<String> = port
            .neighbors
            .iter()
            .filter(|n| n.kind.is_heavy())
            .map(|n| n.name.clone())
            .collect();
        if port.neighbors.len() >= CROWDED || !heavy.is_empty() {
            issues.push(Issue::CrowdedHub {
                count: port.neighbors.len(),
                heavy,
            });
        }
        let storage: Vec<String> = port
            .neighbors
            .iter()
            .filter(|n| n.kind == NeighborKind::Storage)
            .map(|n| n.name.clone())
            .collect();
        if !storage.is_empty() {
            issues.push(Issue::NextToStorage { names: storage });
        }
    }
    if port.panel == Panel::Front {
        issues.push(Issue::FrontPanel);
    }
    issues
}

pub fn view(port: Port) -> PlacementView {
    let issues = assess(&port);
    PlacementView {
        name: port.name,
        on_hub: port.on_hub,
        hub_name: port.hub_name,
        neighbors: port.neighbors,
        panel: port.panel,
        issues,
    }
}

/// Deux dongles inventés pour le mode démo : la souris en façade, le casque
/// sur un hub chargé avec une webcam et un disque.
pub fn demo() -> Vec<PlacementView> {
    let neighbor = |name: &str, kind| Neighbor {
        name: name.to_string(),
        kind,
    };
    vec![
        view(Port {
            name: "HyperX Cloud Alpha Wireless".into(),
            on_hub: true,
            hub_name: Some("USB 3.0 Hub".into()),
            neighbors: vec![
                neighbor("Logitech BRIO", NeighborKind::Camera),
                neighbor("Samsung Portable SSD T7", NeighborKind::Storage),
                neighbor("SteelSeries Apex Pro", NeighborKind::Other),
            ],
            panel: Panel::Unknown,
        }),
        view(Port {
            name: "Razer Naga V3 Pro".into(),
            on_hub: false,
            hub_name: None,
            neighbors: Vec::new(),
            panel: Panel::Front,
        }),
    ]
}

#[cfg(windows)]
pub mod windows {
    //! Lecture de l'arbre des périphériques avec CfgMgr32.
    use super::{panel_from_pld, Neighbor, NeighborKind, Panel, Port};
    use crate::contribute::{is_supported, Collection};
    use hidapi::{BusType, HidApi};
    use windows::core::PCWSTR;
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        CM_Get_Child, CM_Get_DevNode_PropertyW, CM_Get_Device_IDW,
        CM_Get_Device_Interface_PropertyW, CM_Get_Parent, CM_Get_Sibling, CM_Locate_DevNodeW,
        CM_LOCATE_DEVNODE_NORMAL, CR_SUCCESS,
    };
    use windows::Win32::Devices::Properties::{
        DEVPKEY_Device_BusReportedDeviceDesc, DEVPKEY_Device_DeviceDesc, DEVPKEY_Device_InstanceId,
        DEVPKEY_Device_PhysicalDeviceLocation, DEVPKEY_Device_Service, DEVPROPTYPE,
    };
    use windows::Win32::Foundation::DEVPROPKEY;

    /// Limite de voisins lus : au-delà, le hub est de toute façon chargé.
    const MAX_NEIGHBORS: usize = 16;

    /// L'emplacement de chaque dongle lisible branché, un par modèle.
    pub fn ports() -> Vec<Port> {
        let Ok(api) = HidApi::new() else {
            return Vec::new();
        };
        let mut seen: Vec<(u16, u16)> = Vec::new();
        let mut ports = Vec::new();
        for info in api.device_list() {
            let key = (info.vendor_id(), info.product_id());
            let collection = Collection {
                usage_page: info.usage_page(),
                usage: info.usage(),
                interface: info.interface_number(),
            };
            if !matches!(info.bus_type(), BusType::Usb)
                || seen.contains(&key)
                || !is_supported(key.0, key.1, info.product_string(), &[collection])
            {
                continue;
            }
            let Ok(path) = info.path().to_str() else {
                continue;
            };
            let name = info
                .product_string()
                .map(str::to_string)
                .unwrap_or_else(|| format!("{:04x}:{:04x}", key.0, key.1));
            if let Some(port) = locate(path, name) {
                seen.push(key);
                ports.push(port);
            }
        }
        ports
    }

    /// Remonte de la collection HID jusqu'au hub.
    fn locate(interface_path: &str, name: String) -> Option<Port> {
        let instance = interface_instance_id(interface_path)?;
        let mut node = locate_node(&instance)?;
        // L'appareil USB lui-même : le premier ancêtre « USB\VID_… » qui
        // n'est pas une interface (« &MI_xx »).
        let usb = loop {
            let id = device_id(node)?;
            let upper = id.to_uppercase();
            if upper.starts_with("USB\\VID_") && !upper.contains("&MI_") {
                break node;
            }
            node = parent(node)?;
        };
        let hub = parent(usb)?;
        let hub_id = device_id(hub)?.to_uppercase();
        let on_hub = !hub_id.starts_with("USB\\ROOT_HUB");
        let panel = if on_hub {
            // Derrière un hub ajouté, c'est le port du hub qui compte.
            Panel::Unknown
        } else {
            property_bytes(usb, &DEVPKEY_Device_PhysicalDeviceLocation)
                .map(|pld| panel_from_pld(&pld))
                .unwrap_or(Panel::Unknown)
        };
        let neighbors = neighbors(hub, usb);
        Some(Port {
            name,
            on_hub,
            hub_name: on_hub.then(|| describe(hub)).flatten(),
            neighbors,
            panel,
        })
    }

    /// Les autres appareils du hub, avec leur type.
    fn neighbors(hub: u32, own: u32) -> Vec<Neighbor> {
        let mut list = Vec::new();
        let mut child = 0u32;
        // SAFETY : sorties écrites par CfgMgr32 dans des entiers locaux.
        if unsafe { CM_Get_Child(&mut child, hub, 0) } != CR_SUCCESS {
            return list;
        }
        loop {
            if child != own && list.len() < MAX_NEIGHBORS {
                let mut services: Vec<String> = property_string(child, &DEVPKEY_Device_Service)
                    .into_iter()
                    .collect();
                // Un appareil composite (webcam + micro…) a son pilote réel
                // sur ses interfaces, un niveau plus bas.
                let mut sub = 0u32;
                if unsafe { CM_Get_Child(&mut sub, child, 0) } == CR_SUCCESS {
                    loop {
                        services.extend(property_string(sub, &DEVPKEY_Device_Service));
                        let mut next = 0u32;
                        if unsafe { CM_Get_Sibling(&mut next, sub, 0) } != CR_SUCCESS {
                            break;
                        }
                        sub = next;
                    }
                }
                list.push(Neighbor {
                    name: describe(child).unwrap_or_else(|| "USB".into()),
                    kind: NeighborKind::from_services(&services),
                });
            }
            let mut next = 0u32;
            if unsafe { CM_Get_Sibling(&mut next, child, 0) } != CR_SUCCESS {
                break;
            }
            child = next;
        }
        list
    }

    /// Le nom que l'appareil annonce en USB, sinon celui du pilote.
    fn describe(node: u32) -> Option<String> {
        property_string(node, &DEVPKEY_Device_BusReportedDeviceDesc)
            .or_else(|| property_string(node, &DEVPKEY_Device_DeviceDesc))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }

    fn interface_instance_id(path: &str) -> Option<String> {
        let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
        let mut kind = DEVPROPTYPE::default();
        let mut buffer = [0u8; 1024];
        let mut size = buffer.len() as u32;
        // SAFETY : chaîne terminée par un zéro, tampon de taille annoncée.
        let result = unsafe {
            CM_Get_Device_Interface_PropertyW(
                PCWSTR(wide.as_ptr()),
                &DEVPKEY_Device_InstanceId,
                &mut kind,
                Some(buffer.as_mut_ptr()),
                &mut size,
                0,
            )
        };
        (result == CR_SUCCESS).then(|| utf16_bytes(&buffer[..size as usize]))
    }

    fn locate_node(instance: &str) -> Option<u32> {
        let wide: Vec<u16> = instance.encode_utf16().chain([0]).collect();
        let mut node = 0u32;
        // SAFETY : chaîne terminée par un zéro.
        let result = unsafe {
            CM_Locate_DevNodeW(&mut node, PCWSTR(wide.as_ptr()), CM_LOCATE_DEVNODE_NORMAL)
        };
        (result == CR_SUCCESS).then_some(node)
    }

    fn parent(node: u32) -> Option<u32> {
        let mut up = 0u32;
        // SAFETY : sortie dans un entier local.
        (unsafe { CM_Get_Parent(&mut up, node, 0) } == CR_SUCCESS).then_some(up)
    }

    fn device_id(node: u32) -> Option<String> {
        let mut buffer = [0u16; 512];
        // SAFETY : CfgMgr32 écrit dans le tampon dans la limite de sa taille.
        if unsafe { CM_Get_Device_IDW(node, &mut buffer, 0) } != CR_SUCCESS {
            return None;
        }
        let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        Some(String::from_utf16_lossy(&buffer[..len]))
    }

    fn property_bytes(node: u32, key: &DEVPROPKEY) -> Option<Vec<u8>> {
        let mut kind = DEVPROPTYPE::default();
        let mut buffer = [0u8; 1024];
        let mut size = buffer.len() as u32;
        // SAFETY : tampon local de taille annoncée.
        let result = unsafe {
            CM_Get_DevNode_PropertyW(
                node,
                key,
                &mut kind,
                Some(buffer.as_mut_ptr()),
                &mut size,
                0,
            )
        };
        (result == CR_SUCCESS).then(|| buffer[..size as usize].to_vec())
    }

    fn property_string(node: u32, key: &DEVPROPKEY) -> Option<String> {
        property_bytes(node, key).map(|b| utf16_bytes(&b))
    }

    /// Chaîne UTF-16 (octets petit-boutistes) jusqu'au premier zéro.
    fn utf16_bytes(bytes: &[u8]) -> String {
        let units: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .take_while(|&u| u != 0)
            .collect();
        String::from_utf16_lossy(&units)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pld(byte8: u8) -> Vec<u8> {
        let mut b = vec![0u8; 20];
        b[0] = 2; // révision
        b[8] = byte8;
        b
    }

    #[test]
    fn face_du_port() {
        // Visible (bit 0) + face sur les bits 3 à 5.
        assert_eq!(panel_from_pld(&pld(1 | (4 << 3))), Panel::Front);
        assert_eq!(panel_from_pld(&pld(1 | (5 << 3))), Panel::Back);
        assert_eq!(panel_from_pld(&pld(1 | (2 << 3))), Panel::Side);
        assert_eq!(panel_from_pld(&pld(1)), Panel::Top);
        assert_eq!(panel_from_pld(&pld(1 | (6 << 3))), Panel::Unknown);
        // Port interne : face non fiable.
        assert_eq!(panel_from_pld(&pld(4 << 3)), Panel::Unknown);
        // Tampon trop court.
        assert_eq!(panel_from_pld(&[0u8; 8]), Panel::Unknown);
    }

    #[test]
    fn type_d_apres_le_pilote() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(
            NeighborKind::from_services(&s(&["usbccgp", "USBSTOR"])),
            NeighborKind::Storage
        );
        assert_eq!(
            NeighborKind::from_services(&s(&["UASPStor"])),
            NeighborKind::Storage
        );
        assert_eq!(
            NeighborKind::from_services(&s(&["usbccgp", "usbvideo", "usbaudio"])),
            NeighborKind::Camera
        );
        assert_eq!(
            NeighborKind::from_services(&s(&["HidUsb"])),
            NeighborKind::Other
        );
        assert_eq!(NeighborKind::from_services(&[]), NeighborKind::Other);
    }

    fn port(on_hub: bool, neighbors: Vec<Neighbor>, panel: Panel) -> Port {
        Port {
            name: "Dongle".into(),
            on_hub,
            hub_name: None,
            neighbors,
            panel,
        }
    }

    fn n(name: &str, kind: NeighborKind) -> Neighbor {
        Neighbor {
            name: name.into(),
            kind,
        }
    }

    #[test]
    fn port_du_pc_sans_defaut() {
        assert!(assess(&port(false, vec![], Panel::Back)).is_empty());
        assert!(assess(&port(false, vec![], Panel::Unknown)).is_empty());
    }

    #[test]
    fn facade_signalee() {
        assert_eq!(
            assess(&port(false, vec![], Panel::Front)),
            vec![Issue::FrontPanel]
        );
    }

    #[test]
    fn hub_charge() {
        let many = vec![
            n("Clavier", NeighborKind::Other),
            n("Casque", NeighborKind::Other),
            n("Manette", NeighborKind::Other),
        ];
        assert_eq!(
            assess(&port(true, many, Panel::Unknown)),
            vec![Issue::CrowdedHub {
                count: 3,
                heavy: vec![]
            }]
        );
        // Deux appareils légers : rien à dire.
        let light = vec![
            n("Clavier", NeighborKind::Other),
            n("Casque", NeighborKind::Other),
        ];
        assert!(assess(&port(true, light, Panel::Unknown)).is_empty());
    }

    #[test]
    fn un_appareil_gourmand_suffit() {
        let issues = assess(&port(
            true,
            vec![n("BRIO", NeighborKind::Camera)],
            Panel::Unknown,
        ));
        assert_eq!(
            issues,
            vec![Issue::CrowdedHub {
                count: 1,
                heavy: vec!["BRIO".into()]
            }]
        );
    }

    #[test]
    fn disque_sur_le_meme_hub() {
        let issues = assess(&port(
            true,
            vec![n("SSD T7", NeighborKind::Storage)],
            Panel::Unknown,
        ));
        assert_eq!(issues.len(), 2);
        assert_eq!(
            issues[1],
            Issue::NextToStorage {
                names: vec!["SSD T7".into()]
            }
        );
        // Sur le hub du PC (même contrôleur), on ne conclut rien.
        assert!(assess(&port(
            false,
            vec![n("SSD", NeighborKind::Storage)],
            Panel::Unknown
        ))
        .is_empty());
    }

    #[test]
    fn demo_montre_les_deux_cas() {
        let d = demo();
        assert!(d[0]
            .issues
            .iter()
            .any(|i| matches!(i, Issue::CrowdedHub { .. })));
        assert_eq!(d[1].issues, vec![Issue::FrontPanel]);
    }
}
