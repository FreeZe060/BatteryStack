//! Rapport de fin de semaine : « Cette semaine : 18 h d'utilisation, ta
//! souris a tenu 3,2 jours par charge ».
//!
//! Tout se calcule sur l'historique de 7 jours (`history.rs`) :
//!
//! - **temps d'utilisation** : le temps où l'appareil était allumé, c'est-à-
//!   dire entre deux points à moins de 40 minutes d'écart (l'historique
//!   ajoute un point au moins toutes les 30 minutes tant que l'appareil
//!   répond) ;
//! - **jours par charge** : pourcentages perdus sur batterie dans la semaine,
//!   ramenés à une journée, puis 100 ÷ cette perte par jour. Ce sont des
//!   jours du calendrier (nuits comprises), comme on le dit naturellement ;
//! - **recharges** : nombre de mises en charge.
//!
//! Le dimanche à partir de 19 h (heure de Windows), une notification
//! résume la semaine, une seule fois par semaine (date du dernier envoi dans
//! `report.json`). Le réglage « Rapport du dimanche soir » la coupe. La
//! section « Cette semaine » des réglages montre les mêmes chiffres.
//!
//! La logique est pure et testée ; `local_now`, `load_last` et `save_last`
//! touchent au système.

use crate::history::Sample;
use crate::sources::DeviceKind;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

/// Écart maximal entre deux points d'un appareil resté allumé.
const ON_GAP_SECS: u64 = 40 * 60;
/// Fenêtre du rapport.
const WEEK_SECS: u64 = 7 * 24 * 3600;
const DAY_SECS: f64 = 24.0 * 3600.0;
/// Heure (locale) du dimanche à partir de laquelle on envoie le rapport.
pub const SEND_HOUR: u8 = 19;

const FILE_NAME: &str = "report.json";

/// La semaine d'un appareil, envoyée au front (`get_week_report`).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceWeek {
    pub id: String,
    /// Heures où l'appareil était allumé.
    pub used_hours: f64,
    /// Jours (du calendrier) qu'une charge complète a tenu, au rythme de
    /// la semaine. `None` sans assez de mesures (2 jours, 10 % perdus).
    pub days_per_charge: Option<f64>,
    /// Mises en charge dans la semaine.
    pub charges: u32,
}

/// Calcule la semaine d'un appareil. `None` s'il n'a servi à rien.
pub fn device_week(id: &str, samples: &[Sample], now: u64) -> Option<DeviceWeek> {
    let from = now.saturating_sub(WEEK_SECS);
    let mut used = 0u64;
    let mut dropped = 0u32;
    let mut charges = 0u32;
    let mut first: Option<u64> = None;
    for pair in samples.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if a.time() < from {
            continue;
        }
        first.get_or_insert(a.time());
        let dt = b.time().saturating_sub(a.time());
        if dt <= ON_GAP_SECS {
            used += dt;
        }
        if b.charging() && !a.charging() {
            charges += 1;
        }
        // Perte sur batterie, quel que soit l'écart : la nuit éteinte compte
        // aussi (une souris en veille se vide un peu), c'est le but des
        // « jours par charge ».
        if !a.charging() && !b.charging() && b.percent() < a.percent() {
            dropped += u32::from(a.percent() - b.percent());
        }
    }
    let first = first?;
    if used == 0 {
        return None;
    }
    let span_days = now.saturating_sub(first) as f64 / DAY_SECS;
    let days_per_charge =
        (span_days >= 2.0 && dropped >= 10).then(|| 100.0 / (f64::from(dropped) / span_days));
    Some(DeviceWeek {
        id: id.to_string(),
        used_hours: used as f64 / 3600.0,
        days_per_charge,
        charges,
    })
}

/// Un appareil du rapport avec ce qu'il faut pour le nommer.
pub struct Named<'a> {
    pub week: &'a DeviceWeek,
    pub name: &'a str,
    pub kind: DeviceKind,
}

/// « ta souris », « ton casque »… ou son nom s'il y en a deux du même type.
fn designation(device: &Named, kinds: &[DeviceKind], french: bool) -> String {
    if kinds.iter().filter(|k| **k == device.kind).count() > 1 {
        return device.name.to_string();
    }
    let word = match (device.kind, french) {
        (DeviceKind::Mouse, true) => "ta souris",
        (DeviceKind::Headset, true) => "ton casque",
        (DeviceKind::Keyboard, true) => "ton clavier",
        (DeviceKind::Controller, true) => "ta manette",
        (DeviceKind::Other, true) => "ton appareil",
        (DeviceKind::Mouse, false) => "your mouse",
        (DeviceKind::Headset, false) => "your headset",
        (DeviceKind::Keyboard, false) => "your keyboard",
        (DeviceKind::Controller, false) => "your controller",
        (DeviceKind::Other, false) => "your device",
    };
    word.to_string()
}

