//! Le protocole des souris Glorious sans fil de première génération
//! (Model O, O-, D et D- Wireless).
//!
//! Ces souris passent par une puce Sinowealth : on ne leur parle pas avec
//! des rapports d'entrée/sortie mais avec des *feature reports* de 65
//! octets, identifiant de rapport (0) compris. On écrit la requête, on
//! attend un peu, puis on relit un feature report qui contient la réponse.
//!
//! | octet | requête              | réponse                                  |
//! |-------|----------------------|------------------------------------------|
//! | 0     | `0x00` (rapport)     | `0x00`                                   |
//! | 1     | 0                    | état de la souris (voir [`Status`])      |
//! | 3     | `0x02`               |                                          |
//! | 4     | `0x02`               |                                          |
//! | 6     | `0x83` (commande)    | `0x83` si c'est bien la réponse          |
//! | 8     | 0                    | pourcentage de batterie                  |
//!
//! Faits de protocole tirés du projet `mxw` (licence MIT), code réécrit.
//! Rien ici ne touche au matériel : tout est testable sans souris.

/// Taille d'un feature report, identifiant de rapport compris.
pub const REPORT_LEN: usize = 65;

/// Code de la commande « batterie », à l'octet 6 de la requête et de la réponse.
const BATTERY_COMMAND: u8 = 0x83;

/// Ce que dit une réponse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// La souris répond : niveau de batterie de 1 à 100.
    Battery(u8),
    /// La souris dort (inactive depuis quelques minutes) : le dongle répond
    /// à sa place mais ne connaît pas le niveau.
    Asleep,
    /// Réponse illisible, souris éteinte ou en train de se réveiller.
    Unknown,
}

/// Fabrique le feature report à écrire pour demander la batterie.
pub fn build_request() -> [u8; REPORT_LEN] {
    let mut report = [0u8; REPORT_LEN];
    report[3] = 0x02;
    report[4] = 0x02;
    report[6] = BATTERY_COMMAND;
    report
}

/// Lit le feature report relu après la requête.
pub fn parse_reply(report: &[u8]) -> Status {
    if report.len() < 9 || report[6] != BATTERY_COMMAND {
        return Status::Unknown;
    }
    match report[1] {
        // La souris est éveillée et a répondu.
        0xa1 => {
            // Une batterie presque vide peut renvoyer 0 : on affiche 1 %
            // pour ne pas laisser croire que la valeur manque.
            Status::Battery(report[8].clamp(1, 100))
        }
        0xa4 => Status::Asleep,
        // 0xa0 = en train de se réveiller, le reste est inconnu.
        _ => Status::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_requete_porte_la_commande_83() {
        let r = build_request();
        assert_eq!(r.len(), 65);
        assert_eq!(&r[..7], &[0x00, 0x00, 0x00, 0x02, 0x02, 0x00, 0x83]);
        assert!(r[7..].iter().all(|&b| b == 0));
    }

    fn reply(state: u8, command: u8, percent: u8) -> [u8; REPORT_LEN] {
        let mut r = [0u8; REPORT_LEN];
        r[1] = state;
        r[6] = command;
        r[8] = percent;
        r
    }

    #[test]
    fn lit_le_pourcentage_quand_la_souris_est_eveillee() {
        assert_eq!(parse_reply(&reply(0xa1, 0x83, 72)), Status::Battery(72));
        // 0 % devient 1 %, et une valeur aberrante est bornée à 100.
        assert_eq!(parse_reply(&reply(0xa1, 0x83, 0)), Status::Battery(1));
        assert_eq!(parse_reply(&reply(0xa1, 0x83, 250)), Status::Battery(100));
    }

    #[test]
    fn reconnait_la_souris_endormie() {
        assert_eq!(parse_reply(&reply(0xa4, 0x83, 0)), Status::Asleep);
    }

    #[test]
    fn ignore_les_reponses_inattendues() {
        // Réveil en cours.
        assert_eq!(parse_reply(&reply(0xa0, 0x83, 50)), Status::Unknown);
        // Réponse à une autre commande.
        assert_eq!(parse_reply(&reply(0xa1, 0x81, 50)), Status::Unknown);
        // Rapport trop court.
        assert_eq!(parse_reply(&[0x00, 0xa1, 0, 0]), Status::Unknown);
    }
}
