//! Lecture de la batterie dans les rapports des manettes PlayStation
//! (DualShock 4 et DualSense).
//!
//! Ces manettes envoient en continu (des centaines de fois par seconde) un
//! « rapport d'entrée » avec les sticks, les boutons… et un octet d'état
//! qui contient la batterie. Il suffit donc de lire un rapport : aucune
//! requête à envoyer.
//!
//! Faits tirés de la documentation publique des manettes (pilote
//! `hid-playstation` du noyau Linux, wiki PSDevWiki) ; code réécrit.
//!
//! | manette    | liaison   | rapport | position de l'octet d'état |
//! |------------|-----------|---------|----------------------------|
//! | DualShock 4| USB       | `0x01`  | 30                         |
//! | DualShock 4| Bluetooth | `0x11`  | 32                         |
//! | DualSense  | USB       | `0x01`  | 53                         |
//! | DualSense  | Bluetooth | `0x31`  | 54                         |
//!
//! Les positions comptent l'identifiant du rapport (octet 0).
//!
//! En Bluetooth, la manette commence par un rapport `0x01` réduit, sans
//! batterie. Elle ne passe au rapport complet que si un logiciel le lui
//! demande (Steam, DS4Windows, un jeu…). BatteryStack ne le demande pas
//! lui-même : ce changement fait perdre la manette aux jeux qui lisent le
//! rapport réduit. Voir [`Reading::Unavailable`].

/// Les deux familles de manettes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    DualShock4,
    DualSense,
}

/// Résultat de la lecture d'un rapport.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reading {
    Battery {
        /// 0 à 100, par paliers de 10.
        percent: u8,
        charging: bool,
    },
    /// Rapport réduit (Bluetooth) ou autre rapport : pas de batterie dedans.
    Unavailable,
    /// La manette signale une erreur de batterie (température, tension…).
    Error,
}

/// Lit la batterie dans un rapport d'entrée, s'il en contient une.
pub fn parse_report(family: Family, report: &[u8]) -> Reading {
    // (identifiant du rapport, position de l'octet d'état)
    let layouts: &[(u8, usize)] = match family {
        Family::DualShock4 => &[(0x01, 30), (0x11, 32)],
        Family::DualSense => &[(0x01, 53), (0x31, 54)],
    };
    let Some(&first) = report.first() else {
        return Reading::Unavailable;
    };
    // Le rapport réduit du Bluetooth porte aussi l'identifiant 0x01 mais
    // fait une dizaine d'octets : `get()` renvoie alors `None`.
    let status = layouts
        .iter()
        .find(|(id, _)| *id == first)
        .and_then(|&(_, offset)| report.get(offset).copied());
    match (family, status) {
        (_, None) => Reading::Unavailable,
        (Family::DualShock4, Some(byte)) => parse_ds4_status(byte),
        (Family::DualSense, Some(byte)) => parse_dualsense_status(byte),
    }
}

/// Octet d'état de la DualShock 4 : niveau de 0 à 10 dans les 4 bits bas,
/// bit 4 = câble branché. Câble branché : niveau 11 = chargée.
fn parse_ds4_status(byte: u8) -> Reading {
    let level = byte & 0x0f;
    let cable = byte & 0x10 != 0;
    match (cable, level) {
        (true, 0..=10) => Reading::Battery {
            percent: level_to_percent(level),
            charging: true,
        },
        // Chargée et toujours branchée.
        (true, 11) => Reading::Battery {
            percent: 100,
            charging: true,
        },
        (true, _) => Reading::Error,
        (false, _) => Reading::Battery {
            percent: level_to_percent(level),
            charging: false,
        },
    }
}

/// Octet d'état de la DualSense : niveau de 0 à 10 dans les 4 bits bas,
/// état de charge dans les 4 bits hauts (0 décharge, 1 en charge, 2 chargée,
/// au-delà des erreurs).
fn parse_dualsense_status(byte: u8) -> Reading {
    let level = byte & 0x0f;
    match byte >> 4 {
        0 => Reading::Battery {
            percent: level_to_percent(level),
            charging: false,
        },
        1 => Reading::Battery {
            percent: level_to_percent(level),
            charging: true,
        },
        2 => Reading::Battery {
            percent: 100,
            charging: true,
        },
        _ => Reading::Error,
    }
}

