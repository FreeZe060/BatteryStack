//! Les protocoles des casques sans fil SteelSeries Arctis.
//!
//! Tous fonctionnent pareil : on écrit au dongle une requête de deux
//! octets (complétée par des zéros), et le dongle répond par un rapport
//! où l'on trouve l'état de la liaison, le niveau de batterie et parfois
//! l'état de charge. Ce qui change d'une génération à l'autre : la requête,
//! la position des octets et l'échelle du niveau (pourcentage, 0 à 4, 0 à 8…).
//!
//! Faits de protocole tirés de la documentation publique du projet
//! HeadsetControl, code réécrit. Les positions sont celles du rapport tel
//! que `hidapi` le rend (sans l'octet d'identifiant quand il vaut 0).
//! Rien ici ne touche au matériel : tout est testable sans casque.

/// Les familles de protocole. Chaque modèle de [`super::MODELS`] en a une.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protocol {
    /// Arctis 7 (2017 et 2019) : requête `06 18`, pourcentage à l'octet 2,
    /// pas d'état de liaison ni de charge.
    Arctis7,
    /// Arctis 1 Wireless, 7X, 7P : requête `06 12`, liaison à l'octet 2
    /// (`0x01` = casque éteint), pourcentage à l'octet 3.
    Arctis1,
    /// Arctis 9 : requête `00 20`, niveau brut à l'octet 3 entre `0x64` et
    /// `0x9A`, charge à l'octet 4 (`0x01`).
    Arctis9,
    /// Arctis 7+ : requête `00 B0`, liaison à l'octet 1 (`0x01` = éteint),
    /// niveau de 0 à 4 à l'octet 2, charge à l'octet 3 (`0x01`).
    Arctis7Plus,
    /// Arctis Nova 7 (premier firmware) : requête `00 B0`, niveau de 0 à 4
    /// à l'octet 2, état à l'octet 3 (`0x00` éteint, `0x01`/`0x02` en charge).
    Nova7Steps,
    /// Arctis Nova 7 (firmware de 2026, Gen 2, 7X v2…) : comme
    /// [`Protocol::Nova7Steps`], mais le niveau est déjà un pourcentage.
    Nova7Percent,
    /// Arctis Nova 5 : requête `00 B0`, liaison à l'octet 1 (`0x02` = éteint),
    /// pourcentage à l'octet 3, charge à l'octet 4 (`0x01`).
    Nova5,
    /// Arctis Nova Pro Wireless (base) : requête `06 B0`, niveau de 0 à 8
    /// à l'octet 6, état à l'octet 15 (`0x01` éteint, `0x02` en charge).
    NovaProWireless,
}

/// Taille de la requête écrite (les octets après les deux premiers sont à 0).
/// `hidapi` l'ajuste ensuite à la taille attendue par le dongle.
pub const REQUEST_LEN: usize = 31;

/// Ce que dit une réponse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Le dongle répond mais le casque est éteint ou hors de portée.
    Offline,
    Battery {
        /// 0 à 100.
        percent: u8,
        /// `None` quand le protocole ne donne pas l'état de charge.
        charging: Option<bool>,
    },
    /// Réponse trop courte ou incohérente.
    Invalid,
}

impl Protocol {
    /// Les deux premiers octets de la requête.
    fn command(self) -> [u8; 2] {
        match self {
            Protocol::Arctis7 => [0x06, 0x18],
            Protocol::Arctis1 => [0x06, 0x12],
            Protocol::Arctis9 => [0x00, 0x20],
            Protocol::Arctis7Plus
            | Protocol::Nova7Steps
            | Protocol::Nova7Percent
            | Protocol::Nova5 => [0x00, 0xb0],
            Protocol::NovaProWireless => [0x06, 0xb0],
        }
    }

    /// La requête à écrire au dongle.
    pub fn request(self) -> [u8; REQUEST_LEN] {
        let mut report = [0u8; REQUEST_LEN];
        report[..2].copy_from_slice(&self.command());
        report
    }

    /// Lit la réponse du dongle.
    pub fn parse(self, reply: &[u8]) -> Status {
        // `get(i)` renvoie `None` au lieu de paniquer si la réponse est trop courte.
        let byte = |i: usize| reply.get(i).copied();
        let parsed = match self {
            Protocol::Arctis7 => byte(2).map(|level| battery(level, None)),
            Protocol::Arctis1 => byte(2).zip(byte(3)).map(|(link, level)| {
                if link == 0x01 {
                    Status::Offline
                } else {
                    battery(level, None)
                }
            }),
            Protocol::Arctis9 => byte(3).zip(byte(4)).map(|(raw, charge)| {
                battery(
                    scale(raw.saturating_sub(0x64), 0x9a - 0x64),
                    Some(charge == 0x01),
                )
            }),
            Protocol::Arctis7Plus => match (byte(1), byte(2), byte(3)) {
                (Some(0x01), _, _) => Some(Status::Offline),
                (Some(_), Some(level), Some(charge)) => {
                    Some(battery(scale(level, 4), Some(charge == 0x01)))
                }
                _ => None,
            },
            Protocol::Nova7Steps | Protocol::Nova7Percent => {
                byte(2).zip(byte(3)).map(|(level, state)| {
                    if state == 0x00 {
                        return Status::Offline;
                    }
                    let percent = if self == Protocol::Nova7Steps {
                        scale(level, 4)
                    } else {
                        level
                    };
                    battery(percent, Some(matches!(state, 0x01 | 0x02)))
                })
            }
            Protocol::Nova5 => match (byte(1), byte(3), byte(4)) {
                (Some(0x02), _, _) => Some(Status::Offline),
                (Some(_), Some(level), Some(charge)) => Some(battery(level, Some(charge == 0x01))),
                _ => None,
            },
            Protocol::NovaProWireless => match (byte(6), byte(15)) {
                (_, Some(0x01)) => Some(Status::Offline),
                (Some(level), Some(state)) => Some(battery(scale(level, 8), Some(state == 0x02))),
                _ => None,
            },
        };
        parsed.unwrap_or(Status::Invalid)
    }
}

