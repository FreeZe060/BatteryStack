//! Les deux protocoles des casques sans fil Corsair.
//!
//! - **Ancien protocole** (Void, Void Pro, Void Elite, HS70…) : on écrit le
//!   rapport `C9 64` et le dongle répond par 5 octets.
//! - **Protocole « Bragi »** (Void Wireless v2, Virtuoso Max, HS80 Max) : des
//!   messages de 64 octets adressés soit au récepteur, soit au casque. On lit
//!   la « propriété » batterie (`0x0F`), un nombre entre 1 et 1000.
//!
//! Faits de protocole tirés de la documentation publique du projet
//! HeadsetControl, code réécrit. Rien ici ne touche au matériel : tout est
//! testable sans casque.

// ---------------------------------------------------------------------------
// Ancien protocole
// ---------------------------------------------------------------------------

/// Requête batterie de l'ancien protocole (identifiant de rapport `0xC9`).
pub const LEGACY_REQUEST: [u8; 2] = [0xc9, 0x64];
/// Taille de la réponse.
pub const LEGACY_REPLY_LEN: usize = 5;

/// Ce que dit une réponse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Le dongle répond mais le casque est éteint ou hors de portée.
    Offline,
    Battery {
        percent: u8,
        /// `None` quand le protocole ne donne pas l'état de charge.
        charging: Option<bool>,
    },
    Invalid,
}

/// Lit la réponse à [`LEGACY_REQUEST`] :
///
/// | octet | contenu                                                     |
/// |-------|-------------------------------------------------------------|
/// | 0     | `0x64` (identifiant du rapport de réponse)                  |
/// | 2     | niveau 0-100 ; le bit 7 indique le micro relevé, à ignorer  |
/// | 4     | état : 0 déconnecté, 1 normal, 2 faible, 4 ou 5 en charge   |
pub fn parse_legacy(reply: &[u8]) -> Status {
    let [0x64, _, level, _, state, ..] = reply else {
        return Status::Invalid;
    };
    let percent = (level & 0x7f).min(100);
    match state {
        0 => Status::Offline,
        1 | 2 => Status::Battery {
            percent,
            charging: Some(false),
        },
        4 | 5 => Status::Battery {
            percent,
            charging: Some(true),
        },
        _ => Status::Invalid,
    }
}

// ---------------------------------------------------------------------------
// Protocole Bragi
// ---------------------------------------------------------------------------

/// Taille d'un message écrit, identifiant de rapport (0) compris.
pub const BRAGI_WRITE_LEN: usize = 65;
/// Taille d'une réponse.
pub const BRAGI_READ_LEN: usize = 64;

/// Destinataire d'un message Bragi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Endpoint {
    Receiver,
    Headset,
}

impl Endpoint {
    fn code(self) -> u8 {
        match self {
            Endpoint::Receiver => 0x08,
            Endpoint::Headset => 0x09,
        }
    }
}

/// Propriétés lues par BatteryStack.
pub mod property {
    /// Niveau de batterie, de 1 à 1000.
    pub const BATTERY: u8 = 0x0f;
    /// « Battement de cœur » : signale au casque qu'un logiciel l'écoute.
    pub const HEARTBEAT: u8 = 0x12;
    /// Version du micrologiciel : première question attendue par le récepteur.
    pub const FIRMWARE: u8 = 0x13;
}

/// Message « lis la propriété `property` de `endpoint` ».
///
/// Le premier octet est l'identifiant de rapport HID (0), puis `02`,
/// le destinataire, `02` (lecture) et la propriété.
pub fn bragi_get(endpoint: Endpoint, property: u8) -> [u8; BRAGI_WRITE_LEN] {
    let mut message = [0u8; BRAGI_WRITE_LEN];
    message[1] = 0x02;
    message[2] = endpoint.code();
    message[3] = 0x02;
    message[4] = property;
    message
}

/// Niveau de batterie dans une réponse à [`property::BATTERY`] : octets 4 et
/// 5, poids faible d'abord, de 1 à 1000. Le récepteur glisse parfois une
/// autre valeur (l'identifiant du casque appairé) : hors de cette plage, on
/// considère la réponse comme illisible.
pub fn parse_bragi_battery(reply: &[u8]) -> Option<u8> {
    let [_, _, _, _, lo, hi, ..] = reply else {
        return None;
    };
    let raw = u16::from_le_bytes([*lo, *hi]);
    // Arrondi au pourcentage le plus proche : 1000 → 100, 875 → 88.
    (1..=1000).contains(&raw).then(|| ((raw + 5) / 10) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ancien_protocole() {
        assert_eq!(
            parse_legacy(&[0x64, 0x00, 75, 0xb1, 0x01]),
            Status::Battery {
                percent: 75,
                charging: Some(false)
            }
        );
        // Micro relevé (bit 7) et batterie faible.
        assert_eq!(
            parse_legacy(&[0x64, 0x00, 0x80 | 12, 0xb1, 0x02]),
            Status::Battery {
                percent: 12,
                charging: Some(false)
            }
        );
        // En charge.
        assert_eq!(
            parse_legacy(&[0x64, 0x00, 90, 0xb1, 0x05]),
            Status::Battery {
                percent: 90,
                charging: Some(true)
            }
        );
        assert_eq!(parse_legacy(&[0x64, 0x00, 0, 0xb1, 0x00]), Status::Offline);
        // Autre rapport, ou réponse tronquée.
        assert_eq!(parse_legacy(&[0x65, 0x00, 50, 0xb1, 0x01]), Status::Invalid);
        assert_eq!(parse_legacy(&[0x64, 0x00]), Status::Invalid);
    }

    #[test]
    fn messages_bragi() {
        let m = bragi_get(Endpoint::Headset, property::BATTERY);
        assert_eq!(&m[..6], &[0x00, 0x02, 0x09, 0x02, 0x0f, 0x00]);
        assert_eq!(m.len(), 65);
        let m = bragi_get(Endpoint::Receiver, property::FIRMWARE);
        assert_eq!(&m[..5], &[0x00, 0x02, 0x08, 0x02, 0x13]);
    }

    #[test]
    fn batterie_bragi() {
        // 0x036B = 875 → 88 %.
        assert_eq!(
            parse_bragi_battery(&[0x02, 0x00, 0x00, 0x00, 0x6b, 0x03]),
            Some(88)
        );
        // 0x03E8 = 1000 → 100 %.
        assert_eq!(
            parse_bragi_battery(&[0x02, 0x00, 0x00, 0x00, 0xe8, 0x03]),
            Some(100)
        );
        // Valeurs hors plage (identifiant du casque glissé par le récepteur).
        assert_eq!(
            parse_bragi_battery(&[0x02, 0x00, 0x00, 0x00, 0x00, 0x00]),
            None
        );
        assert_eq!(
            parse_bragi_battery(&[0x02, 0x00, 0x00, 0x00, 0x34, 0x12]),
            None
        );
        assert_eq!(parse_bragi_battery(&[0x02, 0x00]), None);
    }
}