/// Niveau 0-10 → pourcentage. Le niveau 0 couvre 0 à 9 % : on affiche 5 %
/// (milieu du palier) pour ne pas montrer une manette allumée à 0 %.
fn level_to_percent(level: u8) -> u8 {
    (level * 10 + 5).min(100)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rapport de `len` octets, identifiant `id`, octet d'état `status` à `offset`.
    fn report(id: u8, len: usize, offset: usize, status: u8) -> Vec<u8> {
        let mut r = vec![0u8; len];
        r[0] = id;
        r[offset] = status;
        r
    }

    #[test]
    fn dualshock4_usb() {
        // Niveau 7 sur batterie → 75 %.
        let r = report(0x01, 64, 30, 0x07);
        assert_eq!(
            parse_report(Family::DualShock4, &r),
            Reading::Battery {
                percent: 75,
                charging: false
            }
        );
        // Câble branché, niveau 4 → en charge.
        let r = report(0x01, 64, 30, 0x14);
        assert_eq!(
            parse_report(Family::DualShock4, &r),
            Reading::Battery {
                percent: 45,
                charging: true
            }
        );
        // Câble branché, niveau 11 → chargée.
        let r = report(0x01, 64, 30, 0x1b);
        assert_eq!(
            parse_report(Family::DualShock4, &r),
            Reading::Battery {
                percent: 100,
                charging: true
            }
        );
        // Câble branché, niveau 14 → erreur.
        let r = report(0x01, 64, 30, 0x1e);
        assert_eq!(parse_report(Family::DualShock4, &r), Reading::Error);
    }

    #[test]
    fn dualshock4_bluetooth() {
        let r = report(0x11, 78, 32, 0x0a);
        assert_eq!(
            parse_report(Family::DualShock4, &r),
            Reading::Battery {
                percent: 100,
                charging: false
            }
        );
        // Rapport réduit : pas de batterie.
        assert_eq!(
            parse_report(
                Family::DualShock4,
                &[0x01, 0x80, 0x80, 0x80, 0x80, 0x08, 0, 0, 0, 0]
            ),
            Reading::Unavailable
        );
    }

    #[test]
    fn dualsense_usb() {
        // Niveau 3, en décharge.
        let r = report(0x01, 64, 53, 0x03);
        assert_eq!(
            parse_report(Family::DualSense, &r),
            Reading::Battery {
                percent: 35,
                charging: false
            }
        );
        // Niveau 6, en charge.
        let r = report(0x01, 64, 53, 0x16);
        assert_eq!(
            parse_report(Family::DualSense, &r),
            Reading::Battery {
                percent: 65,
                charging: true
            }
        );
        // Chargée.
        let r = report(0x01, 64, 53, 0x2a);
        assert_eq!(
            parse_report(Family::DualSense, &r),
            Reading::Battery {
                percent: 100,
                charging: true
            }
        );
        // Erreur de température (0xA).
        let r = report(0x01, 64, 53, 0xa5);
        assert_eq!(parse_report(Family::DualSense, &r), Reading::Error);
    }

    #[test]
    fn dualsense_bluetooth() {
        let r = report(0x31, 78, 54, 0x08);
        assert_eq!(
            parse_report(Family::DualSense, &r),
            Reading::Battery {
                percent: 85,
                charging: false
            }
        );
        // Rapport réduit 0x01 de 10 octets.
        assert_eq!(
            parse_report(
                Family::DualSense,
                &[0x01, 0x7f, 0x80, 0x80, 0x80, 0x08, 0, 0, 0, 0]
            ),
            Reading::Unavailable
        );
    }

    #[test]
    fn rapports_inconnus_ou_vides() {
        assert_eq!(parse_report(Family::DualSense, &[]), Reading::Unavailable);
        assert_eq!(
            parse_report(Family::DualSense, &report(0x05, 64, 53, 0x05)),
            Reading::Unavailable
        );
    }
}
