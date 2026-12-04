//! Le protocole des souris ASUS ROG et TUF sans fil.
//!
//! On écrit au dongle (ou à la souris branchée en câble) un rapport HID
//! qui commence par `12 07` (« lire l'état d'énergie »), complété par des
//! zéros. La souris répond par un rapport qui reprend ces deux octets :
//!
//! | octet (sans l'identifiant de rapport) | contenu                          |
//! |---------------------------------------|----------------------------------|
//! | 0, 1                                  | `12 07`                          |
//! | 4                                     | niveau (pourcentage ou 0 à 4)    |
//! | 6                                     | niveau de la Strix Carry (0 à 4) |
//! | 9                                     | en charge si différent de 0      |
//!
//! Une souris endormie ou éteinte ne répond qu'avec des zéros (le dongle
//! répond à sa place). Une commande refusée renvoie `FF AA`.
//!
//! Le récepteur « Omni » des modèles récents (Harpe Ace, Keris II Ace…)
//! peut héberger plusieurs appareils : on lui demande d'abord la liste des
//! appareils appairés (commande `A0` sur l'identifiant de rapport 1), puis
//! on interroge la souris avec l'identifiant de rapport 3.
//!
//! Faits de protocole tirés de la documentation publique du projet
//! G-Helper, code réécrit. Les positions sont celles du rapport tel que
//! `hidapi` le rend : sans l'octet d'identifiant quand il vaut 0, avec
//! quand il est numéroté (Omni). [`payload`] retire cet octet pour que les
//! deux cas se lisent pareil. Rien ici ne touche au matériel.

/// Taille du rapport des souris de première génération (identifiant compris).
pub const LONG_REPORT: usize = 65;
/// Taille du rapport des souris récentes et du récepteur Omni.
pub const SHORT_REPORT: usize = 64;

/// Identifiant de rapport des souris branchées en direct (dongle dédié ou câble).
pub const DIRECT_REPORT_ID: u8 = 0x00;
/// Identifiant de rapport de la souris derrière un récepteur Omni.
pub const OMNI_MOUSE_REPORT_ID: u8 = 0x03;
/// Identifiant de rapport du récepteur Omni lui-même (liste d'appairage).
pub const OMNI_RECEIVER_REPORT_ID: u8 = 0x01;

/// Commande « état d'énergie » (batterie, charge, mise en veille).
const ENERGY: [u8; 2] = [0x12, 0x07];
/// Commande « appareils appairés » du récepteur Omni.
const PAIRED: [u8; 2] = [0xa0, 0x00];

/// Comment le modèle exprime son niveau de batterie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scale {
    /// Pourcentage direct (la plupart des modèles).
    Percent,
    /// Paliers de 0 à 4 (25 % chacun) : Keris Wireless, Chakram, Pugio II…
    Quarters,
    /// Paliers de 0 à 4, mais à l'octet 6 : Strix Carry.
    CarryQuarters,
}

/// Ce que dit une réponse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Battery {
        percent: u8,
        charging: bool,
    },
    /// Le dongle répond mais la souris dort ou est éteinte.
    Asleep,
    /// Réponse refusée, trop courte ou à une autre commande.
    Invalid,
}

/// Fabrique un rapport : identifiant, commande, puis des zéros.
fn build(report_id: u8, command: [u8; 2], len: usize) -> Vec<u8> {
    let mut report = vec![0u8; len];
    report[0] = report_id;
    report[1..3].copy_from_slice(&command);
    report
}

/// La requête « état d'énergie » à écrire.
pub fn battery_request(report_id: u8, len: usize) -> Vec<u8> {
    build(report_id, ENERGY, len)
}

/// La requête « appareils appairés » du récepteur Omni.
pub fn paired_request() -> Vec<u8> {
    build(OMNI_RECEIVER_REPORT_ID, PAIRED, SHORT_REPORT)
}

/// Le contenu d'un rapport lu, sans l'octet d'identifiant.
///
/// `hidapi` retire l'identifiant 0 mais garde les autres : on le retire
/// ici dans tous les cas, pour lire les mêmes positions partout.
pub fn payload(report: &[u8], report_id: u8) -> Option<&[u8]> {
    match report {
        [id, rest @ ..] if report_id != 0 && *id == report_id => Some(rest),
        _ if report_id != 0 => None,
        // Identifiant 0 laissé en tête par certains pilotes : on le retire.
        [0x00, rest @ ..] if rest.starts_with(&ENERGY) => Some(rest),
        _ => Some(report),
    }
}

/// Lit la réponse à [`battery_request`].
pub fn parse_battery(report: &[u8], report_id: u8, scale: Scale) -> Status {
    let Some(data) = payload(report, report_id) else {
        return Status::Invalid;
    };
    if data.len() < 10 {
        return Status::Invalid;
    }
    // Rien que des zéros : la souris ne répond pas, le dongle si.
    if data[..3] == [0, 0, 0] {
        return Status::Asleep;
    }
    if data[..2] != ENERGY {
        return Status::Invalid;
    }
    let percent = match scale {
        Scale::Percent => data[4],
        Scale::Quarters => data[4].saturating_mul(25),
        Scale::CarryQuarters => data[6].saturating_mul(25),
    }
    .min(100);
    let charging = data[9] != 0;
    // 0 % sans charge : la souris vient de s'endormir (elle ne renvoie plus
    // de niveau), pas une batterie réellement vide.
    if percent == 0 && !charging {
        return Status::Asleep;
    }
    Status::Battery { percent, charging }
}

