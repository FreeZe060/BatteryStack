//! Le protocole des périphériques Razer : des « feature reports » HID de 90 octets.
//!
//! Le principe, documenté publiquement par le projet OpenRazer :
//! on envoie au périphérique un rapport de 90 octets qui contient une
//! commande (une « classe » et un « identifiant »), puis on relit un rapport
//! de 90 octets qui contient la réponse.
//!
//! Disposition d'un rapport :
//!
//! | octet  | contenu                                                   |
//! |--------|-----------------------------------------------------------|
//! | 0      | statut (0 dans une requête, voir [`Status`] en réponse)   |
//! | 1      | identifiant de transaction (dépend du modèle)             |
//! | 2-3    | paquets restants (toujours 0 ici)                         |
//! | 4      | type de protocole (toujours 0)                            |
//! | 5      | taille des données utiles                                 |
//! | 6      | classe de commande                                        |
//! | 7      | identifiant de commande                                   |
//! | 8-87   | arguments (80 octets)                                     |
//! | 88     | somme de contrôle : XOR des octets 2 à 87                 |
//! | 89     | réservé (0)                                               |
//!
//! Ce fichier ne fait que fabriquer et lire des tableaux d'octets :
//! aucune dépendance à Windows ou au matériel, donc tout est testable.

/// Taille d'un rapport Razer (sans l'octet d'identifiant de rapport HID).
pub const REPORT_LEN: usize = 90;

const STATUS: usize = 0;
const TRANSACTION_ID: usize = 1;
const DATA_SIZE: usize = 5;
const COMMAND_CLASS: usize = 6;
const COMMAND_ID: usize = 7;
const ARGS: usize = 8;
const CRC: usize = 88;

/// Une commande Razer : classe, identifiant et taille des données attendues.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Command {
    pub class: u8,
    pub id: u8,
    pub data_size: u8,
}

/// « Donne-moi le niveau de batterie » (classe 0x07, commande 0x80).
/// La réponse contient le niveau sur 0-255 dans le 2e argument.
pub const GET_BATTERY: Command = Command {
    class: 0x07,
    id: 0x80,
    data_size: 0x02,
};

/// « Es-tu en charge ? » (classe 0x07, commande 0x84), décrite dans la
/// documentation d'OpenRazer. Le 2e argument de la réponse vaut 1 si la
/// souris est sur son câble ou sur son socle.
pub const GET_CHARGING: Command = Command {
    class: 0x07,
    id: 0x84,
    data_size: 0x02,
};

/// « Quelle est ta version de firmware ? » (classe 0x00, commande 0x81),
/// décrite dans la documentation d'OpenRazer. Les deux premiers arguments
/// de la réponse sont la version majeure et la mineure.
pub const GET_FIRMWARE: Command = Command {
    class: 0x00,
    id: 0x81,
    data_size: 0x02,
};

/// Version de firmware lisible (« v1.03 ») à partir de la réponse.
pub fn firmware_version(args: &[u8; 80]) -> Option<String> {
    (args[0] != 0 || args[1] != 0).then(|| format!("v{}.{:02}", args[0], args[1]))
}

/// Statut renvoyé dans l'octet 0 d'une réponse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Le périphérique n'a pas encore fini : il faut relire un peu plus tard.
    Busy,
    Success,
    /// Échec, délai dépassé, commande non supportée, ou valeur inconnue.
    /// Une souris sans fil endormie répond souvent ainsi.
    Error(u8),
}

impl From<u8> for Status {
    fn from(byte: u8) -> Self {
        match byte {
            0x01 => Status::Busy,
            0x02 => Status::Success,
            other => Status::Error(other),
        }
    }
}

/// « Quelle est ta sensibilité ? » (classe 0x04, commande 0x85), décrite
/// dans la documentation d'OpenRazer. Réponse : DPI horizontal sur les
/// arguments 1-2 et vertical sur 3-4, en gros-boutiste (octet fort d'abord).
pub const GET_DPI: Command = Command {
    class: 0x04,
    id: 0x85,
    data_size: 0x07,
};

/// « Prends cette sensibilité » (classe 0x04, commande 0x05). Arguments :
/// 0x01 (garder en mémoire dans la souris), DPI X, DPI Y, puis deux zéros.
pub const SET_DPI: Command = Command {
    class: 0x04,
    id: 0x05,
    data_size: 0x07,
};

/// DPI accepté par les souris Razer récentes (la Naga V3 Pro monte à 30 000).
pub const DPI_RANGE: std::ops::RangeInclusive<u16> = 100..=30_000;

/// Arguments de [`SET_DPI`] : même valeur en X et en Y.
pub fn dpi_args(dpi: u16) -> [u8; 7] {
    let dpi = dpi.clamp(*DPI_RANGE.start(), *DPI_RANGE.end());
    let [hi, lo] = dpi.to_be_bytes();
    [0x01, hi, lo, hi, lo, 0, 0]
}

/// Lit le DPI horizontal dans la réponse à [`GET_DPI`].
pub fn parse_dpi(args: &[u8; 80]) -> Option<u16> {
    let dpi = u16::from_be_bytes([args[1], args[2]]);
    DPI_RANGE.contains(&dpi).then_some(dpi)
}

/// Somme de contrôle d'un rapport : XOR des octets 2 à 87.
pub fn crc(report: &[u8; REPORT_LEN]) -> u8 {
    report[2..CRC].iter().fold(0, |acc, byte| acc ^ byte)
}

/// Fabrique le rapport de requête pour une commande.
pub fn build_request(transaction_id: u8, command: Command) -> [u8; REPORT_LEN] {
    build_request_with(transaction_id, command, &[])
}

