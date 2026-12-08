//! Réglages de l'utilisateur, stockés dans un petit fichier JSON.
//!
//! Emplacement : `%APPDATA%\fr.freeze060.batterystack\settings.json`
//! (le dossier « config » de l'appli que Tauri nous donne).
//!
//! Le lancement au démarrage n'est pas ici : il est lu et écrit directement
//! dans le registre Windows (voir `autostart.rs`).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

/// Intervalle minimal entre deux lectures, pour éviter de réveiller le CPU
/// et les périphériques pour rien.
pub const MIN_POLL_SECS: u64 = 15;

/// `#[serde(default)]` : si un champ manque dans le fichier (ancienne version),
/// on prend la valeur par défaut au lieu de refuser tout le fichier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Secondes entre deux lectures de batterie.
    pub poll_interval_secs: u64,
    /// En dessous de ce pourcentage, l'icône passe en rouge et on notifie.
    /// Seuil par défaut, pour les appareils sans seuil propre.
    pub low_battery_threshold: u8,
    /// Seuil propre à certains appareils (identifiant → pourcentage), par
    /// exemple 15 % pour la souris et 30 % pour le casque.
    ///
    /// `BTreeMap` est un dictionnaire trié par clé (comme un objet JS) : le
    /// JSON enregistré garde toujours le même ordre, ce qui le rend lisible.
    pub device_thresholds: BTreeMap<String, u8>,
    /// Afficher une notification Windows quand une batterie devient faible.
    pub notify_low_battery: bool,
    /// Afficher une notification quand un appareil en charge atteint 100 %.
    pub notify_full_charge: bool,
    /// Raccourci clavier global qui ouvre le résumé des batteries
    /// (ex. « Ctrl+Alt+B »). Vide : pas de raccourci.
    pub summary_shortcut: String,
    /// Raccourci clavier global qui annonce les batteries à voix haute
    /// (ex. « Ctrl+Alt+V », voir `voice.rs`). Vide : pas d'annonce.
    pub voice_shortcut: String,
    /// Mode jeu : retenir les notifications tant qu'une appli est en plein
    /// écran, et les envoyer (regroupées) à la sortie.
    pub quiet_in_fullscreen: bool,
    /// Identifiants des appareils que l'utilisateur a choisi de masquer.
    pub hidden_devices: Vec<String>,
    /// Afficher les batteries dans un widget sur la barre des tâches
    /// au lieu d'une icône par appareil dans la zone de notification.
    pub taskbar_widget: bool,
    /// Couleurs du widget (voir `widget/theme.rs`).
    pub widget_theme: crate::widget::theme::WidgetTheme,
    /// Langue de l'interface : celle de Windows (`auto`), ou forcée en
    /// français ou en anglais (voir `i18n.rs`).
    pub language: crate::i18n::LanguageChoice,
    /// Notification du dimanche soir qui résume la semaine (voir `report.rs`).
    pub weekly_report: bool,
    /// Derniers réglages envoyés au casque (voir `headset.rs`).
    pub headset: crate::headset::HeadsetPrefs,
    /// API locale en lecture seule pour d'autres outils (voir `local_api/`).
    pub local_api: bool,
    /// Port de l'API locale.
    pub local_api_port: u16,
    /// Écouter aussi le réseau local (Home Assistant sur un autre appareil) :
    /// le jeton devient alors obligatoire.
    pub local_api_lan: bool,
    /// Jeton exigé depuis le réseau local. Vide : un nouveau est tiré au
    /// sort (bouton « Nouveau jeton » des réglages).
    pub local_api_token: String,
    /// Date d'achat et durée de garantie de certains appareils
    /// (identifiant → achat), voir `warranty.rs`.
    pub purchases: BTreeMap<String, crate::warranty::Purchase>,
    /// Prévenir quand un appareil se vide bien plus vite que d'habitude
    /// (voir `anomaly.rs`).
    pub notify_anomaly: bool,
    /// Alertes collectives de firmware : télécharge une fois par jour le
    /// fichier public des versions qui écourtent l'autonomie (voir
    /// `fw_alerts.rs`). Rien n'est envoyé.
    pub community_alerts: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            poll_interval_secs: 60,
            low_battery_threshold: 20,
            device_thresholds: BTreeMap::new(),
            notify_low_battery: true,
            notify_full_charge: true,
            summary_shortcut: crate::summary::DEFAULT_SHORTCUT.to_string(),
            voice_shortcut: crate::voice::DEFAULT_SHORTCUT.to_string(),
            quiet_in_fullscreen: true,
            hidden_devices: Vec::new(),
            taskbar_widget: false,
            widget_theme: Default::default(),
            language: crate::i18n::LanguageChoice::Auto,
            weekly_report: true,
            headset: crate::headset::HeadsetPrefs::default(),
            local_api: false,
            local_api_port: crate::local_api::DEFAULT_PORT,
            local_api_lan: false,
            local_api_token: String::new(),
            purchases: BTreeMap::new(),
            notify_anomaly: true,
            community_alerts: true,
        }
    }
}

