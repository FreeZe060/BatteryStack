//! Batteries et pièces de rechange.
//!
//! Pour chaque appareil : sa batterie se remplace-t-elle, comment, avec
//! quelle référence ? Un petit catalogue de faits vérifiés (sources en
//! commentaire), et pour le reste une réponse honnête par type d'appareil
//! avec une recherche iFixit toute prête.
//!
//! On n'invente jamais de référence : un champ inconnu reste vide et
//! l'interface le dit.
//!
//! Les liens s'ouvrent par [`open_part_link`], qui construit l'adresse
//! lui-même à partir de l'appareil : la page ne peut pas faire ouvrir
//! n'importe quelle adresse.

use crate::sources::DeviceKind;
use serde::Serialize;
use tauri::{AppHandle, Manager};

/// Ce que l'utilisateur peut faire de sa batterie.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Replace {
    /// Piles ou batterie amovible, sans outil.
    Removable,
    /// Batterie interne, mais un guide pas à pas existe.
    Diy,
    /// Batterie interne non prévue pour l'utilisateur : passer par la marque.
    Service,
    /// On ne sait pas.
    Unknown,
}

/// Une fiche du catalogue (textes en français et en anglais).
#[derive(Debug, Clone, Copy)]
pub struct Entry {
    pub replace: Replace,
    /// Référence de la batterie, si elle est connue avec certitude.
    pub reference: Option<&'static str>,
    pub spec: Option<(&'static str, &'static str)>,
    /// Difficulté et durée du guide.
    pub effort: Option<(&'static str, &'static str)>,
    pub guide: Option<&'static str>,
    pub part: Option<&'static str>,
    pub note: (&'static str, &'static str),
}

const NONE: Entry = Entry {
    replace: Replace::Unknown,
    reference: None,
    spec: None,
    effort: None,
    guide: None,
    part: None,
    note: ("", ""),
};

/// Le catalogue : identifiant d'appareil (ou source) → fiche.
pub fn catalog(id: &str, source: &str) -> Option<Entry> {
    // Toutes les manettes Xbox sans fil : 2 piles AA (ou le kit Play & Charge).
    if source == "xbox" {
        return Some(Entry {
            replace: Replace::Removable,
            spec: Some(("2 piles AA ou accus AA", "2 AA batteries or AA rechargeables")),
            note: (
                "Trappe au dos de la manette, sans outil. Le kit Play & Charge de Microsoft la remplace par une batterie rechargeable.",
                "Door on the back, no tools. Microsoft's Play & Charge Kit swaps them for a rechargeable pack.",
            ),
            ..NONE
        });
    }
    let entry = match id {
        // iFixit : batterie IF460-021-2 (modèle LIP1708, 3,65 V), CFI-ZCT1W
        // V1 et V2, « Moderate », 15-30 min.
        "playstation:dualsense" => Entry {
            replace: Replace::Diy,
            reference: Some("LIP1708"),
            spec: Some(("Li-ion 3,65 V", "Li-ion 3.65 V")),
            effort: Some(("Moyen, 15 à 30 min", "Moderate, 15-30 min")),
            guide: Some("https://www.ifixit.com/Guide/DualSense+Controller+v2+Battery+Replacement/154702"),
            part: Some("https://www.ifixit.com/products/playstation-dualsense-controller-battery"),
            note: (
                "Quatre vis et quelques clips. Débranche la batterie avant de toucher à la carte.",
                "Four screws and a few clips. Unplug the battery before touching the board.",
            ),
        },
        "playstation:dualsense-edge" => Entry {
            replace: Replace::Diy,
            guide: Some("https://www.ifixit.com/Guide/DualSense+Edge+Battery+Replacement/160751"),
            note: (
                "Guide iFixit disponible ; Sony ne publie pas la référence de la batterie.",
                "iFixit guide available; Sony doesn't publish the battery part number.",
            ),
            ..NONE
        },
        // iFixit : guides DualShock 4 selon la version (CUH-ZCT2 ici).
        "playstation:dualshock-4" => Entry {
            replace: Replace::Diy,
            guide: Some("https://www.ifixit.com/Guide/DualShock+4+CUH-ZCT2+Battery+Replacement/138739"),
            note: (
                "La batterie dépend de la version de la carte (JDM-0xx, visible une fois ouverte) : vérifie-la avant de commander.",
                "The battery depends on the board version (JDM-0xx, visible once open): check it before ordering.",
            ),
            ..NONE
        },
        // Ni guide iFixit ni référence publiée par Razer pour ce modèle
        // (recherche du 2026-12-07).
        "razer:naga-v3-pro" => Entry {
            replace: Replace::Service,
            spec: Some(("Li-ion interne", "Internal Li-ion")),
            note: (
                "Razer ne publie ni référence ni guide pour la changer. Sous garantie, passe par le support Razer ; après, une batterie compatible se trouve d'après ses dimensions et son connecteur, une fois la souris ouverte.",
                "Razer publishes no part number or guide for it. Under warranty, go through Razer support; after that, a compatible cell can be found by its size and connector once the mouse is open.",
            ),
            ..NONE
        },
        "hyperx:cloud-alpha-wireless" => Entry {
            replace: Replace::Service,
            spec: Some(("Li-polymère 3,7 V interne", "Internal 3.7 V Li-polymer")),
            note: (
                "HyperX ne publie pas de référence. Des batteries compatibles existent, mais vérifie le connecteur dans l'oreillette avant d'en commander une.",
                "HyperX doesn't publish a part number. Compatible cells exist, but check the connector inside the ear cup before ordering one.",
            ),
            ..NONE
        },
        _ => return None,
    };
    Some(entry)
}