/// Lit la réponse à [`paired_request`] : les identifiants produit (USB) des
/// appareils appairés au récepteur Omni, dans l'ordre des emplacements.
pub fn parse_paired(report: &[u8]) -> Vec<u16> {
    let Some(data) = payload(report, OMNI_RECEIVER_REPORT_ID) else {
        return Vec::new();
    };
    // Un emplacement = 4 octets à partir de l'octet 4, l'identifiant produit
    // en petit-boutiste dans les deux premiers. 0 = fin de la liste.
    data.get(4..)
        .unwrap_or_default()
        .chunks_exact(4)
        .map(|slot| u16::from_le_bytes([slot[0], slot[1]]))
        .take_while(|&pid| pid != 0)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Réponse « état d'énergie » telle que `hidapi` la rend pour un
    /// identifiant de rapport 0 (sans l'octet d'identifiant).
    fn direct_reply(level: u8, carry_level: u8, charging: u8) -> Vec<u8> {
        let mut r = vec![0u8; 64];
        r[0] = 0x12;
        r[1] = 0x07;
        r[4] = level;
        r[6] = carry_level;
        r[9] = charging;
        r
    }

    #[test]
    fn les_requetes_ont_la_bonne_forme() {
        let r = battery_request(DIRECT_REPORT_ID, LONG_REPORT);
        assert_eq!(r.len(), 65);
        assert_eq!(&r[..4], &[0x00, 0x12, 0x07, 0x00]);
        let r = battery_request(OMNI_MOUSE_REPORT_ID, SHORT_REPORT);
        assert_eq!(r.len(), 64);
        assert_eq!(&r[..3], &[0x03, 0x12, 0x07]);
        assert_eq!(&paired_request()[..4], &[0x01, 0xa0, 0x00, 0x00]);
    }

    #[test]
    fn lit_le_pourcentage_et_la_charge() {
        assert_eq!(
            parse_battery(&direct_reply(83, 0, 0), 0, Scale::Percent),
            Status::Battery {
                percent: 83,
                charging: false
            }
        );
        assert_eq!(
            parse_battery(&direct_reply(40, 0, 1), 0, Scale::Percent),
            Status::Battery {
                percent: 40,
                charging: true
            }
        );
    }

    #[test]
    fn convertit_les_paliers() {
        assert_eq!(
            parse_battery(&direct_reply(3, 0, 0), 0, Scale::Quarters),
            Status::Battery {
                percent: 75,
                charging: false
            }
        );
        assert_eq!(
            parse_battery(&direct_reply(0, 2, 0), 0, Scale::CarryQuarters),
            Status::Battery {
                percent: 50,
                charging: false
            }
        );
    }

    #[test]
    fn accepte_l_identifiant_0_laisse_en_tete() {
        let mut r = vec![0u8];
        r.extend(direct_reply(61, 0, 0));
        assert_eq!(
            parse_battery(&r, 0, Scale::Percent),
            Status::Battery {
                percent: 61,
                charging: false
            }
        );
    }

    #[test]
    fn lit_la_souris_derriere_le_recepteur_omni() {
        let mut r = vec![OMNI_MOUSE_REPORT_ID];
        r.extend(direct_reply(55, 0, 1));
        assert_eq!(
            parse_battery(&r, OMNI_MOUSE_REPORT_ID, Scale::Percent),
            Status::Battery {
                percent: 55,
                charging: true
            }
        );
        // Un rapport d'un autre identifiant n'est pas la réponse.
        r[0] = 0x02;
        assert_eq!(
            parse_battery(&r, OMNI_MOUSE_REPORT_ID, Scale::Percent),
            Status::Invalid
        );
    }

    #[test]
    fn reconnait_la_souris_endormie() {
        assert_eq!(parse_battery(&[0u8; 64], 0, Scale::Percent), Status::Asleep);
        assert_eq!(
            parse_battery(&direct_reply(0, 0, 0), 0, Scale::Percent),
            Status::Asleep
        );
        // 0 % en charge reste une vraie valeur.
        assert_eq!(
            parse_battery(&direct_reply(0, 0, 1), 0, Scale::Percent),
            Status::Battery {
                percent: 0,
                charging: true
            }
        );
    }

    #[test]
    fn ignore_les_erreurs_et_les_autres_reponses() {
        let mut refused = vec![0u8; 64];
        refused[0] = 0xff;
        refused[1] = 0xaa;
        assert_eq!(parse_battery(&refused, 0, Scale::Percent), Status::Invalid);
        let mut other = direct_reply(50, 0, 0);
        other[1] = 0x03;
        assert_eq!(parse_battery(&other, 0, Scale::Percent), Status::Invalid);
        assert_eq!(
            parse_battery(&[0x12, 0x07], 0, Scale::Percent),
            Status::Invalid
        );
    }

    #[test]
    fn lit_la_liste_d_appairage_omni() {
        let mut r = vec![0u8; 64];
        r[0] = OMNI_RECEIVER_REPORT_ID;
        r[1] = 0xa0;
        // Emplacement 1 : Harpe Ace Aim Lab (1A94), emplacement 2 : 1B18.
        r[5..7].copy_from_slice(&[0x94, 0x1a]);
        r[9..11].copy_from_slice(&[0x18, 0x1b]);
        assert_eq!(parse_paired(&r), vec![0x1a94, 0x1b18]);
        // Rapport d'un autre identifiant : liste vide.
        r[0] = 0x03;
        assert!(parse_paired(&r).is_empty());
    }
}
