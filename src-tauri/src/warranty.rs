//! Garantie : l'utilisateur indique la date d'achat d'un appareil (et la
//! durée de sa garantie, 2 ans par défaut, la garantie légale en Europe), et
//! BatteryStack le prévient avant la fin si la batterie s'use anormalement.
//!
//! ## Usure anormale
//!
//! Une batterie lithium perd en général moins de 10 points de santé par an.
//! Santé attendue à un âge donné : `100 − 10 × années`. On parle d'usure
//! anormale quand la santé mesurée (`health.rs`) est plus de 5 points
//! sous l'attendu : à 1 an, sous 85 % ; à 2 ans, sous 75 %.
//!
//! ## L'alerte
//!
//! Dans les 60 derniers jours de garantie, si l'usure est anormale : une
//! notification, une seule par appareil et par date de fin (gardée dans
//! `warranty.json`, pour ne pas la répéter à chaque lancement).
//!
//! Les dates sont des jours civils `"AAAA-MM-JJ"`. Tout est pur et testé,
//! sauf `load` et `save`.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

/// Durée de garantie par défaut : 24 mois.
pub const DEFAULT_MONTHS: u8 = 24;
/// Points de santé perdus par an, en usage normal.
const NORMAL_LOSS_PER_YEAR: f64 = 10.0;
/// Marge avant de parler d'usure anormale.
const MARGIN: f64 = 5.0;
/// On prévient dans les 60 derniers jours.
pub const WARN_DAYS: i64 = 60;

const FILE_NAME: &str = "warranty.json";

/// Achat d'un appareil, enregistré dans les réglages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Purchase {
    /// `"2025-11-28"`.
    pub date: String,
    /// Durée de la garantie en mois.
    #[serde(default = "default_months")]
    pub warranty_months: u8,
}

fn default_months() -> u8 {
    DEFAULT_MONTHS
}

/// État de la garantie d'un appareil, envoyé au front (`get_warranties`).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WarrantyView {
    /// Dernier jour de garantie, `"2027-11-28"`.
    pub end_date: String,
    /// Jours restants (négatif : terminée depuis).
    pub days_left: i64,
    /// Santé attendue à cet âge, en %.
    pub expected_health: u8,
    /// Santé mesurée, si on la connaît.
    pub health: Option<u8>,
    /// `true` : usure anormale ; `None` tant que la santé est inconnue.
    pub abnormal: Option<bool>,
    /// Dans les 60 derniers jours, usure anormale : il faut agir.
    pub act_now: bool,
}

/// Jours depuis le 1er janvier 1970 d'une date civile.
/// Algorithme « days_from_civil » de Howard Hinnant (domaine public).
pub fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from(month);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Date civile d'un nombre de jours depuis le 1er janvier 1970.
pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

/// Lit `"AAAA-MM-JJ"`. `None` si la date n'existe pas (31 février…).
pub fn parse_date(text: &str) -> Option<(i64, u32, u32)> {
    let mut parts = text.trim().splitn(3, '-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: u32 = parts.next()?.parse().ok()?;
    let day: u32 = parts.next()?.parse().ok()?;
    if !(1..=12).contains(&month) || day == 0 {
        return None;
    }
    // Aller-retour : une date qui n'existe pas ne retombe pas sur elle-même.
    let back = civil_from_days(days_from_civil(year, month, day));
    (back == (year, month, day)).then_some(back)
}

pub fn format_date((year, month, day): (i64, u32, u32)) -> String {
    format!("{year:04}-{month:02}-{day:02}")
}

/// Ajoute des mois à une date. Le jour est ramené au dernier du mois si
/// besoin (31 janvier + 1 mois = 28 ou 29 février).
fn add_months((year, month, day): (i64, u32, u32), months: u32) -> (i64, u32, u32) {
    let index = year * 12 + i64::from(month - 1) + i64::from(months);
    let (y, m) = (index.div_euclid(12), index.rem_euclid(12) as u32 + 1);
    let next = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    let last_day = (days_from_civil(next.0, next.1, 1) - days_from_civil(y, m, 1)) as u32;
    (y, m, day.min(last_day))
}

/// État de la garantie à la date `today` (jours depuis 1970). `None` si la
/// date d'achat est illisible.
pub fn status(purchase: &Purchase, health: Option<u8>, today: i64) -> Option<WarrantyView> {
    let bought = parse_date(&purchase.date)?;
    let end = add_months(bought, u32::from(purchase.warranty_months));
    let days_left = days_from_civil(end.0, end.1, end.2) - today;
    let age_years = (today - days_from_civil(bought.0, bought.1, bought.2)).max(0) as f64 / 365.25;
    let expected = (100.0 - NORMAL_LOSS_PER_YEAR * age_years).clamp(0.0, 100.0);
    let abnormal = health.map(|h| f64::from(h) < expected - MARGIN);
    Some(WarrantyView {
        end_date: format_date(end),
        days_left,
        expected_health: expected.round() as u8,
        health,
        abnormal,
        act_now: abnormal == Some(true) && (0..=WARN_DAYS).contains(&days_left),
    })
}

/// Clé d'une alerte déjà envoyée : un appareil et une date de fin. Changer
/// la date d'achat donne une nouvelle clé, donc une nouvelle alerte.
pub fn alert_key(id: &str, view: &WarrantyView) -> String {
    format!("{id}@{}", view.end_date)
}

/// Les alertes déjà envoyées.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sent {
    #[serde(default)]
    pub notified: Vec<String>,
}