/// Réponse par défaut selon le type d'appareil.
fn by_kind(kind: DeviceKind) -> Entry {
    let note = match kind {
        DeviceKind::Mouse => (
            "Les souris sans fil ont presque toujours une petite batterie interne, branchée sur la carte : remplaçable avec un tournevis et un peu de patience, en reprenant la même tension et les mêmes dimensions.",
            "Wireless mice almost always have a small internal battery plugged into the board: replaceable with a screwdriver and some patience, matching voltage and size.",
        ),
        DeviceKind::Headset => (
            "Dans un casque, la batterie se cache dans une oreillette : on l'atteint en retirant le coussinet. Note sa tension, sa capacité et son connecteur avant d'en commander une.",
            "In a headset, the battery hides in an ear cup, behind the cushion. Note its voltage, capacity and connector before ordering one.",
        ),
        DeviceKind::Keyboard => (
            "Les claviers sans fil ont soit des piles, soit une batterie interne sous la plaque : regarde sous le clavier avant de l'ouvrir.",
            "Wireless keyboards use either batteries or an internal pack under the plate: check underneath before opening it.",
        ),
        DeviceKind::Controller => (
            "Beaucoup de manettes ont des guides de remplacement sur iFixit. Regarde aussi s'il y a une trappe à piles au dos.",
            "Many controllers have replacement guides on iFixit. Also check for a battery door on the back.",
        ),
        DeviceKind::Other => (
            "Cherche le modèle exact sur iFixit : la plupart des appareils courants y ont un guide.",
            "Look up the exact model on iFixit: most common devices have a guide there.",
        ),
    };
    Entry { note, ..NONE }
}

/// La fiche envoyée au front.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PartsView {
    pub replace: Replace,
    pub reference: Option<String>,
    pub spec: Option<String>,
    pub effort: Option<String>,
    pub has_guide: bool,
    pub has_part: bool,
    pub note: String,
    /// Faits venant du catalogue (sinon : conseils par type d'appareil).
    pub known_model: bool,
}

