//! Le protocole HID++ 2.0 de Logitech : fabriquer les requêtes et lire les réponses.
//!
//! Faits tirés de la documentation publique de Logitech (spécifications
//! HID++ 2.0) et de celle du projet Solaar ; code réécrit.
//!
//! # Le principe
//!
//! Un appareil HID++ 2.0 expose des « features » numérotées (0x1000 =
//! niveau de batterie, 0x0005 = nom…). Chaque appareil les range à un
//! **index** qui lui est propre : il faut d'abord demander à la feature
//! racine (index 0, toujours présente) « à quel index est la feature
//! 0x1004 ? », puis appeler les fonctions de la feature à cet index.
//!
//! On utilise toujours les rapports « longs » de 20 octets :
//!
//! | octet | contenu                                                        |
//! |-------|----------------------------------------------------------------|
//! | 0     | `0x11` : identifiant du rapport long                           |
//! | 1     | index de l'appareil : 1 à 6 derrière un récepteur, `0xFF` en direct |
//! | 2     | index de la feature                                            |
//! | 3     | numéro de fonction (4 bits hauts) + identifiant logiciel (4 bits bas) |
//! | 4-19  | paramètres (16 octets)                                         |
//!
//! La réponse reprend les octets 1 à 3, avec le résultat dans les paramètres.
//! En cas d'erreur, l'octet 2 vaut `0xFF` et l'octet 5 contient le code d'erreur.
//! Le récepteur peut aussi répondre par une erreur HID++ 1.0 en rapport
//! court (`0x10`, octet 2 = `0x8F`), par exemple si aucun appareil n'est
//! appairé à cet index ou s'il est éteint.
//!
//! Rien ici ne touche au matériel : tout est testable sans souris.

use crate::sources::DeviceKind;

/// Taille d'un rapport long, identifiant compris.
pub const LONG_LEN: usize = 20;
/// Taille d'un rapport court, identifiant compris.
pub const SHORT_LEN: usize = 7;

const LONG_REPORT_ID: u8 = 0x11;
const SHORT_REPORT_ID: u8 = 0x10;
/// Valeur de l'octet 2 d'une réponse d'erreur HID++ 2.0.
const ERROR_20: u8 = 0xff;
/// Valeur de l'octet 2 d'une réponse d'erreur HID++ 1.0 (rapport court).
const ERROR_10: u8 = 0x8f;

/// Identifiant logiciel (4 bits, non nul) : il revient dans la réponse et
/// permet de reconnaître nos réponses parmi les messages d'autres logiciels
/// (Logitech G HUB, Options+…) qui parlent au même récepteur.
pub const SOFTWARE_ID: u8 = 0x0b;

/// Index de l'appareil branché directement (câble USB), sans récepteur.
pub const DIRECT_DEVICE: u8 = 0xff;

/// Les features utilisées par BatteryStack.
pub mod feature {
    /// Feature racine : sait dire à quel index se trouve une autre feature.
    pub const ROOT: u16 = 0x0000;
    /// Nom et type de l'appareil.
    pub const DEVICE_NAME: u16 = 0x0005;
    /// Batterie en pourcentage (appareils anciens).
    pub const BATTERY_STATUS: u16 = 0x1000;
    /// Batterie en tension (souris G sans fil) : on en déduit un pourcentage.
    pub const BATTERY_VOLTAGE: u16 = 0x1001;
    /// Batterie « unifiée » (appareils récents) : pourcentage et état de charge.
    pub const UNIFIED_BATTERY: u16 = 0x1004;
}

/// Une requête : à quel appareil, quelle feature (par son index), quelle
/// fonction, avec quels paramètres.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request {
    pub device: u8,
    pub feature_index: u8,
    pub function: u8,
    pub params: [u8; 3],
}

impl Request {
    /// L'octet 3 : fonction dans les 4 bits hauts, identifiant logiciel dans les bas.
    fn function_byte(&self) -> u8 {
        (self.function << 4) | SOFTWARE_ID
    }