fn warranty_path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join(FILE_NAME))
}

pub fn load(app: &AppHandle) -> Sent {
    warranty_path(app)
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default()
}

pub fn save(app: &AppHandle, sent: &Sent) {
    let Some(path) = warranty_path(app) else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_string(sent) {
        let _ = std::fs::write(path, json);
    }
}

/// « 28 novembre 2027 » / « November 28, 2027 », pour la notification.
pub fn long_date(date: &str, french: bool) -> String {
    const FR: [&str; 12] = [
        "janvier",
        "février",
        "mars",
        "avril",
        "mai",
        "juin",
        "juillet",
        "août",
        "septembre",
        "octobre",
        "novembre",
        "décembre",
    ];
    const EN: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let Some((y, m, d)) = parse_date(date) else {
        return date.to_string();
    };
    let i = (m - 1) as usize;
    if french {
        let day = if d == 1 {
            "1er".to_string()
        } else {
            d.to_string()
        };
        format!("{day} {} {y}", FR[i])
    } else {
        format!("{} {d}, {y}", EN[i])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(text: &str) -> i64 {
        let (y, m, d) = parse_date(text).unwrap();
        days_from_civil(y, m, d)
    }

    fn bought(date: &str) -> Purchase {
        Purchase {
            date: date.into(),
            warranty_months: 24,
        }
    }

    #[test]
    fn dates_aller_retour() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(day("2024-02-29")), (2024, 2, 29));
        assert_eq!(parse_date("2026-02-29"), None);
        assert_eq!(parse_date("2026-13-01"), None);
        assert_eq!(parse_date("n'importe quoi"), None);
    }

    #[test]
    fn fin_de_garantie() {
        let v = status(&bought("2025-12-07"), None, day("2026-12-07")).unwrap();
        assert_eq!(v.end_date, "2027-12-07");
        assert_eq!(v.days_left, 365);
        // 31 janvier + 1 mois : dernier jour de février.
        assert_eq!(add_months((2025, 1, 31), 1), (2025, 2, 28));
        assert_eq!(add_months((2025, 11, 15), 3), (2026, 2, 15));
    }

    #[test]
    fn usure_normale_et_anormale() {
        // 1 an : 90 % attendus, anormal sous 85 %.
        let today = day("2026-12-07");
        let normal = status(&bought("2025-12-07"), Some(88), today).unwrap();
        assert_eq!(normal.expected_health, 90);
        assert_eq!(normal.abnormal, Some(false));
        let worn = status(&bought("2025-12-07"), Some(80), today).unwrap();
        assert_eq!(worn.abnormal, Some(true));
        // Pas encore 60 jours avant la fin : on ne presse pas.
        assert!(!worn.act_now);
        let unknown = status(&bought("2025-12-07"), None, today).unwrap();
        assert_eq!(unknown.abnormal, None);
    }

    #[test]
    fn alerte_dans_les_60_derniers_jours() {
        let p = bought("2025-01-10");
        // Fin le 2027-01-10 ; 34 jours avant, usure anormale.
        let v = status(&p, Some(70), day("2026-12-07")).unwrap();
        assert_eq!(v.days_left, 34);
        assert!(v.act_now);
        // Usure normale : pas d'alerte.
        assert!(!status(&p, Some(85), day("2026-12-07")).unwrap().act_now);
        // Garantie finie : trop tard pour agir.
        assert!(!status(&p, Some(70), day("2027-02-01")).unwrap().act_now);
    }

    #[test]
    fn la_cle_change_avec_la_date() {
        let a = status(&bought("2025-01-10"), None, 0).unwrap();
        let b = status(&bought("2025-02-10"), None, 0).unwrap();
        assert_ne!(alert_key("s", &a), alert_key("s", &b));
    }

    #[test]
    fn date_en_toutes_lettres() {
        assert_eq!(long_date("2027-03-01", true), "1er mars 2027");
        assert_eq!(long_date("2027-03-12", false), "March 12, 2027");
    }

    #[test]
    fn duree_par_defaut() {
        let p: Purchase = serde_json::from_str(r#"{ "date": "2025-01-10" }"#).unwrap();
        assert_eq!(p.warranty_months, 24);
    }
}
