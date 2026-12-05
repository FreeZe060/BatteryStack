//! Langue de l'interface : français ou anglais.
//!
//! Par défaut, on suit la langue d'affichage de Windows (Paramètres > Heure
//! et langue) : français si Windows est en français, anglais sinon. Le
//! réglage « Langue » permet de forcer l'une ou l'autre.
//!
//! Côté Rust, les textes sont peu nombreux (menu du tray, infobulles,
//! notifications, erreurs) : chaque texte est écrit dans les deux langues là
//! où il sert, avec [`tr`] ou [`is_french`]. Les textes de la fenêtre de
//! réglages sont dans `src/i18n.ts`, côté React.
//!
//! La langue active est rangée dans une variable globale atomique : tous
//! les threads (tray, lecture des batteries, widget) la lisent sans verrou.

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};

/// Événement envoyé aux fenêtres quand la langue change (voir `src/i18n.ts`).
pub const LANGUAGE_EVENT: &str = "language-changed";

/// Choix de l'utilisateur, enregistré dans les réglages.
/// En JSON : `"auto"`, `"fr"` ou `"en"`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LanguageChoice {
    /// Suivre la langue de Windows.
    #[default]
    Auto,
    Fr,
    En,
}

/// Langue réellement utilisée, une fois « Auto » résolu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Fr,
    En,
}

impl Lang {
    /// Code envoyé au front : `"fr"` ou `"en"`.
    pub fn code(self) -> &'static str {
        match self {
            Lang::Fr => "fr",
            Lang::En => "en",
        }
    }
}

/// `true` = français. Français par défaut, le temps que `apply` soit appelé
/// au démarrage (et pour les tests, écrits avec les textes français).
static FRENCH: AtomicBool = AtomicBool::new(true);

/// Langue active.
pub fn current() -> Lang {
    if FRENCH.load(Ordering::Relaxed) {
        Lang::Fr
    } else {
        Lang::En
    }
}

pub fn is_french() -> bool {
    current() == Lang::Fr
}

/// Choisit le texte dans la langue active : `tr("Quitter", "Quit")`.
pub fn tr(fr: &'static str, en: &'static str) -> &'static str {
    if is_french() {
        fr
    } else {
        en
    }
}

/// Applique le choix de l'utilisateur. Renvoie `true` si la langue a changé
/// (il faut alors renommer le menu du tray et prévenir les fenêtres).
pub fn apply(choice: LanguageChoice) -> bool {
    let lang = resolve(choice, windows_language_is_french());
    let before = FRENCH.swap(lang == Lang::Fr, Ordering::Relaxed);
    before != (lang == Lang::Fr)
}

/// « Auto » → langue de Windows ; sinon le choix forcé.
fn resolve(choice: LanguageChoice, windows_is_french: bool) -> Lang {
    match choice {
        LanguageChoice::Fr => Lang::Fr,
        LanguageChoice::En => Lang::En,
        LanguageChoice::Auto if windows_is_french => Lang::Fr,
        LanguageChoice::Auto => Lang::En,
    }
}

/// Windows est-il affiché en français (France, Belgique, Canada, Suisse…) ?
///
/// `GetUserDefaultUILanguage` renvoie la langue d'affichage de l'utilisateur
/// sous forme de LANGID : les 10 bits du bas donnent la langue principale,
/// 0x0C pour le français quelle que soit la variante régionale.
#[cfg(windows)]
fn windows_language_is_french() -> bool {
    use windows::Win32::Globalization::GetUserDefaultUILanguage;
    const LANG_FRENCH: u16 = 0x0C;
    // SAFETY : aucun argument, renvoie un simple entier.
    let langid = unsafe { GetUserDefaultUILanguage() };
    langid & 0x3FF == LANG_FRENCH
}

/// Hors Windows (développement sous Linux/macOS) : variables d'environnement
/// habituelles, `LANG=fr_FR.UTF-8` par exemple.
#[cfg(not(windows))]
fn windows_language_is_french() -> bool {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|value| !value.is_empty())
        .is_some_and(|value| value.starts_with("fr"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_suit_la_langue_de_windows() {
        assert_eq!(resolve(LanguageChoice::Auto, true), Lang::Fr);
        assert_eq!(resolve(LanguageChoice::Auto, false), Lang::En);
    }

    #[test]
    fn un_choix_force_ignore_windows() {
        assert_eq!(resolve(LanguageChoice::En, true), Lang::En);
        assert_eq!(resolve(LanguageChoice::Fr, false), Lang::Fr);
    }

    #[test]
    fn le_choix_s_enregistre_en_texte_court() {
        assert_eq!(
            serde_json::to_string(&LanguageChoice::Auto).unwrap(),
            "\"auto\""
        );
        let en: LanguageChoice = serde_json::from_str("\"en\"").unwrap();
        assert_eq!(en, LanguageChoice::En);
    }
}