pub fn view(id: &str, source: &str, kind: DeviceKind) -> PartsView {
    let (entry, known_model) = match catalog(id, source) {
        Some(e) => (e, true),
        None => (by_kind(kind), false),
    };
    let tr = |(fr, en): (&'static str, &'static str)| crate::i18n::tr(fr, en).to_string();
    PartsView {
        replace: entry.replace,
        reference: entry.reference.map(str::to_string),
        spec: entry.spec.map(tr),
        effort: entry.effort.map(tr),
        has_guide: entry.guide.is_some(),
        has_part: entry.part.is_some(),
        note: tr(entry.note),
        known_model,
    }
}

/// Adresse d'une recherche iFixit pour un appareil.
pub fn search_url(name: &str) -> String {
    let query: String = format!("{name} battery")
        .chars()
        .map(|c| match c {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '-' | '.' => c.to_string(),
            ' ' => "+".to_string(),
            other => {
                let mut buf = [0u8; 4];
                other
                    .encode_utf8(&mut buf)
                    .bytes()
                    .map(|b| format!("%{b:02X}"))
                    .collect()
            }
        })
        .collect();
    format!("https://www.ifixit.com/Search?query={query}")
}

/// La fiche de rechange d'un appareil connu.
#[tauri::command]
pub fn get_parts(app: AppHandle, id: String) -> Option<PartsView> {
    let known = app.state::<crate::state::AppState>().known_devices();
    let device = known.iter().find(|k| k.device.id == id)?;
    Some(view(&id, &device.device.source, device.device.kind))
}

/// Ouvre le guide, la pièce ou une recherche iFixit pour un appareil.
/// `which` : `"guide"`, `"part"` ou `"search"`.
#[tauri::command]
pub async fn open_part_link(app: AppHandle, id: String, which: String) -> Result<(), String> {
    let known = app.state::<crate::state::AppState>().known_devices();
    let device = known
        .iter()
        .find(|k| k.device.id == id)
        .ok_or("appareil inconnu")?;
    let entry = catalog(&id, &device.device.source);
    let url = match which.as_str() {
        "guide" => entry.and_then(|e| e.guide).map(str::to_string),
        "part" => entry.and_then(|e| e.part).map(str::to_string),
        "search" => Some(search_url(&device.device.name)),
        _ => None,
    }
    .ok_or("lien indisponible")?;
    crate::contribute::open_url(&url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_manettes_xbox_prennent_des_piles() {
        let v = view("xbox:0123", "xbox", DeviceKind::Controller);
        assert_eq!(v.replace, Replace::Removable);
        assert!(v.known_model);
    }

    #[test]
    fn la_dualsense_a_sa_reference_et_son_guide() {
        let v = view(
            "playstation:dualsense",
            "playstation",
            DeviceKind::Controller,
        );
        assert_eq!(v.replace, Replace::Diy);
        assert_eq!(v.reference.as_deref(), Some("LIP1708"));
        assert!(v.has_guide && v.has_part);
    }

    #[test]
    fn un_modele_inconnu_recoit_des_conseils_sans_reference() {
        let v = view("bluetooth:abc", "bluetooth", DeviceKind::Headset);
        assert_eq!(v.replace, Replace::Unknown);
        assert!(!v.known_model && v.reference.is_none() && !v.has_guide);
        assert!(!v.note.is_empty());
    }

    #[test]
    fn tous_les_liens_du_catalogue_sont_en_https_chez_ifixit() {
        for id in [
            "playstation:dualsense",
            "playstation:dualsense-edge",
            "playstation:dualshock-4",
            "razer:naga-v3-pro",
            "hyperx:cloud-alpha-wireless",
        ] {
            let e = catalog(id, "").unwrap();
            for url in [e.guide, e.part].into_iter().flatten() {
                assert!(url.starts_with("https://www.ifixit.com/"), "{url}");
            }
        }
    }

    #[test]
    fn la_recherche_est_encodee() {
        assert_eq!(
            search_url("Razer Naga V3 Pro"),
            "https://www.ifixit.com/Search?query=Razer+Naga+V3+Pro+battery"
        );
        assert_eq!(
            search_url("Écouteurs & co"),
            "https://www.ifixit.com/Search?query=%C3%89couteurs+%26+co+battery"
        );
    }
}
