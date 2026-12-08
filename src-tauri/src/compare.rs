//! Comparateur d'autonomie : partager sa mesure avec la base participative.
//!
//! Chaque BatteryStack mesure l'autonomie réelle de ses appareils, mois par
//! mois (voir `health.rs`). Mises en commun, ces mesures répondent à une
//! question qu'aucune fiche produit ne règle : « combien de temps ce casque
//! tient-il vraiment, chez des gens qui s'en servent ? ».
//!
//! ## Sans serveur
//!
//! Même principe que le signalement d'appareil (`contribute.rs`) :
//!
//! 1. L'appli ouvre une issue GitHub préremplie (modèle
//!    `.github/ISSUE_TEMPLATE/autonomy-report.yml`). L'utilisateur relit,
//!    peut corriger le nom du modèle, et l'envoie lui-même : rien ne part
//!    sans lui.
//! 2. Le workflow « Site » relit toutes les issues étiquetées `autonomy`
//!    (`scripts/autonomy.mjs`), garde une mesure par compte et par modèle,
//!    et publie la synthèse sur GitHub Pages : `data/autonomy.json`.
//! 3. L'écran « Comparer » des réglages télécharge ce fichier, seulement
//!    quand on l'ouvre.
//!
//! ## Ce qui part
//!
//! Le nom du modèle, son type, la source (« razer », « bluetooth »…) et
//! trois nombres : heures par charge complète, mois mesurés, heures d'usage
//! mesurées, plus la santé si elle est connue. Pas d'identifiant d'appareil,
//! pas de date, pas d'historique détaillé.
//!
//! La logique est pure et testée ; seule la commande `share_autonomy`
//! (dans `commands.rs`) ouvre le navigateur.

use crate::contribute::{encode, Env, NEW_ISSUE_URL};
use crate::health::Month;
use crate::sources::DeviceKind;
use std::collections::BTreeMap;

/// Modèle d'issue dédié, dont les champs portent les `id` remplis ici.
pub const TEMPLATE: &str = "autonomy-report.yml";
/// Version du bloc envoyé. Le script d'agrégation refuse les autres :
/// changer le format = monter ce numéro et le gérer dans `autonomy.mjs`.
pub const FORMAT: u32 = 1;
/// On met en commun les derniers mois mesurés, pas toute la vie de
/// l'appareil : c'est l'autonomie d'aujourd'hui qui intéresse un acheteur.
const POOLED_MONTHS: usize = 3;
/// Longueur maximale du nom envoyé, en caractères.
const MAX_NAME: usize = 64;

/// Une mesure prête à partager.
#[derive(Debug, Clone, PartialEq)]
pub struct Share {
    pub model: String,
    pub kind: DeviceKind,
    pub source: String,
    /// Autonomie par charge complète, en heures, sur les derniers mois.
    pub hours: f64,
    /// Mois mesurés dans ce calcul (1 à 3).
    pub months: usize,
    /// Heures d'usage derrière ce calcul.
    pub used_hours: f64,
    /// Santé en %, si au moins deux mois sont mesurés.
    pub health: Option<u8>,
    /// Lignes ajoutées par d'autres fonctions (version de firmware et
    /// autonomie mesurée sur cette version, voir `fw_alerts.rs`).
    pub extra: Vec<String>,
}

/// Prépare la mesure d'un appareil à partir de son registre de santé.
/// `None` tant qu'aucun mois n'est assez rempli (5 h d'usage, 20 % perdus).
pub fn share_for(
    name: &str,
    kind: DeviceKind,
    source: &str,
    months: &BTreeMap<String, Month>,
    health: Option<u8>,
) -> Option<Share> {
    // Les mois sont rangés par clé « AAAA-MM » : l'ordre est chronologique.
    let measured: Vec<&Month> = months
        .values()
        .filter(|m| m.hours_per_charge().is_some())
        .collect();
    let recent = &measured[measured.len().saturating_sub(POOLED_MONTHS)..];
    // Un seul mois long pèse plus qu'un mois court : on additionne avant de
    // diviser, plutôt que de faire la moyenne des autonomies mensuelles.
    let pooled = recent
        .iter()
        .fold(Month::default(), |acc, m| Month(acc.0 + m.0, acc.1 + m.1));
    let hours = pooled.hours_per_charge()?;
    let model = clean_name(name);
    if model.is_empty() {
        return None;
    }
    Some(Share {
        model,
        kind,
        source: source.to_string(),
        hours: round1(hours),
        months: recent.len(),
        used_hours: round1(pooled.1 as f64 / 3600.0),
        health,
        extra: Vec::new(),
    })
}

/// Le bloc lu par `scripts/autonomy.mjs`. Une clé par ligne, en anglais,
/// pour qu'il reste lisible par n'importe qui dans l'issue.
pub fn report_text(share: &Share) -> String {
    let mut lines = vec![
        format!("batterystack-autonomy: {FORMAT}"),
        format!("model: {}", share.model),
        format!("kind: {}", kind_code(share.kind)),
        format!("source: {}", share.source),
        format!("hours_per_charge: {:.1}", share.hours),
        format!("months: {}", share.months),
        format!("used_hours: {:.1}", share.used_hours),
    ];
    if let Some(health) = share.health {
        lines.push(format!("health: {health}"));
    }
    lines.extend(share.extra.iter().cloned());
    lines.join("\n")
}

