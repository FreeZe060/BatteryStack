//! Source Bluetooth : lit le niveau de batterie que Windows connaît déjà.
//!
//! Quand un appareil Bluetooth (casque, manette, certaines souris) remonte sa
//! batterie, Windows la stocke dans une propriété du périphérique appelée
//! `DEVPKEY_Bluetooth_Battery`. C'est ce que tu vois dans
//! Paramètres > Bluetooth et appareils.
//!
//! On lit cette propriété directement avec l'API SetupAPI de Windows
//! (via le crate `windows`), sans lancer PowerShell : c'est instantané
//! et ça ne crée aucun processus.
//!
//! Déroulé d'une lecture :
//! 1. on demande à Windows la liste de tous les périphériques présents ;
//! 2. pour chacun, on essaie de lire `DEVPKEY_Bluetooth_Battery` ;
//! 3. ceux qui ont la propriété sont des appareils Bluetooth avec batterie :
//!    on récupère aussi leur nom et leur état de connexion.
//!
//! Limite connue : certains appareils Bluetooth Low Energy (BLE) ne remplissent
//! pas cette propriété. Il faudra une autre source (service GATT « Battery »)
//! pour eux, si tes appareils sont dans ce cas.

use super::{BatterySource, Device};

/// Un appareil vu par la source Bluetooth, avec son état de connexion.
/// Sert à l'exemple `scan` pour le diagnostic.
#[derive(Debug, Clone)]
pub struct ScannedDevice {
    pub device: Device,
    /// `false` quand l'appareil est appairé mais pas connecté en ce moment.
    /// Windows garde alors la dernière valeur connue, qui peut être ancienne.
    pub connected: bool,
}

pub struct BluetoothSource;

impl BluetoothSource {
    pub fn new() -> Self {
        BluetoothSource
    }

    /// Tous les appareils avec une batterie Bluetooth, connectés ou non.
    pub fn scan(&self) -> Vec<ScannedDevice> {
        #[cfg(windows)]
        {
            win::scan()
        }
        // Sur un autre système, la source ne trouve rien (mais le code compile).
        #[cfg(not(windows))]
        {
            Vec::new()
        }
    }
}

impl Default for BluetoothSource {
    fn default() -> Self {
        Self::new()
    }
}

impl BatterySource for BluetoothSource {
    fn name(&self) -> &'static str {
        "bluetooth"
    }

    fn read(&mut self) -> Vec<Device> {
        // On n'affiche que les appareils connectés : la valeur d'un appareil
        // éteint est celle de sa dernière connexion, ce serait trompeur.
        self.scan()
            .into_iter()
            .filter(|d| d.connected)
            .map(|d| d.device)
            .collect()
    }
}