impl Settings {
    /// Corrige les valeurs hors limites (fichier modifié à la main, bug du front…).
    pub fn sanitized(mut self) -> Self {
        self.poll_interval_secs = self.poll_interval_secs.clamp(MIN_POLL_SECS, 3600);
        self.low_battery_threshold = self.low_battery_threshold.min(100);
        self.headset = self.headset.sanitized();
        // `values_mut` donne accès en écriture à chaque valeur du dictionnaire.
        for threshold in self.device_thresholds.values_mut() {
            *threshold = (*threshold).min(100);
        }
        // Les ports sous 1024 sont réservés au système.
        if self.local_api_port < 1024 {
            self.local_api_port = crate::local_api::DEFAULT_PORT;
        }
        // Jeton absent ou trop court pour être sûr : on en tire un nouveau.
        if self.local_api_token.len() < 16 {
            self.local_api_token = crate::local_api::new_token();
        }
        // Une date d'achat illisible ne sert à rien : on la retire.
        self.purchases
            .retain(|_, p| crate::warranty::parse_date(&p.date).is_some());
        for purchase in self.purchases.values_mut() {
            purchase.warranty_months = purchase.warranty_months.clamp(1, 120);
        }
        self
    }

    /// Seuil d'alerte d'un appareil : le sien s'il en a un, sinon celui par défaut.
    pub fn threshold_for(&self, device_id: &str) -> u8 {
        self.device_thresholds
            .get(device_id)
            .copied()
            .unwrap_or(self.low_battery_threshold)
    }

    pub fn is_hidden(&self, device_id: &str) -> bool {
        self.hidden_devices.iter().any(|id| id == device_id)
    }
}

fn settings_path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join("settings.json"))
}

/// Charge les réglages. Fichier absent ou illisible → réglages par défaut.
pub fn load(app: &AppHandle) -> Settings {
    settings_path(app)
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|json| serde_json::from_str::<Settings>(&json).ok())
        .unwrap_or_default()
        .sanitized()
}

/// Enregistre les réglages. L'erreur est renvoyée en texte pour être
/// affichée telle quelle dans la fenêtre de réglages.
pub fn save(app: &AppHandle, settings: &Settings) -> Result<(), String> {
    let path = settings_path(app).ok_or(crate::i18n::tr(
        "dossier de configuration introuvable",
        "configuration folder not found",
    ))?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_fichier_incomplet_garde_les_valeurs_par_defaut() {
        let s: Settings = serde_json::from_str(r#"{ "lowBatteryThreshold": 10 }"#).unwrap();
        assert_eq!(s.low_battery_threshold, 10);
        assert_eq!(s.poll_interval_secs, 60);
        assert_eq!(s.widget_theme, crate::widget::theme::WidgetTheme::Classic);
    }

    #[test]
    fn chaque_appareil_peut_avoir_son_seuil() {
        let s: Settings = serde_json::from_str(
            r#"{ "lowBatteryThreshold": 20, "deviceThresholds": { "razer:souris": 15, "hyperx:casque": 30 } }"#,
        )
        .unwrap();
        assert_eq!(s.threshold_for("razer:souris"), 15);
        assert_eq!(s.threshold_for("hyperx:casque"), 30);
        assert_eq!(s.threshold_for("bluetooth:manette"), 20);
    }

    #[test]
    fn un_seuil_d_appareil_trop_haut_est_corrige() {
        let mut s = Settings::default();
        s.device_thresholds.insert("x".into(), 250);
        assert_eq!(s.sanitized().threshold_for("x"), 100);
    }

    #[test]
    fn une_date_d_achat_illisible_est_retiree() {
        let s: Settings = serde_json::from_str(
            r#"{ "purchases": { "a": { "date": "2025-02-30" }, "b": { "date": "2025-02-28", "warrantyMonths": 0 } } }"#,
        )
        .unwrap();
        let s = s.sanitized();
        assert!(!s.purchases.contains_key("a"));
        assert_eq!(s.purchases["b"].warranty_months, 1);
    }

    #[test]
    fn un_intervalle_trop_court_est_remonte_au_minimum() {
        let s = Settings {
            poll_interval_secs: 1,
            ..Default::default()
        }
        .sanitized();
        assert_eq!(s.poll_interval_secs, MIN_POLL_SECS);
    }

    #[test]
    fn l_api_locale_a_toujours_un_port_et_un_jeton_valides() {
        let s = Settings {
            local_api_port: 80,
            ..Default::default()
        }
        .sanitized();
        assert_eq!(s.local_api_port, crate::local_api::DEFAULT_PORT);
        assert_eq!(s.local_api_token.len(), 32);
        // Un jeton existant est gardé tel quel.
        let again = s.clone().sanitized();
        assert_eq!(again.local_api_token, s.local_api_token);
        assert!(!Settings::default().local_api);
    }
}