/// « 3,2 jours », « 1 jour » ; en anglais « 3.2 days », « 1 day ».
pub fn format_days(days: f64, french: bool) -> String {
    let rounded = (days * 10.0).round() / 10.0;
    let number = if rounded.fract() == 0.0 {
        format!("{rounded:.0}")
    } else if french {
        format!("{rounded:.1}").replace('.', ",")
    } else {
        format!("{rounded:.1}")
    };
    // En français, singulier jusqu'à 2 (exclu) ; en anglais, seulement 1.
    let plural = if french {
        rounded >= 2.0
    } else {
        rounded != 1.0
    };
    match (french, plural) {
        (true, true) => format!("{number} jours"),
        (true, false) => format!("{number} jour"),
        (false, true) => format!("{number} days"),
        (false, false) => format!("{number} day"),
    }
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Titre et texte de la notification. `devices` : du plus utilisé au moins
/// utilisé. `None` si la semaine est trop vide pour en parler (moins d'une
/// heure d'utilisation).
pub fn notification(devices: &[Named], french: bool) -> Option<(String, String)> {
    let top = devices.first()?;
    let hours = top.week.used_hours.round() as u64;
    if hours == 0 {
        return None;
    }
    let kinds: Vec<DeviceKind> = devices.iter().map(|d| d.kind).collect();
    let mut body = if french {
        format!("{hours} h d'utilisation")
    } else {
        format!("{hours} h of use")
    };
    // Les appareils dont on connaît la tenue, trois au plus.
    let lasted: Vec<(String, String)> = devices
        .iter()
        .filter_map(|d| {
            let days = d.week.days_per_charge?;
            Some((designation(d, &kinds, french), format_days(days, french)))
        })
        .take(3)
        .collect();
    match lasted.split_first() {
        None => body.push('.'),
        Some(((who, days), rest)) => {
            body.push_str(". ");
            body.push_str(&capitalize(who));
            body.push_str(&if french {
                format!(" a tenu {days} par charge")
            } else {
                format!(" lasted {days} per charge")
            });
            for (who, days) in rest {
                body.push_str(&format!(", {who} {days}"));
            }
            body.push('.');
        }
    }
    let title = if french {
        "Ta semaine en batterie"
    } else {
        "Your week in batteries"
    };
    Some((title.to_string(), body))
}

/// Date et heure locales, juste ce qu'il faut pour savoir si c'est l'heure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTime {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    /// 0 = dimanche, comme Windows (`SYSTEMTIME.wDayOfWeek`).
    pub weekday: u8,
    pub hour: u8,
}

impl LocalTime {
    /// « 2026-12-06 » : la semaine dont on parle, notée par son dimanche.
    pub fn date_key(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// Faut-il envoyer le rapport maintenant ? Renvoie la clé de la semaine à
/// enregistrer après l'envoi.
pub fn due(now: LocalTime, last_sent: Option<&str>) -> Option<String> {
    if now.weekday != 0 || now.hour < SEND_HOUR {
        return None;
    }
    let key = now.date_key();
    (last_sent != Some(key.as_str())).then_some(key)
}

/// Heure locale de Windows.
#[cfg(windows)]
pub fn local_now() -> LocalTime {
    // SAFETY : GetLocalTime remplit une structure et ne peut pas échouer.
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    LocalTime {
        year: t.wYear,
        month: t.wMonth as u8,
        day: t.wDay as u8,
        weekday: t.wDayOfWeek as u8,
        hour: t.wHour as u8,
    }
}

/// Hors Windows (tests, outils) : l'heure UTC suffit.
#[cfg(not(windows))]
pub fn local_now() -> LocalTime {
    let secs = crate::history::now();
    let days = secs / 86_400;
    // 1er janvier 1970 : un jeudi (4).
    let weekday = ((days + 4) % 7) as u8;
    let (year, month, day) = civil_from_days(days as i64);
    LocalTime {
        year: year as u16,
        month,
        day,
        weekday,
        hour: ((secs % 86_400) / 3600) as u8,
    }
}

/// Date d'un nombre de jours depuis 1970 (algorithme de Howard Hinnant).
#[cfg(not(windows))]
fn civil_from_days(days: i64) -> (i64, u8, u8) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

/// Ce que contient `report.json`.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Saved {
    /// Dimanche du dernier rapport envoyé, ex. « 2026-12-06 ».
    last_sent: Option<String>,
}

fn report_path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join(FILE_NAME))
}

/// Date du dernier rapport envoyé.
pub fn load_last(app: &AppHandle) -> Option<String> {
    let json = std::fs::read_to_string(report_path(app)?).ok()?;
    serde_json::from_str::<Saved>(&json).ok()?.last_sent
}