    /// Fabrique le rapport long à écrire.
    pub fn to_report(self) -> [u8; LONG_LEN] {
        let mut report = [0u8; LONG_LEN];
        report[0] = LONG_REPORT_ID;
        report[1] = self.device;
        report[2] = self.feature_index;
        report[3] = self.function_byte();
        report[4..7].copy_from_slice(&self.params);
        report
    }
}

/// « À quel index est la feature `id` ? » (feature racine, fonction 0).
pub fn get_feature(device: u8, id: u16) -> Request {
    let [hi, lo] = id.to_be_bytes();
    Request {
        device,
        feature_index: 0,
        function: 0,
        params: [hi, lo, 0],
    }
}

/// Ce qu'on peut tirer d'un rapport reçu, pour une requête donnée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// La réponse à notre requête : ses 16 octets de paramètres.
    Ok([u8; 16]),
    /// L'appareil (ou le récepteur) a répondu par une erreur : inutile d'attendre.
    Error,
    /// Un autre message (notification, réponse à un autre logiciel…) : on l'ignore.
    Unrelated,
}

/// Lit un rapport reçu et dit s'il répond à `request`.
pub fn parse_reply(report: &[u8], request: &Request) -> Reply {
    match report {
        // Réponse longue à notre requête.
        [LONG_REPORT_ID, dev, feat, func, params @ ..]
            if *dev == request.device
                && *feat == request.feature_index
                && *func == request.function_byte()
                && params.len() >= 16 =>
        {
            let mut out = [0u8; 16];
            out.copy_from_slice(&params[..16]);
            Reply::Ok(out)
        }
        // Erreur HID++ 2.0 : 0x11, appareil, 0xFF, feature, fonction, code.
        [LONG_REPORT_ID, dev, ERROR_20, feat, func, ..]
            if *dev == request.device
                && *feat == request.feature_index
                && *func == request.function_byte() =>
        {
            Reply::Error
        }
        // Erreur HID++ 1.0 du récepteur (rapport court) : 0x10, appareil, 0x8F, feature, fonction, code.
        [SHORT_REPORT_ID, dev, ERROR_10, feat, func, ..]
            if *dev == request.device
                && *feat == request.feature_index
                && *func == request.function_byte() =>
        {
            Reply::Error
        }
        _ => Reply::Unrelated,
    }
}

/// Index renvoyé par la feature racine : 0 si l'appareil n'a pas cette feature.
pub fn feature_index_from(params: &[u8; 16]) -> Option<u8> {
    match params[0] {
        0 => None,
        index => Some(index),
    }
}

// ---------------------------------------------------------------------------
// Nom et type (feature 0x0005)
// ---------------------------------------------------------------------------

/// Fonction 0 de 0x0005 : longueur du nom (paramètre 0).
pub const NAME_LENGTH: u8 = 0;
/// Fonction 1 de 0x0005 : un morceau du nom à partir de l'octet demandé.
pub const NAME_CHUNK: u8 = 1;
/// Fonction 2 de 0x0005 : type d'appareil (paramètre 0).
pub const DEVICE_TYPE: u8 = 2;

/// Morceau de nom contenu dans une réponse à [`NAME_CHUNK`] : les octets
/// jusqu'au premier zéro (les réponses font 16 octets, complétés par des zéros).
pub fn name_chunk(params: &[u8; 16], remaining: usize) -> &[u8] {
    let end = params
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(16)
        .min(remaining);
    &params[..end]
}

/// Type d'appareil renvoyé par [`DEVICE_TYPE`], d'après la liste de la
/// spécification (0 clavier, 3 souris, 8 casque, 12 manette…).
pub fn device_kind(code: u8) -> DeviceKind {
    match code {
        0 | 2 => DeviceKind::Keyboard,     // clavier, pavé numérique
        3..=5 => DeviceKind::Mouse,        // souris, pavé tactile, trackball
        8 => DeviceKind::Headset,          // casque
        11 | 12 => DeviceKind::Controller, // joystick, manette
        _ => DeviceKind::Other,
    }
}

// ---------------------------------------------------------------------------
// Batterie
// ---------------------------------------------------------------------------

