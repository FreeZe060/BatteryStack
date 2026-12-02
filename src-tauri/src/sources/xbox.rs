//! Source Xbox : batterie des manettes Xbox (et compatibles), qu'elles soient
//! reliées par l'adaptateur sans fil Xbox, en Bluetooth ou par câble.
//!
//! Ces manettes ne passent pas toujours par le HID : avec l'adaptateur sans
//! fil, Windows les gère avec son propre pilote. On passe donc par l'API
//! Windows des manettes, `Windows.Gaming.Input`, qui donne pour chacune un
//! « rapport de batterie » : capacité restante et capacité pleine en mWh,
//! et état (en charge, en décharge…). Pas de processus externe : c'est un
//! appel direct à Windows, comme la source Bluetooth.
//!
//! Particularité de cette API : Windows découvre les manettes en arrière-plan
//! après le premier appel. La toute première lecture peut donc ne rien
//! trouver ; la manette apparaît à la lecture suivante.
//!
//! Non vérifié sur du vrai matériel.

use super::{BatterySource, Device};

/// État de la batterie tel que Windows le décrit (`BatteryStatus`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerState {
    /// Pas de batterie : manette filaire, ou piles retirées.
    NotPresent,
    Discharging,
    /// Branchée mais ni en charge ni en décharge (souvent : pleine).
    Idle,
    Charging,
}

/// Pourcentage et état de charge à partir du rapport de batterie.
/// `None` si la manette n'a pas de batterie ou si les capacités manquent.
pub fn battery_from_report(
    remaining_mwh: Option<i32>,
    full_mwh: Option<i32>,
    state: PowerState,
) -> Option<(u8, bool)> {
    if state == PowerState::NotPresent {
        return None;
    }
    let (remaining, full) = (remaining_mwh?, full_mwh?);
    if full <= 0 || remaining < 0 {
        return None;
    }
    // Calcul en i64 pour éviter tout débordement, arrondi au plus proche.
    let percent = (i64::from(remaining) * 100 + i64::from(full) / 2) / i64::from(full);
    let charging = matches!(state, PowerState::Charging | PowerState::Idle);
    Some((percent.clamp(0, 100) as u8, charging))
}

/// Identifiant stable à partir de l'identifiant Windows de la manette
/// (une longue chaîne propre à ce PC). On le raccourcit en une empreinte
/// pour garder des identifiants lisibles dans `settings.json`.
pub fn device_id(windows_id: &str) -> String {
    // Empreinte FNV-1a 64 bits : simple, stable d'une version à l'autre
    // (contrairement au hachage de la bibliothèque standard).
    let hash = windows_id
        .to_lowercase()
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
        });
    format!("xbox:{hash:016x}")
}

#[derive(Default)]
pub struct XboxSource {
    #[cfg(windows)]
    winrt_ready: bool,
}

impl XboxSource {
    pub fn new() -> Self {
        Self::default()
    }
}

impl BatterySource for XboxSource {
    fn name(&self) -> &'static str {
        "xbox"
    }

    fn read(&mut self) -> Vec<Device> {
        #[cfg(windows)]
        {
            if !self.winrt_ready {
                win::init_thread();
                self.winrt_ready = true;
            }
            win::read().unwrap_or_default()
        }
        #[cfg(not(windows))]
        {
            Vec::new()
        }
    }
}

/// Tout l'accès à Windows.
#[cfg(windows)]
mod win {
    use super::{battery_from_report, device_id, PowerState};
    use crate::sources::{Device, DeviceKind};
    use windows::Gaming::Input::{Gamepad, RawGameController};
    use windows::System::Power::BatteryStatus;
    use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

    /// Prépare le thread de lecture aux API WinRT. À faire une fois par
    /// thread ; une erreur (thread déjà initialisé) est sans conséquence.
    pub fn init_thread() {
        // `unsafe` : fonction Win32 brute. Elle n'a pas de précondition
        // particulière, mais Rust ne peut pas le vérifier lui-même.
        let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
    }

    /// `?` sur un `windows::core::Result` : la moindre erreur Windows fait
    /// renvoyer `Err`, que l'appelant transforme en liste vide.
    pub fn read() -> windows::core::Result<Vec<Device>> {
        let mut devices = Vec::new();
        for pad in Gamepad::Gamepads()? {
            let Ok(report) = pad.TryGetBatteryReport() else {
                continue;
            };
            let state = match report.Status()? {
                BatteryStatus::Discharging => PowerState::Discharging,
                BatteryStatus::Idle => PowerState::Idle,
                BatteryStatus::Charging => PowerState::Charging,
                _ => PowerState::NotPresent,
            };
            // Les capacités sont des valeurs « optionnelles » WinRT
            // (`IReference<i32>`) : `.ok()` transforme l'absence en `None`.
            let remaining = report
                .RemainingCapacityInMilliwattHours()
                .and_then(|r| r.Value())
                .ok();
            let full = report
                .FullChargeCapacityInMilliwattHours()
                .and_then(|r| r.Value())
                .ok();
            let Some((percent, charging)) = battery_from_report(remaining, full, state) else {
                continue;
            };

            let raw = RawGameController::FromGameController(&pad)?;
            let name = raw
                .DisplayName()
                .map(|n| n.to_string())
                .ok()
                .filter(|n| !n.trim().is_empty())
                .unwrap_or_else(|| "Manette Xbox".to_string());
            let id = device_id(&raw.NonRoamableId()?.to_string());
            if devices.iter().any(|d: &Device| d.id == id) {
                continue;
            }
            devices.push(Device {
                id,
                name,
                percent,
                source: "xbox",
                kind: DeviceKind::Controller,
                charging: Some(charging),
            });
        }
        Ok(devices)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pourcentage_depuis_les_capacites() {
        assert_eq!(
            battery_from_report(Some(1500), Some(2000), PowerState::Discharging),
            Some((75, false))
        );
        assert_eq!(
            battery_from_report(Some(1999), Some(2000), PowerState::Charging),
            Some((100, true))
        );
        // Branchée et pleine : Windows dit « inactive ».
        assert_eq!(
            battery_from_report(Some(2000), Some(2000), PowerState::Idle),
            Some((100, true))
        );
        // Capacité restante au-dessus de la pleine (batterie neuve) : bornée.
        assert_eq!(
            battery_from_report(Some(2100), Some(2000), PowerState::Discharging),
            Some((100, false))
        );
    }

    #[test]
    fn pas_de_batterie() {
        assert_eq!(
            battery_from_report(Some(0), Some(0), PowerState::NotPresent),
            None
        );
        assert_eq!(
            battery_from_report(None, Some(2000), PowerState::Discharging),
            None
        );
        assert_eq!(
            battery_from_report(Some(100), Some(0), PowerState::Discharging),
            None
        );
    }

    #[test]
    fn identifiant_stable_et_court() {
        let a = device_id("{wgi/nrid/]Zj4-k]-RX^\\Tc_-..h0[ix\\-*]G#}");
        assert_eq!(a, device_id("{WGI/NRID/]ZJ4-K]-RX^\\TC_-..H0[IX\\-*]G#}"));
        assert!(a.starts_with("xbox:"));
        assert_eq!(a.len(), "xbox:".len() + 16);
        assert_ne!(a, device_id("autre manette"));
        // Valeur figée : l'empreinte ne doit pas changer d'une version à l'autre
        // (sinon les réglages de la manette seraient perdus).
        assert_eq!(device_id(""), "xbox:cbf29ce484222325");
    }
}
