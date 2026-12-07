//! Valeur de revente d'un appareil, et le rapport qui la prouve.
//!
//! ## L'estimation
//!
//! Prix d'achat × part gardée selon l'âge × part gardée selon la santé de
//! la batterie (voir `health.rs`), arrondi à 5 €, avec une fourchette.
//!
//! - **Âge** : un périphérique d'occasion part à 75 % de son prix neuf, puis
//!   perd 20 % par an (jamais moins de 15 %). Ce sont des ordres de grandeur
//!   du marché de l'occasion des souris et casques de jeu, pas une cote.
//! - **Santé** : 100 % garde tout ; en dessous, la valeur baisse jusqu'à
//!   55 % pour une batterie à 60 % ou moins (une batterie usée se voit tout
//!   de suite à l'usage, et c'est la première question d'un acheteur).
//!   Santé pas encore mesurée : rien n'est retiré, mais la fourchette est
//!   plus large (±20 % au lieu de ±12 %).
//!
//! L'âge part de la première détection par BatteryStack : un appareil
//! acheté avant l'installation paraît plus jeune qu'il ne l'est, et c'est
//! écrit dans l'interface.
//!
//! ## Le prix d'achat
//!
//! Saisi par l'utilisateur dans la fiche de l'appareil, gardé dans
//! `resale.json` (identifiant → euros). Pour quelques modèles, un prix
//! public conseillé est proposé en attendant (voir [`catalog_price`]).
//!
//! La logique est pure et testée ; seuls `load`, `save` et les commandes
//! touchent au disque et à Tauri.

use serde::Serialize;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

const FILE_NAME: &str = "resale.json";
const DAY: f64 = 86_400.0;
/// Part du prix neuf gardée le jour où l'appareil devient d'occasion.
const USED_START: f64 = 0.75;
/// Part gardée chaque année ensuite.
const PER_YEAR: f64 = 0.80;
const AGE_FLOOR: f64 = 0.15;
/// Santé à partir de laquelle la batterie ne retire plus rien, et en
/// dessous de laquelle elle retire le maximum.
const HEALTH_FULL: f64 = 100.0;
const HEALTH_WORN: f64 = 60.0;
const HEALTH_FLOOR: f64 = 0.55;
/// Prix d'achat accepté (euros).
pub const MAX_PRICE: f64 = 5_000.0;

/// Prix publics conseillés de quelques modèles, en euros, à la sortie.
/// Seulement une valeur de départ : l'utilisateur la remplace par son prix.
pub fn catalog_price(id: &str) -> Option<f64> {
    match id {
        // ≈ 199 € à la sortie (2023).
        "razer:naga-v3-pro" => Some(199.0),
        // HyperX, 199,99 $ / ≈ 199 € à la sortie (2022).
        "hyperx:cloud-alpha-wireless" => Some(199.0),
        _ => None,
    }
}

/// D'où vient le prix d'achat utilisé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PriceSource {
    /// Saisi par l'utilisateur.
    User,
    /// Prix public conseillé du catalogue.
    Catalog,
}

/// L'estimation envoyée au front pour un appareil.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResaleView {
    pub price: f64,
    pub price_source: PriceSource,
    /// Âge en jours depuis la première détection.
    pub age_days: u32,
    /// Santé de la batterie en %, si mesurée.
    pub health: Option<u8>,
    /// Part gardée selon l'âge et selon la santé, en % (pour l'explication).
    pub age_keep: u8,
    pub health_keep: u8,
    /// Estimation et fourchette, en euros arrondis à 5.
    pub estimate: u32,
    pub low: u32,
    pub high: u32,
}

/// Part du prix gardée selon l'âge.
pub fn age_factor(age_days: f64) -> f64 {
    let years = (age_days / 365.25).max(0.0);
    (USED_START * PER_YEAR.powf(years)).max(AGE_FLOOR)
}