/// Les trois façons de lire la batterie, de la plus précise à la moins précise.
/// L'ordre de ce tableau est l'ordre dans lequel on les cherche.
pub const BATTERY_FEATURES: [u16; 3] = [
    feature::UNIFIED_BATTERY,
    feature::BATTERY_STATUS,
    feature::BATTERY_VOLTAGE,
];

/// Fonction à appeler pour lire la batterie, selon la feature.
pub fn battery_function(feature: u16) -> u8 {
    match feature {
        // 0x1004 : fonction 0 = capacités, fonction 1 = état.
        feature::UNIFIED_BATTERY => 1,
        // 0x1000 et 0x1001 : fonction 0.
        _ => 0,
    }
}

/// Niveau de batterie lu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Battery {
    /// 0 à 100.
    pub percent: u8,
    /// `true` si l'appareil est branché et en charge (ou chargé).
    pub charging: bool,
}

/// Lit la réponse de la fonction batterie de `feature`.
pub fn parse_battery(feature: u16, params: &[u8; 16]) -> Option<Battery> {
    match feature {
        feature::UNIFIED_BATTERY => parse_unified(params),
        feature::BATTERY_STATUS => parse_status(params),
        feature::BATTERY_VOLTAGE => parse_voltage(params),
        _ => None,
    }
}

/// 0x1004 : `[pourcentage, niveau approché, état de charge, alimentation externe]`.
///
/// Le niveau approché est un drapeau : 1 critique, 2 bas, 4 bon, 8 plein.
/// Certains appareils ne donnent que lui (pourcentage à 0).
fn parse_unified(params: &[u8; 16]) -> Option<Battery> {
    let percent = match (params[0], params[1]) {
        (p @ 1..=100, _) => p,
        (_, 8) => 100,
        (_, 4) => 50,
        (_, 2) => 20,
        (_, 1) => 5,
        _ => return None,
    };
    Some(Battery {
        percent,
        charging: is_charging_status(params[2]),
    })
}

/// 0x1000 : `[pourcentage, prochain palier, état de charge]`.
fn parse_status(params: &[u8; 16]) -> Option<Battery> {
    match params[0] {
        p @ 1..=100 => Some(Battery {
            percent: p,
            charging: is_charging_status(params[2]),
        }),
        // 0 = niveau inconnu (ou appareil qui ne le donne pas).
        _ => None,
    }
}

/// État de charge commun à 0x1000 et 0x1004 :
/// 0 décharge, 1 en charge, 2 presque chargé, 3 chargé, 4 charge lente,
/// au-delà des erreurs (batterie invalide, température…).
fn is_charging_status(status: u8) -> bool {
    matches!(status, 1..=4)
}

/// 0x1001 : `[tension en mV (2 octets, poids fort d'abord), drapeaux]`.
/// Le bit 7 des drapeaux indique que l'appareil est en charge.
fn parse_voltage(params: &[u8; 16]) -> Option<Battery> {
    let millivolts = u16::from_be_bytes([params[0], params[1]]);
    if millivolts == 0 {
        return None;
    }
    Some(Battery {
        percent: percent_from_millivolts(millivolts),
        charging: params[2] & 0x80 != 0,
    })
}

/// Courbe de décharge approximative d'une batterie lithium d'une cellule
/// (tension en mV → pourcentage). Valeurs génériques arrondies : le
/// pourcentage affiché pour les appareils 0x1001 reste une estimation.
const DISCHARGE_CURVE: [(u16, u8); 12] = [
    (4150, 100),
    (4050, 90),
    (3970, 80),
    (3900, 70),
    (3840, 60),
    (3800, 50),
    (3770, 40),
    (3740, 30),
    (3710, 20),
    (3670, 10),
    (3600, 5),
    (3500, 0),
];

