//! Bande du Wi-Fi du PC.
//!
//! Les dongles 2,4 GHz (souris, casques) et le Bluetooth partagent la bande
//! des 2,4 GHz avec le Wi-Fi « 2,4 GHz ». Un PC connecté en 2,4 GHz émet
//! donc juste à côté de son dongle : c'est la cause de décrochages la plus
//! courante après la distance.
//!
//! On lit le canal de la connexion Wi-Fi avec l'API Native Wifi de Windows
//! (`WlanQueryInterface`, code `wlan_intf_opcode_channel_number`). Depuis
//! Windows 11 24H2, certaines fonctions Wi-Fi demandent l'accès à la
//! localisation ; celle-ci n'en fait pas partie : aucune invite n'apparaît.

use serde::Serialize;

/// Bande d'une connexion Wi-Fi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Band {
    Ghz24,
    Ghz5,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Wifi {
    pub channel: u32,
    pub band: Band,
}

/// Bande d'après le numéro de canal : 1 à 14 en 2,4 GHz, 32 à 177 en 5 GHz.
/// Le Wi-Fi 6E (6 GHz) réutilise des numéros à partir de 1 ; Windows ne
/// donne pas la fréquence sans l'accès à la localisation. Les routeurs 6E
/// gardent presque toujours une bande 5 GHz et la plupart des PC s'y
/// connectent : le cas reste rare, on l'accepte.
pub fn band_of(channel: u32) -> Band {
    match channel {
        1..=14 => Band::Ghz24,
        32..=177 => Band::Ghz5,
        _ => Band::Unknown,
    }
}

/// Le Wi-Fi connecté du PC, ou `None` (pas de Wi-Fi, câble Ethernet,
/// service Wi-Fi arrêté).
#[cfg(windows)]
pub fn current() -> Option<Wifi> {
    use std::ffi::c_void;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::NetworkManagement::WiFi::{
        wlan_interface_state_connected, wlan_intf_opcode_channel_number, WlanCloseHandle,
        WlanEnumInterfaces, WlanFreeMemory, WlanOpenHandle, WlanQueryInterface,
        WLAN_INTERFACE_INFO_LIST,
    };

    // SAFETY : chaque pointeur renvoyé par l'API est libéré avec
    // `WlanFreeMemory`, et le handle avec `WlanCloseHandle`, sur tous les
    // chemins ; les tableaux sont lus dans la limite de `dwNumberOfItems`.
    unsafe {
        let mut version = 0u32;
        let mut client = HANDLE::default();
        if WlanOpenHandle(2, None, &mut version, &mut client) != 0 {
            return None;
        }
        let mut list: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        let mut found = None;
        if WlanEnumInterfaces(client, None, &mut list) == 0 && !list.is_null() {
            let count = (*list).dwNumberOfItems as usize;
            let first = (*list).InterfaceInfo.as_ptr();
            for i in 0..count {
                let info = &*first.add(i);
                if info.isState != wlan_interface_state_connected {
                    continue;
                }
                let mut size = 0u32;
                let mut data: *mut c_void = std::ptr::null_mut();
                let status = WlanQueryInterface(
                    client,
                    &info.InterfaceGuid,
                    wlan_intf_opcode_channel_number,
                    None,
                    &mut size,
                    &mut data,
                    None,
                );
                if status == 0 && !data.is_null() {
                    if size as usize >= std::mem::size_of::<u32>() {
                        let channel = *(data as *const u32);
                        found = Some(Wifi {
                            channel,
                            band: band_of(channel),
                        });
                    }
                    WlanFreeMemory(data);
                }
                if found.is_some() {
                    break;
                }
            }
            WlanFreeMemory(list as *const c_void);
        }
        WlanCloseHandle(client, None);
        found
    }
}

#[cfg(not(windows))]
pub fn current() -> Option<Wifi> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bande_d_apres_le_canal() {
        assert_eq!(band_of(1), Band::Ghz24);
        assert_eq!(band_of(6), Band::Ghz24);
        assert_eq!(band_of(13), Band::Ghz24);
        assert_eq!(band_of(36), Band::Ghz5);
        assert_eq!(band_of(149), Band::Ghz5);
        assert_eq!(band_of(0), Band::Unknown);
        assert_eq!(band_of(233), Band::Unknown);
    }
}