/// Construit un [`Status::Battery`] en bornant le pourcentage à 100.
fn battery(percent: u8, charging: Option<bool>) -> Status {
    Status::Battery {
        percent: percent.min(100),
        charging,
    }
}

/// Ramène un niveau entre 0 et `max` sur 0-100, arrondi au plus proche
/// (niveau 3 sur 4 → 75 %, 5 sur 8 → 63 %).
fn scale(level: u8, max: u8) -> u8 {
    let level = u16::from(level.min(max));
    let max = u16::from(max);
    ((level * 100 + max / 2) / max) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(percent: u8, charging: Option<bool>) -> Status {
        Status::Battery { percent, charging }
    }

    #[test]
    fn requetes() {
        assert_eq!(&Protocol::Arctis7.request()[..3], &[0x06, 0x18, 0x00]);
        assert_eq!(&Protocol::Arctis1.request()[..2], &[0x06, 0x12]);
        assert_eq!(&Protocol::Arctis9.request()[..2], &[0x00, 0x20]);
        assert_eq!(&Protocol::Nova7Steps.request()[..2], &[0x00, 0xb0]);
        assert_eq!(&Protocol::NovaProWireless.request()[..2], &[0x06, 0xb0]);
        assert!(Protocol::Nova5.request()[2..].iter().all(|&b| b == 0));
    }

    #[test]
    fn arctis_7() {
        assert_eq!(
            Protocol::Arctis7.parse(&[0x06, 0x18, 80, 0, 0, 0, 0, 0]),
            ok(80, None)
        );
        assert_eq!(Protocol::Arctis7.parse(&[0x06]), Status::Invalid);
    }

    #[test]
    fn arctis_1_7x_7p() {
        assert_eq!(
            Protocol::Arctis1.parse(&[0x06, 0x12, 0x03, 64]),
            ok(64, None)
        );
        assert_eq!(
            Protocol::Arctis1.parse(&[0x06, 0x12, 0x01, 0]),
            Status::Offline
        );
    }

    #[test]
    fn arctis_9() {
        // 0x9A = plein, 0x64 = vide, à mi-chemin ≈ 50 %.
        assert_eq!(
            Protocol::Arctis9.parse(&[0, 0, 0, 0x9a, 0x00]),
            ok(100, Some(false))
        );
        assert_eq!(
            Protocol::Arctis9.parse(&[0, 0, 0, 0x64, 0x01]),
            ok(0, Some(true))
        );
        assert_eq!(
            Protocol::Arctis9.parse(&[0, 0, 0, 0x7f, 0x00]),
            ok(50, Some(false))
        );
        // Valeur sous le minimum : 0 %, pas de débordement.
        assert_eq!(
            Protocol::Arctis9.parse(&[0, 0, 0, 0x10, 0x00]),
            ok(0, Some(false))
        );
    }

    #[test]
    fn arctis_7_plus() {
        assert_eq!(
            Protocol::Arctis7Plus.parse(&[0xb0, 0x03, 3, 0x00]),
            ok(75, Some(false))
        );
        assert_eq!(
            Protocol::Arctis7Plus.parse(&[0xb0, 0x03, 4, 0x01]),
            ok(100, Some(true))
        );
        assert_eq!(
            Protocol::Arctis7Plus.parse(&[0xb0, 0x01, 0, 0]),
            Status::Offline
        );
    }

    #[test]
    fn nova_7() {
        // Premier firmware : niveau 2 sur 4.
        assert_eq!(
            Protocol::Nova7Steps.parse(&[0xb0, 0x00, 2, 0x03]),
            ok(50, Some(false))
        );
        // Nouveau firmware : 87 % en charge.
        assert_eq!(
            Protocol::Nova7Percent.parse(&[0xb0, 0x00, 87, 0x01]),
            ok(87, Some(true))
        );
        assert_eq!(
            Protocol::Nova7Percent.parse(&[0xb0, 0x00, 87, 0x00]),
            Status::Offline
        );
    }

    #[test]
    fn nova_5() {
        assert_eq!(
            Protocol::Nova5.parse(&[0xb0, 0x03, 0, 42, 0x00]),
            ok(42, Some(false))
        );
        assert_eq!(
            Protocol::Nova5.parse(&[0xb0, 0x02, 0, 0, 0]),
            Status::Offline
        );
    }

    #[test]
    fn nova_pro_wireless() {
        let mut reply = [0u8; 64];
        reply[6] = 5;
        reply[15] = 0x08; // casque allumé
        assert_eq!(Protocol::NovaProWireless.parse(&reply), ok(63, Some(false)));
        reply[15] = 0x02; // en charge par câble
        assert_eq!(Protocol::NovaProWireless.parse(&reply), ok(63, Some(true)));
        reply[15] = 0x01;
        assert_eq!(Protocol::NovaProWireless.parse(&reply), Status::Offline);
        assert_eq!(
            Protocol::NovaProWireless.parse(&reply[..10]),
            Status::Invalid
        );
    }
}