/// L'adresse de l'issue préremplie.
pub fn issue_url(share: &Share, env: &Env) -> String {
    let title = format!(
        "[Autonomy] {} — {:.0} h per charge",
        share.model, share.hours
    );
    let report = report_text(share);
    let fields = [
        ("template", TEMPLATE),
        ("title", title.as_str()),
        ("device", share.model.as_str()),
        ("report", report.as_str()),
        ("version", env.app_version.as_str()),
    ];
    let query: Vec<String> = fields
        .iter()
        .map(|(key, value)| format!("{key}={}", encode(value)))
        .collect();
    format!("{NEW_ISSUE_URL}?{}", query.join("&"))
}

/// Même texte que le `#[serde(rename_all = "camelCase")]` de `DeviceKind`.
fn kind_code(kind: DeviceKind) -> &'static str {
    match kind {
        DeviceKind::Headset => "headset",
        DeviceKind::Mouse => "mouse",
        DeviceKind::Keyboard => "keyboard",
        DeviceKind::Controller => "controller",
        DeviceKind::Other => "other",
    }
}

/// Une ligne, sans caractère de contrôle ni « : » qui casserait le bloc,
/// et pas trop longue.
fn clean_name(name: &str) -> String {
    let flat: String = name
        .chars()
        .map(|c| if c.is_control() || c == ':' { ' ' } else { c })
        .collect();
    let words: Vec<&str> = flat.split_whitespace().collect();
    words.join(" ").chars().take(MAX_NAME).collect()
}

fn round1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env() -> Env {
        Env {
            app_version: "0.4.0".into(),
            windows: String::new(),
        }
    }

    /// Un mois de `percent` % perdus en `hours` heures.
    fn month(percent: u32, hours: u64) -> Month {
        Month(percent, hours * 3600)
    }

    fn months(list: &[(&str, Month)]) -> BTreeMap<String, Month> {
        list.iter().map(|(k, m)| (k.to_string(), *m)).collect()
    }

    #[test]
    fn rien_a_partager_sans_mois_mesure() {
        let m = months(&[("2026-12", month(10, 3))]);
        assert!(share_for("Naga", DeviceKind::Mouse, "razer", &m, None).is_none());
        assert!(share_for("Naga", DeviceKind::Mouse, "razer", &BTreeMap::new(), None).is_none());
    }

    #[test]
    fn additionne_les_trois_derniers_mois_mesures() {
        let m = months(&[
            // Trop ancien : hors du calcul.
            ("2026-08", month(100, 10)),
            ("2026-09", month(200, 100)),
            // Pas assez rempli : ignoré.
            ("2026-10", month(5, 1)),
            ("2026-11", month(100, 60)),
            ("2026-12", month(100, 40)),
        ]);
        let share = share_for(
            "Razer Naga V3 Pro",
            DeviceKind::Mouse,
            "razer",
            &m,
            Some(97),
        )
        .unwrap();
        // (100 + 60 + 40) h pour 400 % → 50 h par charge.
        assert_eq!(share.hours, 50.0);
        assert_eq!(share.months, 3);
        assert_eq!(share.used_hours, 200.0);
        assert_eq!(share.health, Some(97));
    }

    #[test]
    fn le_nom_est_nettoye() {
        let m = months(&[("2026-12", month(50, 20))]);
        let share = share_for(
            "  Casque\n de: Tim\t",
            DeviceKind::Headset,
            "bluetooth",
            &m,
            None,
        );
        assert_eq!(share.unwrap().model, "Casque de Tim");
        let long = "x".repeat(200);
        let share = share_for(&long, DeviceKind::Other, "bluetooth", &m, None).unwrap();
        assert_eq!(share.model.chars().count(), MAX_NAME);
        assert!(share_for(" \n ", DeviceKind::Other, "bluetooth", &m, None).is_none());
    }

    #[test]
    fn le_bloc_est_lisible_et_stable() {
        let m = months(&[("2026-12", month(50, 20))]);
        let share = share_for(
            "HyperX Cloud Alpha Wireless",
            DeviceKind::Headset,
            "hyperx",
            &m,
            None,
        )
        .unwrap();
        assert_eq!(
            report_text(&share),
            "batterystack-autonomy: 1\n\
             model: HyperX Cloud Alpha Wireless\n\
             kind: headset\n\
             source: hyperx\n\
             hours_per_charge: 40.0\n\
             months: 1\n\
             used_hours: 20.0"
        );
    }

    #[test]
    fn les_lignes_en_plus_suivent_le_bloc() {
        let m = months(&[("2026-12", month(50, 20))]);
        let mut share = share_for("Naga", DeviceKind::Mouse, "razer", &m, None).unwrap();
        share.extra = vec!["firmware: 1.04".into(), "firmware_hours: 38.0".into()];
        assert!(
            report_text(&share).ends_with("used_hours: 20.0\nfirmware: 1.04\nfirmware_hours: 38.0")
        );
    }

    #[test]
    fn l_adresse_vise_le_bon_modele_d_issue() {
        let m = months(&[("2026-12", month(50, 20))]);
        let share = share_for("Naga V3 Pro", DeviceKind::Mouse, "razer", &m, Some(90)).unwrap();
        let url = issue_url(&share, &env());
        assert!(crate::contribute::is_issue_url(&url));
        assert!(url.contains("template=autonomy-report.yml"));
        assert!(url.contains("device=Naga%20V3%20Pro"));
        assert!(url.contains("health%3A%2090"));
        assert!(url.contains("version=0.4.0"));
    }
}