/// Pourcentage estimé à partir de la tension, par interpolation linéaire
/// entre les points de [`DISCHARGE_CURVE`].
pub fn percent_from_millivolts(mv: u16) -> u8 {
    let (top_mv, top_pct) = DISCHARGE_CURVE[0];
    if mv >= top_mv {
        return top_pct;
    }
    // `windows(2)` parcourt les paires de points voisins : (4150, 4050), (4050, 3970)…
    for pair in DISCHARGE_CURVE.windows(2) {
        let (hi_mv, hi_pct) = pair[0];
        let (lo_mv, lo_pct) = pair[1];
        if mv >= lo_mv {
            let span_mv = u32::from(hi_mv - lo_mv);
            let span_pct = u32::from(hi_pct - lo_pct);
            let above = u32::from(mv - lo_mv);
            // Arrondi au plus proche.
            let extra = (above * span_pct + span_mv / 2) / span_mv;
            return lo_pct + extra as u8;
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requete_get_feature_unified_battery() {
        // Demander l'index de 0x1004 à l'appareil n° 1 du récepteur.
        let r = get_feature(1, feature::UNIFIED_BATTERY).to_report();
        assert_eq!(&r[..7], &[0x11, 0x01, 0x00, 0x0b, 0x10, 0x04, 0x00]);
        assert_eq!(r.len(), 20);
        assert!(r[7..].iter().all(|&b| b == 0));
    }

    #[test]
    fn la_fonction_va_dans_les_4_bits_hauts() {
        let r = Request {
            device: DIRECT_DEVICE,
            feature_index: 0x06,
            function: 1,
            params: [0; 3],
        }
        .to_report();
        assert_eq!(&r[..4], &[0x11, 0xff, 0x06, 0x1b]);
    }

    fn long_reply(dev: u8, feat: u8, func: u8, params: &[u8]) -> Vec<u8> {
        let mut r = vec![0x11, dev, feat, func];
        r.extend_from_slice(params);
        r.resize(LONG_LEN, 0);
        r
    }

    #[test]
    fn reconnait_la_reponse_a_get_feature() {
        let req = get_feature(1, feature::UNIFIED_BATTERY);
        // La feature 0x1004 est à l'index 8 (type 0, version 3).
        let reply = long_reply(1, 0x00, 0x0b, &[0x08, 0x00, 0x03]);
        match parse_reply(&reply, &req) {
            Reply::Ok(params) => assert_eq!(feature_index_from(&params), Some(8)),
            other => panic!("réponse inattendue : {other:?}"),
        }
        // Index 0 : l'appareil n'a pas cette feature.
        let absent = long_reply(1, 0x00, 0x0b, &[0x00]);
        match parse_reply(&absent, &req) {
            Reply::Ok(params) => assert_eq!(feature_index_from(&params), None),
            other => panic!("réponse inattendue : {other:?}"),
        }
    }

    #[test]
    fn ignore_les_messages_qui_ne_nous_sont_pas_destines() {
        let req = get_feature(1, feature::UNIFIED_BATTERY);
        // Autre appareil.
        assert_eq!(
            parse_reply(&long_reply(2, 0x00, 0x0b, &[8]), &req),
            Reply::Unrelated
        );
        // Autre identifiant logiciel (un autre programme a posé la question).
        assert_eq!(
            parse_reply(&long_reply(1, 0x00, 0x01, &[8]), &req),
            Reply::Unrelated
        );
        // Notification de connexion du récepteur (rapport court 0x41).
        assert_eq!(
            parse_reply(&[0x10, 0x01, 0x41, 0x04, 0x61, 0x8d, 0x40], &req),
            Reply::Unrelated
        );
        // Rapport tronqué.
        assert_eq!(parse_reply(&[0x11, 0x01], &req), Reply::Unrelated);
    }

    #[test]
    fn reconnait_les_erreurs() {
        let req = get_feature(2, feature::UNIFIED_BATTERY);
        // Erreur HID++ 2.0.
        let err20 = long_reply(2, 0xff, 0x00, &[0x0b, 0x05]);
        assert_eq!(parse_reply(&err20, &req), Reply::Error);
        // Erreur HID++ 1.0 du récepteur : rien n'est appairé à l'index 2.
        let err10 = [0x10, 0x02, 0x8f, 0x00, 0x0b, 0x08, 0x00];
        assert_eq!(parse_reply(&err10, &req), Reply::Error);
    }

    #[test]
    fn lit_le_nom_par_morceaux() {
        let mut params = [0u8; 16];
        params[..8].copy_from_slice(b"G502 X P");
        // Le nom fait 8 octets : on ne garde que ce qu'il reste à lire.
        assert_eq!(name_chunk(&params, 8), b"G502 X P");
        assert_eq!(name_chunk(&params, 4), b"G502");
        // Morceau complet de 16 octets sans zéro final.
        let full = *b"MX Master 3S for";
        assert_eq!(name_chunk(&full, 30), b"MX Master 3S for");
    }

    #[test]
    fn type_d_appareil() {
        assert_eq!(device_kind(0), DeviceKind::Keyboard);
        assert_eq!(device_kind(3), DeviceKind::Mouse);
        assert_eq!(device_kind(5), DeviceKind::Mouse);
        assert_eq!(device_kind(8), DeviceKind::Headset);
        assert_eq!(device_kind(12), DeviceKind::Controller);
        assert_eq!(device_kind(9), DeviceKind::Other);
    }

    fn params(bytes: &[u8]) -> [u8; 16] {
        let mut p = [0u8; 16];
        p[..bytes.len()].copy_from_slice(bytes);
        p
    }

    #[test]
    fn batterie_unifiee_0x1004() {
        // 72 %, niveau « bon », en décharge.
        assert_eq!(
            parse_battery(feature::UNIFIED_BATTERY, &params(&[72, 4, 0, 0])),
            Some(Battery {
                percent: 72,
                charging: false
            })
        );
        // 95 %, en charge (état 1), alimentation externe.
        assert_eq!(
            parse_battery(feature::UNIFIED_BATTERY, &params(&[95, 8, 1, 1])),
            Some(Battery {
                percent: 95,
                charging: true
            })
        );
        // Pas de pourcentage, seulement le niveau « bas ».
        assert_eq!(
            parse_battery(feature::UNIFIED_BATTERY, &params(&[0, 2, 0, 0])),
            Some(Battery {
                percent: 20,
                charging: false
            })
        );
        // Rien d'exploitable.
        assert_eq!(
            parse_battery(feature::UNIFIED_BATTERY, &params(&[0, 0, 0, 0])),
            None
        );
    }

    #[test]
    fn batterie_en_pourcentage_0x1000() {
        assert_eq!(
            parse_battery(feature::BATTERY_STATUS, &params(&[50, 20, 0])),
            Some(Battery {
                percent: 50,
                charging: false
            })
        );
        // Chargé (état 3).
        assert_eq!(
            parse_battery(feature::BATTERY_STATUS, &params(&[100, 0, 3])),
            Some(Battery {
                percent: 100,
                charging: true
            })
        );
        assert_eq!(parse_battery(feature::BATTERY_STATUS, &params(&[0])), None);
    }

    #[test]
    fn batterie_en_tension_0x1001() {
        // 0x0F3C = 3900 mV, en décharge → 70 %.
        assert_eq!(
            parse_battery(feature::BATTERY_VOLTAGE, &params(&[0x0f, 0x3c, 0x00])),
            Some(Battery {
                percent: 70,
                charging: false
            })
        );
        // 0x1036 = 4150 mV, bit 7 des drapeaux → en charge, 100 %.
        assert_eq!(
            parse_battery(feature::BATTERY_VOLTAGE, &params(&[0x10, 0x36, 0x80])),
            Some(Battery {
                percent: 100,
                charging: true
            })
        );
        assert_eq!(
            parse_battery(feature::BATTERY_VOLTAGE, &params(&[0, 0])),
            None
        );
    }

    #[test]
    fn courbe_de_decharge() {
        assert_eq!(percent_from_millivolts(4300), 100);
        assert_eq!(percent_from_millivolts(3800), 50);
        // À mi-chemin entre 3800 (50 %) et 3840 (60 %).
        assert_eq!(percent_from_millivolts(3820), 55);
        assert_eq!(percent_from_millivolts(3500), 0);
        assert_eq!(percent_from_millivolts(3000), 0);
        // La courbe ne remonte jamais quand la tension baisse.
        let mut previous = 100;
        for mv in (3000..=4300).rev().step_by(5) {
            let p = percent_from_millivolts(mv);
            assert!(p <= previous, "{mv} mV → {p} % > {previous} %");
            previous = p;
        }
    }
}