pub fn save_last(app: &AppHandle, key: &str) {
    let Some(path) = report_path(app) else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let saved = Saved {
        last_sent: Some(key.to_string()),
    };
    if let Ok(json) = serde_json::to_string(&saved) {
        let _ = std::fs::write(path, json);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: u64 = 3600;
    const D: u64 = 24 * H;

    /// Une semaine type : chaque soir 3 h de jeu (un point toutes les
    /// 10 min, 1 % perdu par point), recharge quand on passe sous 20 %.
    fn week() -> (Vec<Sample>, u64) {
        let mut samples = Vec::new();
        let mut percent: u8 = 100;
        let mut charges = 0;
        for day in 0..7 {
            let start = day * D + 19 * H;
            for i in 0..=18 {
                samples.push(Sample(start + i * 600, percent, 0));
                if i < 18 {
                    percent -= 1;
                }
            }
            if percent < 20 {
                samples.push(Sample(start + 4 * H, percent, 1));
                percent = 100;
                samples.push(Sample(start + 6 * H, percent, 0));
                charges += 1;
            }
        }
        assert!(charges >= 1);
        (samples, 7 * D)
    }

    #[test]
    fn temps_d_utilisation_et_recharges() {
        let (samples, now) = week();
        let w = device_week("souris", &samples, now).unwrap();
        // 7 soirs de 3 h (les 2 h de charge, branchée, comptent aussi
        // si les points sont proches ; ici ils ne le sont pas).
        assert!((w.used_hours - 21.0).abs() < 0.01, "{}", w.used_hours);
        assert_eq!(w.charges, 1);
    }

    #[test]
    fn jours_par_charge() {
        let (samples, now) = week();
        let w = device_week("souris", &samples, now).unwrap();
        // 18 % par jour sur ~6,2 jours observés → ≈ 4,6 jours par charge.
        let days = w.days_per_charge.unwrap();
        assert!((4.0..5.5).contains(&days), "{days}");
    }

    #[test]
    fn rien_a_dire_sans_usage() {
        assert_eq!(device_week("s", &[], 7 * D), None);
        let lonely = [Sample(0, 80, 0), Sample(5 * H, 80, 0)];
        assert_eq!(device_week("s", &lonely, 7 * D), None);
    }

    #[test]
    fn les_points_de_plus_de_7_jours_sont_ignores() {
        let samples = [Sample(0, 80, 0), Sample(600, 79, 0)];
        assert_eq!(device_week("s", &samples, 8 * D), None);
    }

    #[test]
    fn jours_en_toutes_lettres() {
        assert_eq!(format_days(3.24, true), "3,2 jours");
        assert_eq!(format_days(1.0, true), "1 jour");
        assert_eq!(format_days(1.5, true), "1,5 jour");
        assert_eq!(format_days(3.24, false), "3.2 days");
        assert_eq!(format_days(1.0, false), "1 day");
        assert_eq!(format_days(2.0, false), "2 days");
    }

    fn named<'a>(week: &'a DeviceWeek, name: &'a str, kind: DeviceKind) -> Named<'a> {
        Named { week, name, kind }
    }

    fn dw(hours: f64, days: Option<f64>) -> DeviceWeek {
        DeviceWeek {
            id: "x".into(),
            used_hours: hours,
            days_per_charge: days,
            charges: 1,
        }
    }

    #[test]
    fn texte_de_la_notification() {
        let mouse = dw(18.2, Some(3.2));
        let headset = dw(12.0, Some(1.1));
        let devices = [
            named(&mouse, "Naga V3 Pro", DeviceKind::Mouse),
            named(&headset, "Cloud Alpha", DeviceKind::Headset),
        ];
        let (title, body) = notification(&devices, true).unwrap();
        assert_eq!(title, "Ta semaine en batterie");
        assert_eq!(
            body,
            "18 h d'utilisation. Ta souris a tenu 3,2 jours par charge, ton casque 1,1 jour."
        );
        let (_, body) = notification(&devices, false).unwrap();
        assert_eq!(
            body,
            "18 h of use. Your mouse lasted 3.2 days per charge, your headset 1.1 days."
        );
    }

    #[test]
    fn deux_appareils_du_meme_type_sont_nommes() {
        let a = dw(5.0, Some(2.0));
        let b = dw(3.0, Some(4.0));
        let devices = [
            named(&a, "Naga", DeviceKind::Mouse),
            named(&b, "Viper", DeviceKind::Mouse),
        ];
        let (_, body) = notification(&devices, true).unwrap();
        assert_eq!(
            body,
            "5 h d'utilisation. Naga a tenu 2 jours par charge, Viper 4 jours."
        );
    }

    #[test]
    fn semaine_vide_pas_de_notification() {
        let idle = dw(0.2, None);
        assert_eq!(
            notification(&[named(&idle, "Naga", DeviceKind::Mouse)], true),
            None
        );
        assert_eq!(notification(&[], true), None);
        let short = dw(4.0, None);
        let (_, body) = notification(&[named(&short, "Naga", DeviceKind::Mouse)], true).unwrap();
        assert_eq!(body, "4 h d'utilisation.");
    }

    fn at(weekday: u8, hour: u8) -> LocalTime {
        LocalTime {
            year: 2026,
            month: 12,
            day: 6,
            weekday,
            hour,
        }
    }

    #[test]
    fn le_dimanche_soir_une_seule_fois() {
        assert_eq!(due(at(0, 18), None), None);
        assert_eq!(due(at(6, 20), None), None);
        assert_eq!(due(at(0, 19), None), Some("2026-12-06".into()));
        assert_eq!(due(at(0, 22), Some("2026-12-06")), None);
        assert_eq!(
            due(at(0, 22), Some("2026-11-29")),
            Some("2026-12-06".into())
        );
    }
}