/// Part du prix gardée selon la santé de la batterie.
pub fn health_factor(health: Option<u8>) -> f64 {
    match health {
        None => 1.0,
        Some(h) => {
            let t = ((f64::from(h) - HEALTH_WORN) / (HEALTH_FULL - HEALTH_WORN)).clamp(0.0, 1.0);
            HEALTH_FLOOR + (1.0 - HEALTH_FLOOR) * t
        }
    }
}

fn round5(euros: f64) -> u32 {
    ((euros / 5.0).round() * 5.0).max(0.0) as u32
}

/// L'estimation d'un appareil.
pub fn estimate(
    price: f64,
    price_source: PriceSource,
    first_seen: u64,
    now: u64,
    health: Option<u8>,
) -> ResaleView {
    let age_days = now.saturating_sub(first_seen) as f64 / DAY;
    let age = age_factor(age_days);
    let wear = health_factor(health);
    let value = price * age * wear;
    let spread = if health.is_some() { 0.12 } else { 0.20 };
    ResaleView {
        price,
        price_source,
        age_days: age_days as u32,
        health,
        age_keep: (age * 100.0).round() as u8,
        health_keep: (wear * 100.0).round() as u8,
        estimate: round5(value),
        low: round5(value * (1.0 - spread)),
        high: round5(value * (1.0 + spread)),
    }
}

/// Prix d'achat saisis, par identifiant d'appareil.
#[derive(Default)]
pub struct ResaleState(pub Mutex<BTreeMap<String, f64>>);

fn resale_path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join(FILE_NAME))
}

/// Charge les prix saisis (fichier absent ou abîmé : aucun).
pub fn init(app: &AppHandle) {
    let prices: BTreeMap<String, f64> = if crate::sources::demo::is_enabled() {
        BTreeMap::from([("demo:souris".to_string(), 129.0)])
    } else {
        resale_path(app)
            .and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default()
    };
    *app.state::<ResaleState>().0.lock().unwrap() = prices;
}