/// Fabrique le rapport d'une commande qui prend des arguments (80 au plus).
pub fn build_request_with(transaction_id: u8, command: Command, args: &[u8]) -> [u8; REPORT_LEN] {
    let mut report = [0u8; REPORT_LEN];
    let n = args.len().min(80);
    report[ARGS..ARGS + n].copy_from_slice(&args[..n]);
    report[TRANSACTION_ID] = transaction_id;
    report[DATA_SIZE] = command.data_size;
    report[COMMAND_CLASS] = command.class;
    report[COMMAND_ID] = command.id;
    report[CRC] = crc(&report);
    report
}

/// Ce qu'on peut tirer d'une réponse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply {
    /// Réponse valide : les 80 octets d'arguments.
    Ok([u8; 80]),
    /// Le périphérique est occupé, il faut relire.
    Busy,
    /// Erreur renvoyée par le périphérique, ou réponse à une autre commande.
    Invalid,
}

/// Lit une réponse brute (90 octets) à la commande `command`.
pub fn parse_reply(report: &[u8], command: Command) -> Reply {
    if report.len() < REPORT_LEN {
        return Reply::Invalid;
    }
    match Status::from(report[STATUS]) {
        Status::Busy => Reply::Busy,
        Status::Error(_) => Reply::Invalid,
        Status::Success => {
            // On vérifie que c'est bien la réponse à notre question.
            if report[COMMAND_CLASS] != command.class || report[COMMAND_ID] != command.id {
                return Reply::Invalid;
            }
            let mut args = [0u8; 80];
            args.copy_from_slice(&report[ARGS..ARGS + 80]);
            Reply::Ok(args)
        }
    }
}

/// Convertit les arguments de [`GET_BATTERY`] en pourcentage (0-255 → 0-100).
pub fn battery_percent(args: &[u8; 80]) -> u8 {
    // Arrondi au plus proche : 255 → 100, 128 → 50.
    ((u16::from(args[1]) * 100 + 127) / 255) as u8
}

/// Lit les arguments de [`GET_CHARGING`].
pub fn is_charging(args: &[u8; 80]) -> bool {
    args[1] == 0x01
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_requete_dpi_porte_la_valeur_en_x_et_en_y() {
        let r = build_request_with(0x1f, SET_DPI, &dpi_args(1600));
        assert_eq!(&r[5..8], &[0x07, 0x04, 0x05]);
        // 1600 = 0x0640.
        assert_eq!(&r[8..15], &[0x01, 0x06, 0x40, 0x06, 0x40, 0, 0]);
        assert_eq!(r[88], crc(&r));
        assert_ne!(r[88], 0x07 ^ 0x04 ^ 0x05);
    }

    #[test]
    fn le_dpi_est_borne() {
        assert_eq!(&dpi_args(50)[1..3], &100u16.to_be_bytes());
        assert_eq!(&dpi_args(60_000)[1..3], &30_000u16.to_be_bytes());
    }

    #[test]
    fn lit_le_dpi() {
        let mut args = [0u8; 80];
        args[1..5].copy_from_slice(&[0x0c, 0x80, 0x0c, 0x80]);
        assert_eq!(parse_dpi(&args), Some(3200));
        assert_eq!(parse_dpi(&[0u8; 80]), None);
    }

    #[test]
    fn lit_la_version_du_firmware() {
        let mut args = [0u8; 80];
        assert_eq!(firmware_version(&args), None);
        args[0] = 1;
        args[1] = 3;
        assert_eq!(firmware_version(&args).as_deref(), Some("v1.03"));
    }

    #[test]
    fn lit_l_etat_de_charge() {
        let mut args = [0u8; 80];
        assert!(!is_charging(&args));
        args[1] = 1;
        assert!(is_charging(&args));
    }

    #[test]
    fn la_requete_batterie_a_la_bonne_forme() {
        let r = build_request(0x1f, GET_BATTERY);
        assert_eq!(r[0], 0x00);
        assert_eq!(r[1], 0x1f);
        assert_eq!(r[5], 0x02);
        assert_eq!(r[6], 0x07);
        assert_eq!(r[7], 0x80);
        // XOR de 0x02, 0x07 et 0x80.
        assert_eq!(r[88], 0x02 ^ 0x07 ^ 0x80);
    }

    fn reply(status: u8, class: u8, id: u8, level: u8) -> [u8; REPORT_LEN] {
        let mut r = [0u8; REPORT_LEN];
        r[0] = status;
        r[6] = class;
        r[7] = id;
        r[9] = level;
        r
    }

    #[test]
    fn une_reponse_valide_donne_le_pourcentage() {
        match parse_reply(&reply(0x02, 0x07, 0x80, 255), GET_BATTERY) {
            Reply::Ok(args) => assert_eq!(battery_percent(&args), 100),
            other => panic!("réponse inattendue : {other:?}"),
        }
        match parse_reply(&reply(0x02, 0x07, 0x80, 128), GET_BATTERY) {
            Reply::Ok(args) => assert_eq!(battery_percent(&args), 50),
            other => panic!("réponse inattendue : {other:?}"),
        }
    }

    #[test]
    fn occupe_puis_erreur() {
        assert_eq!(
            parse_reply(&reply(0x01, 0x07, 0x80, 0), GET_BATTERY),
            Reply::Busy
        );
        assert_eq!(
            parse_reply(&reply(0x04, 0x07, 0x80, 0), GET_BATTERY),
            Reply::Invalid
        );
    }

    #[test]
    fn refuse_la_reponse_a_une_autre_commande() {
        assert_eq!(
            parse_reply(&reply(0x02, 0x07, 0x84, 1), GET_BATTERY),
            Reply::Invalid
        );
        assert_eq!(parse_reply(&[0u8; 10], GET_BATTERY), Reply::Invalid);
    }
}