/// Tout le code spécifique à Windows. Les appels Win32 sont `unsafe` en Rust
/// parce que le compilateur ne peut pas vérifier ce que fait Windows avec
/// les pointeurs qu'on lui passe : c'est à nous de respecter le contrat de l'API.
#[cfg(windows)]
mod win {
    use super::ScannedDevice;
    use crate::sources::{Device, DeviceKind};
    use std::collections::HashSet;
    use windows::core::GUID;
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        CM_Get_DevNode_Status, SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo,
        SetupDiGetClassDevsW, SetupDiGetDevicePropertyW, CM_DEVNODE_STATUS_FLAGS, CM_PROB,
        CR_SUCCESS, DIGCF_ALLCLASSES, DIGCF_PRESENT, DN_DEVICE_DISCONNECTED, HDEVINFO,
        SP_DEVINFO_DATA,
    };
    use windows::Win32::Devices::Properties::{
        DEVPKEY_Device_InstanceId, DEVPKEY_NAME, DEVPROPTYPE, DEVPROP_TYPE_BYTE,
        DEVPROP_TYPE_STRING,
    };
    use windows::Win32::Foundation::DEVPROPKEY;

    /// `DEVPKEY_Bluetooth_Battery` = {104EA319-6EE2-4701-BD47-8DDBF425BBE5}, 2.
    /// C'est la même clé que dans le script PowerShell. Elle n'est pas exposée
    /// par le crate `windows`, donc on la déclare nous-mêmes.
    const DEVPKEY_BLUETOOTH_BATTERY: DEVPROPKEY = DEVPROPKEY {
        fmtid: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5),
        pid: 2,
    };

    /// Ferme automatiquement la liste de périphériques quand elle sort du scope
    /// (même en cas de `return` anticipé). C'est le principe « RAII » de Rust :
    /// le trait `Drop` joue le rôle d'un `finally`.
    struct DeviceList(HDEVINFO);

    impl Drop for DeviceList {
        fn drop(&mut self) {
            unsafe {
                let _ = SetupDiDestroyDeviceInfoList(self.0);
            }
        }
    }

    pub fn scan() -> Vec<ScannedDevice> {
        // 1. Tous les périphériques présents, toutes classes confondues.
        let list = match unsafe {
            SetupDiGetClassDevsW(None, None, None, DIGCF_ALLCLASSES | DIGCF_PRESENT)
        } {
            Ok(handle) => DeviceList(handle),
            Err(_) => return Vec::new(),
        };

        let mut found = Vec::new();
        // Un casque apparaît souvent sous plusieurs « nœuds » Windows
        // (audio, mains libres…) avec la même batterie : on garde un seul nom.
        let mut seen_names = HashSet::new();

        // 2. On parcourt la liste jusqu'à ce que Windows dise qu'il n'y a plus rien.
        for index in 0.. {
            let mut info = SP_DEVINFO_DATA {
                cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            };
            if unsafe { SetupDiEnumDeviceInfo(list.0, index, &mut info) }.is_err() {
                break;
            }

            // 3. Pas de propriété batterie → pas un appareil qui nous intéresse.
            let Some(percent) = read_byte(&list, &info, &DEVPKEY_BLUETOOTH_BATTERY) else {
                continue;
            };
            let Some(name) = read_string(&list, &info, &DEVPKEY_NAME) else {
                continue;
            };
            if !seen_names.insert(name.clone()) {
                continue;
            }
            let instance_id = read_string(&list, &info, &DEVPKEY_Device_InstanceId)
                .unwrap_or_else(|| name.clone());

            let kind = DeviceKind::guess_from_name(&name);
            found.push(ScannedDevice {
                device: Device {
                    id: format!("bluetooth:{instance_id}"),
                    name,
                    percent: percent.min(100),
                    source: "bluetooth",
                    kind,
                    // Windows ne publie pas l'état de charge des appareils Bluetooth.
                    charging: None,
                },
                connected: is_connected(info.DevInst),
            });
        }
        found
    }

    /// Lit une propriété brute. Renvoie son type et ses octets.
    fn read_property(
        list: &DeviceList,
        info: &SP_DEVINFO_DATA,
        key: &DEVPROPKEY,
    ) -> Option<(DEVPROPTYPE, Vec<u8>)> {
        let mut prop_type = DEVPROPTYPE::default();
        let mut size = 0u32;
        // Premier appel sans tampon : Windows répond « tampon trop petit »
        // mais nous donne la taille nécessaire dans `size`.
        let _ = unsafe {
            SetupDiGetDevicePropertyW(list.0, info, key, &mut prop_type, None, Some(&mut size), 0)
        };
        if size == 0 {
            return None; // la propriété n'existe pas pour ce périphérique
        }
        // Second appel avec un tampon de la bonne taille.
        let mut buffer = vec![0u8; size as usize];
        unsafe {
            SetupDiGetDevicePropertyW(
                list.0,
                info,
                key,
                &mut prop_type,
                Some(&mut buffer),
                None,
                0,
            )
        }
        .ok()?;
        Some((prop_type, buffer))
    }

    /// Lit une propriété de type octet (la batterie est un `u8` de 0 à 100).
    fn read_byte(list: &DeviceList, info: &SP_DEVINFO_DATA, key: &DEVPROPKEY) -> Option<u8> {
        match read_property(list, info, key)? {
            (t, bytes) if t == DEVPROP_TYPE_BYTE && !bytes.is_empty() => Some(bytes[0]),
            _ => None,
        }
    }

    /// Lit une propriété texte. Windows renvoie de l'UTF-16 terminé par un zéro.
    fn read_string(list: &DeviceList, info: &SP_DEVINFO_DATA, key: &DEVPROPKEY) -> Option<String> {
        let (t, bytes) = read_property(list, info, key)?;
        if t != DEVPROP_TYPE_STRING {
            return None;
        }
        let utf16: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .take_while(|&c| c != 0)
            .collect();
        let text = String::from_utf16_lossy(&utf16).trim().to_string();
        (!text.is_empty()).then_some(text)
    }

    /// Un appareil appairé mais éteint reste « présent » pour Windows, avec le
    /// drapeau `DN_DEVICE_DISCONNECTED`. On s'en sert pour savoir s'il est connecté.
    fn is_connected(dev_inst: u32) -> bool {
        let mut status = CM_DEVNODE_STATUS_FLAGS::default();
        let mut problem = CM_PROB::default();
        let result = unsafe { CM_Get_DevNode_Status(&mut status, &mut problem, dev_inst, 0) };
        if result != CR_SUCCESS {
            // Dans le doute, on considère l'appareil connecté plutôt que de le cacher.
            return true;
        }
        (status & DN_DEVICE_DISCONNECTED).0 == 0
    }
}