fn save(app: &AppHandle, prices: &BTreeMap<String, f64>) -> Result<(), String> {
    if crate::sources::demo::is_enabled() {
        return Ok(());
    }
    let path = resale_path(app).ok_or("dossier de configuration introuvable")?;
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let json = serde_json::to_string_pretty(prices).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

/// « Oublier » un appareil retire aussi son prix.
pub fn forget(app: &AppHandle, id: &str) {
    let state = app.state::<ResaleState>();
    let mut prices = state.0.lock().unwrap();
    if prices.remove(id).is_some() {
        let _ = save(app, &prices);
    }
}

/// L'estimation de chaque appareil connu dont on a un prix.
#[tauri::command]
pub fn get_resale(app: AppHandle) -> BTreeMap<String, ResaleView> {
    let state = app.state::<crate::state::AppState>();
    let health = state.health();
    let prices = app.state::<ResaleState>().0.lock().unwrap().clone();
    let now = crate::history::now();
    state
        .known_devices()
        .into_iter()
        .filter_map(|view| {
            let id = view.device.id;
            let (price, source) = match prices.get(&id) {
                Some(&p) => (p, PriceSource::User),
                None => (catalog_price(&id)?, PriceSource::Catalog),
            };
            let h = health.get(&id).and_then(|v| v.health);
            let view = estimate(price, source, view.device.first_seen, now, h);
            Some((id, view))
        })
        .collect()
}

/// Enregistre le prix d'achat d'un appareil (`None` : l'effacer).
#[tauri::command]
pub fn set_purchase_price(
    app: AppHandle,
    id: String,
    price: Option<f64>,
) -> Result<BTreeMap<String, ResaleView>, String> {
    {
        let state = app.state::<ResaleState>();
        let mut prices = state.0.lock().unwrap();
        match price {
            Some(p) if p.is_finite() && p > 0.0 && p <= MAX_PRICE => {
                prices.insert(id, (p * 100.0).round() / 100.0);
            }
            Some(_) => return Err(crate::i18n::tr("prix invalide", "invalid price").into()),
            None => {
                prices.remove(&id);
            }
        }
        save(&app, &prices)?;
    }
    Ok(get_resale(app))
}

/// Nom de fichier sûr à partir du nom de l'appareil.
pub fn file_name(device: &str, date: &str) -> String {
    let clean: String = device
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect();
    let clean = clean
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let clean = if clean.is_empty() {
        "appareil".into()
    } else {
        clean
    };
    format!("BatteryStack-{clean}-{date}.png")
}

/// Enregistre le rapport (image PNG faite par le front) dans le dossier
/// Téléchargements, puis le montre dans l'Explorateur. Renvoie le chemin.
#[tauri::command]
pub async fn save_resale_report(
    app: AppHandle,
    device: String,
    date: String,
    png: Vec<u8>,
) -> Result<String, String> {
    // Une vraie image PNG, et pas n'importe quoi d'autre.
    if !png.starts_with(b"\x89PNG\r\n\x1a\n") || png.len() > 8 * 1024 * 1024 {
        return Err("image refusée".into());
    }
    let dir = app
        .path()
        .download_dir()
        .map_err(|_| "dossier Téléchargements introuvable".to_string())?;
    let date: String = date
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '-')
        .take(10)
        .collect();
    let path = dir.join(file_name(&device, &date));
    std::fs::write(&path, png).map_err(|e| e.to_string())?;
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer")
            .arg(format!("/select,{}", path.display()))
            .spawn();
    }
    Ok(path.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const YEAR: u64 = 365 * 86_400 + 6 * 3600;

    #[test]
    fn l_age_fait_baisser_la_valeur_sans_passer_sous_le_plancher() {
        assert!((age_factor(0.0) - 0.75).abs() < 1e-9);
        assert!((age_factor(365.25) - 0.60).abs() < 1e-9);
        assert!((age_factor(730.5) - 0.48).abs() < 1e-9);
        assert_eq!(age_factor(365.25 * 20.0), AGE_FLOOR);
    }

    #[test]
    fn la_sante_fait_baisser_la_valeur() {
        assert_eq!(health_factor(None), 1.0);
        assert_eq!(health_factor(Some(100)), 1.0);
        assert!((health_factor(Some(80)) - 0.775).abs() < 1e-9);
        assert_eq!(health_factor(Some(40)), HEALTH_FLOOR);
    }

    #[test]
    fn estimation_arrondie_avec_fourchette() {
        // 199,99 € il y a un an, batterie à 90 % : 199,99 × 0,6 × 0,8875.
        let v = estimate(199.99, PriceSource::Catalog, 0, YEAR, Some(90));
        assert_eq!(v.estimate, 105);
        assert_eq!((v.low, v.high), (95, 120));
        assert_eq!(v.age_days, 365);
        assert_eq!((v.age_keep, v.health_keep), (60, 89));
        // Sans santé mesurée : fourchette plus large.
        let v = estimate(100.0, PriceSource::User, 0, 0, None);
        assert_eq!((v.estimate, v.low, v.high), (75, 60, 90));
    }

    #[test]
    fn nom_de_fichier_sans_caracteres_douteux() {
        assert_eq!(
            file_name("Razer Naga V3 Pro", "2026-12-07"),
            "BatteryStack-Razer-Naga-V3-Pro-2026-12-07.png"
        );
        assert_eq!(
            file_name("../..\\a:b", "2026-12-07"),
            "BatteryStack-a-b-2026-12-07.png"
        );
        assert_eq!(file_name("///", "x"), "BatteryStack-appareil-x.png");
    }

    #[test]
    fn le_catalogue_connait_quelques_modeles() {
        assert!(catalog_price("razer:naga-v3-pro").is_some());
        assert!(catalog_price("hyperx:cloud-alpha-wireless").is_some());
        assert!(catalog_price("bluetooth:inconnu").is_none());
    }
}
