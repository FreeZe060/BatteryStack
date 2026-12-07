//! Le protocole du casque HyperX Cloud Alpha Wireless (dongle HP `03f0:098d`).
//!
//! Le principe : on écrit au dongle un petit rapport HID de 31 octets qui
//! commence par `21 BB`, suivi du code de la commande. Le dongle répond
//! par un rapport qui reprend ces trois octets, et la valeur demandée se
//! trouve dans l'octet suivant (index 3).
//!
//! | octet | requête             | réponse                        |
//! |-------|---------------------|--------------------------------|
//! | 0     | `0x21` (rapport)    | `0x21`                         |
//! | 1     | `0xBB` (préfixe)    | `0xBB`                         |
//! | 2     | code de commande    | même code                      |
//! | 3     | 0                   | valeur (pourcentage, état…)    |
//!
//! Faits de protocole tirés de la documentation publique du projet
//! HeadsetControl, code réécrit. Rien ici ne touche au matériel : tout est
//! testable sans casque.

/// Taille d'un rapport, identifiant de rapport compris.
pub const REPORT_LEN: usize = 31;

const REPORT_ID: u8 = 0x21;
const PREFIX: u8 = 0xbb;

/// Les commandes utilisées par BatteryStack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// État de la liaison entre le dongle et le casque.
    Connection,
    /// Niveau de batterie, directement en pourcentage (0-100).
    Battery,
    /// Le casque est-il en charge ? (`0x01` = oui)
    Charging,
}

impl Command {
    fn code(self) -> u8 {
        match self {
            Command::Connection => 0x03,
            Command::Battery => 0x0b,
            Command::Charging => 0x0c,
        }
    }
}

/// Valeur de la réponse à [`Command::Connection`] qui signifie
/// « casque non connecté » (éteint ou hors de portée). Vérifié sur le
/// matériel : `0x02` casque allumé, `0x01` casque éteint.
pub const NOT_CONNECTED: u8 = 0x01;

/// Réglages du casque qu'on peut écrire. Le casque ne sait pas les
/// relire : BatteryStack retient la dernière valeur envoyée (voir
/// `headset.rs`). Codes tirés de la documentation publique du projet
/// HeadsetControl, code réécrit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    /// Retour de voix (s'entendre dans le casque) : allumé ou éteint.
    Sidetone(bool),
    /// Volume du retour de voix, de 0 à [`SIDETONE_MAX`].
    SidetoneLevel(u8),
    /// Extinction automatique après N minutes sans son (0 : jamais).
    AutoOff(u8),
    /// Annonces vocales du casque (« Power on », « Mic muted »…).
    VoicePrompts(bool),
}

/// Volume maximal du retour de voix accepté par le casque.
pub const SIDETONE_MAX: u8 = 128;

/// Fabrique le rapport qui écrit un réglage.
pub fn build_setting(setting: Setting) -> [u8; REPORT_LEN] {
    let (code, value) = match setting {
        Setting::Sidetone(on) => (0x10, on as u8),
        Setting::SidetoneLevel(level) => (0x11, level.min(SIDETONE_MAX)),
        Setting::AutoOff(minutes) => (0x12, minutes),
        Setting::VoicePrompts(on) => (0x13, on as u8),
    };
    let mut report = [0u8; REPORT_LEN];
    report[0] = REPORT_ID;
    report[1] = PREFIX;
    report[2] = code;
    report[3] = value;
    report
}

/// Fabrique le rapport à écrire pour une commande.
pub fn build_request(command: Command) -> [u8; REPORT_LEN] {
    let mut report = [0u8; REPORT_LEN];
    report[0] = REPORT_ID;
    report[1] = PREFIX;
    report[2] = command.code();
    report
}

/// Si `report` est la réponse à `command`, renvoie la valeur (octet 3).
///
/// Le dongle envoie aussi des rapports spontanés (bouton micro, volume…)
/// sur la même interface : tout ce qui ne commence pas par `21 BB <code>`
/// est ignoré.
pub fn parse_reply(report: &[u8], command: Command) -> Option<u8> {
    match report {
        [REPORT_ID, PREFIX, code, value, ..] if *code == command.code() => Some(*value),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_requete_batterie_commence_par_21_bb_0b() {
        let r = build_request(Command::Battery);
        assert_eq!(&r[..4], &[0x21, 0xbb, 0x0b, 0x00]);
        assert!(r[4..].iter().all(|&b| b == 0));
    }

    #[test]
    fn lit_la_valeur_de_la_bonne_reponse() {
        assert_eq!(
            parse_reply(&[0x21, 0xbb, 0x0b, 87, 0, 0], Command::Battery),
            Some(87)
        );
        assert_eq!(
            parse_reply(&[0x21, 0xbb, 0x0c, 1], Command::Charging),
            Some(1)
        );
    }

    #[test]
    fn reponses_reelles_du_cloud_alpha_wireless() {
        // Relevées avec `hid_scan` sur un vrai casque allumé, à 45 %.
        let connection = [0x21, 0xbb, 0x03, 0x02, 0x00, 0x00, 0x00, 0x00];
        let battery = [0x21, 0xbb, 0x0b, 0x2d, 0x0e, 0xdf, 0x01, 0x00];
        assert_ne!(
            parse_reply(&connection, Command::Connection),
            Some(NOT_CONNECTED)
        );
        assert_eq!(parse_reply(&battery, Command::Battery), Some(45));
    }

    #[test]
    fn reponse_reelle_casque_eteint() {
        // Relevée avec `hid_scan`, casque éteint : le dongle répond 0x01
        // à la commande de connexion (et ne répond plus à la batterie).
        let connection = [0x21, 0xbb, 0x03, 0x01, 0x00, 0x00, 0x00, 0x00];
        assert_eq!(
            parse_reply(&connection, Command::Connection),
            Some(NOT_CONNECTED)
        );
    }

    #[test]
    fn les_reglages_ont_le_bon_code() {
        assert_eq!(
            &build_setting(Setting::Sidetone(true))[..4],
            &[0x21, 0xbb, 0x10, 1]
        );
        assert_eq!(
            &build_setting(Setting::Sidetone(false))[..4],
            &[0x21, 0xbb, 0x10, 0]
        );
        assert_eq!(
            &build_setting(Setting::SidetoneLevel(64))[..4],
            &[0x21, 0xbb, 0x11, 64]
        );
        assert_eq!(
            &build_setting(Setting::AutoOff(20))[..4],
            &[0x21, 0xbb, 0x12, 20]
        );
        assert_eq!(
            &build_setting(Setting::VoicePrompts(true))[..4],
            &[0x21, 0xbb, 0x13, 1]
        );
    }

    #[test]
    fn le_volume_du_retour_est_borne() {
        assert_eq!(build_setting(Setting::SidetoneLevel(255))[3], SIDETONE_MAX);
    }

    #[test]
    fn ignore_les_autres_rapports() {
        // Réponse à une autre commande.
        assert_eq!(parse_reply(&[0x21, 0xbb, 0x0c, 1], Command::Battery), None);
        // Rapport spontané qui ne commence pas par 21 BB.
        assert_eq!(parse_reply(&[0x0f, 0x01, 0x0b, 50], Command::Battery), None);
        // Rapport trop court.
        assert_eq!(parse_reply(&[0x21, 0xbb], Command::Battery), None);
    }
}
