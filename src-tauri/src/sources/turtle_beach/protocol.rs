//! Le protocole de la souris Turtle Beach (ex-ROCCAT) Kone Pro Air.
//!
//! On écrit un rapport de 65 octets (identifiant 0) qui commence par `90`
//! suivi du code de la commande. La souris répond par un rapport
//! d'identifiant `0x90` qui reprend ce code :
//!
//! | commande | réponse                                                   |
//! |----------|-----------------------------------------------------------|
//! | `90 70`  | octet 4 : force du signal radio, `0xEC` = radio coupée    |
//! | `90 0A`  | octet 10 : pourcentage de batterie                        |
//!
//! Les positions comptent l'octet d'identifiant `0x90`, que `hidapi` garde
//! (identifiant non nul).
//!
//! Faits de protocole tirés de la documentation publique du projet
//! Eruption, code réécrit. Rien ici ne touche au matériel.

/// Taille de la requête, identifiant de rapport (0) compris.
pub const REQUEST_LEN: usize = 65;

/// Premier octet de la requête et identifiant du rapport de réponse.
const PREFIX: u8 = 0x90;

/// Valeur du signal quand la radio est coupée (souris éteinte).
const RADIO_OFF: u8 = 0xec;

/// Les commandes utilisées par BatteryStack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// État de la liaison radio entre le dongle et la souris.
    Link,
    /// Niveau de batterie, en pourcentage.
    Battery,
}

impl Command {
    fn code(self) -> u8 {
        match self {
            Command::Link => 0x70,
            Command::Battery => 0x0a,
        }
    }
}

/// Fabrique le rapport à écrire pour une commande.
pub fn build_request(command: Command) -> [u8; REQUEST_LEN] {
    let mut report = [0u8; REQUEST_LEN];
    report[1] = PREFIX;
    report[2] = command.code();
    report
}

/// Vrai si `report` est la réponse à `command`.
pub fn is_reply(report: &[u8], command: Command) -> bool {
    matches!(report, [PREFIX, code, ..] if *code == command.code())
}

/// Lit le pourcentage dans la réponse à [`Command::Battery`].
pub fn parse_battery(report: &[u8]) -> Option<u8> {
    if !is_reply(report, Command::Battery) {
        return None;
    }
    report.get(10).map(|&p| p.min(100))
}

/// Lit la réponse à [`Command::Link`] : `Some(false)` quand la radio est
/// coupée (souris éteinte ou hors de portée).
pub fn parse_link(report: &[u8]) -> Option<bool> {
    if !is_reply(report, Command::Link) {
        return None;
    }
    report.get(4).map(|&signal| signal != RADIO_OFF)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(code: u8, index: usize, value: u8) -> Vec<u8> {
        let mut r = vec![0u8; 64];
        r[0] = 0x90;
        r[1] = code;
        r[index] = value;
        r
    }

    #[test]
    fn les_requetes_commencent_par_90() {
        let r = build_request(Command::Battery);
        assert_eq!(r.len(), 65);
        assert_eq!(&r[..3], &[0x00, 0x90, 0x0a]);
        assert!(r[3..].iter().all(|&b| b == 0));
        assert_eq!(&build_request(Command::Link)[..3], &[0x00, 0x90, 0x70]);
    }

    #[test]
    fn lit_le_pourcentage() {
        assert_eq!(parse_battery(&reply(0x0a, 10, 64)), Some(64));
        assert_eq!(parse_battery(&reply(0x0a, 10, 200)), Some(100));
    }

    #[test]
    fn reconnait_la_radio_coupee() {
        assert_eq!(parse_link(&reply(0x70, 4, 0xec)), Some(false));
        assert_eq!(parse_link(&reply(0x70, 4, 0x40)), Some(true));
    }

    #[test]
    fn ignore_les_autres_rapports() {
        // Réponse à une autre commande.
        assert_eq!(parse_battery(&reply(0x70, 10, 50)), None);
        assert_eq!(parse_link(&reply(0x0a, 4, 0xec)), None);
        // Rapport d'un autre identifiant (boutons, molette…).
        assert_eq!(
            parse_battery(&[0x03, 0x0a, 0, 0, 0, 0, 0, 0, 0, 0, 50]),
            None
        );
        // Rapport trop court.
        assert_eq!(parse_battery(&[0x90, 0x0a]), None);
    }
}
