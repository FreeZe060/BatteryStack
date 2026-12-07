//! Version du firmware de chaque appareil.
//!
//! Les sources la notent ici quand elles la connaissent, après une lecture
//! réussie : [`note`] pour une version exacte (Razer la donne sur demande),
//! [`note_hid`] pour le numéro de révision USB du périphérique HID
//! (`bcdDevice`), qui change quand le fabricant met à jour le firmware du
//! dongle ou de l'appareil branché.
//!
//! C'est un registre à part, et pas un champ de `sources::Device`, pour ne
//! rien changer à la struct que tout le reste de l'appli construit. Le
//! journal des appareils (et tout ce qui veut savoir si un firmware a
//! changé) le lit avec [`get`] ou [`snapshot`].
//!
//! Rien n'est écrit sur le disque ici : la dernière version connue de chaque
//! appareil est gardée par celui qui en a besoin (le journal, par exemple).

use std::collections::BTreeMap;
use std::sync::Mutex;

/// Identifiant d'appareil → version, pour la session en cours.
static VERSIONS: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

/// Note la version du firmware d'un appareil (texte libre, ex. « 1.03 »).
/// Une version vide est ignorée.
pub fn note(id: &str, version: impl Into<String>) {
    let version = version.into();
    let version = version.trim();
    if version.is_empty() {
        return;
    }
    if let Ok(mut versions) = VERSIONS.lock() {
        versions.insert(id.to_string(), version.to_string());
    }
}

/// La version connue d'un appareil, si une source l'a notée.
pub fn get(id: &str) -> Option<String> {
    VERSIONS.lock().ok()?.get(id).cloned()
}

/// Toutes les versions connues (pour le journal des appareils et les
/// alertes de firmware, qui arrivent dans leurs propres PR).
#[allow(dead_code)]
pub fn snapshot() -> BTreeMap<String, String> {
    VERSIONS.lock().map(|v| v.clone()).unwrap_or_default()
}

/// Met en forme un `bcdDevice` USB : `0x0123` → « 1.23 ». Chaque chiffre
/// hexadécimal est un chiffre décimal (c'est le principe du BCD).
/// `0` veut dire « pas de révision » : `None`.
pub fn format_bcd(bcd: u16) -> Option<String> {
    if bcd == 0 {
        return None;
    }
    Some(format!("{:x}.{:02x}", bcd >> 8, bcd & 0xff))
}

/// Note le `bcdDevice` de la collection HID ouverte par une source, retrouvée
/// par son chemin dans la liste déjà faite par hidapi (rien n'est relu).
/// Ne remplace pas une version exacte déjà notée pendant la session.
#[cfg(windows)]
pub fn note_hid(api: &hidapi::HidApi, id: &str, path: &std::ffi::CStr) {
    if get(id).is_some() {
        return;
    }
    let release = api
        .device_list()
        .find(|info| info.path() == path)
        .and_then(|info| format_bcd(info.release_number()));
    if let Some(version) = release {
        note(id, version);
    }
}

/// Oublie la version notée (appareils de démonstration, tests).
#[cfg(test)]
pub fn clear() {
    if let Ok(mut versions) = VERSIONS.lock() {
        versions.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_bcd_se_lit_comme_une_version() {
        assert_eq!(format_bcd(0x0123).as_deref(), Some("1.23"));
        assert_eq!(format_bcd(0x1005).as_deref(), Some("10.05"));
        assert_eq!(format_bcd(0x0200).as_deref(), Some("2.00"));
        assert_eq!(format_bcd(0), None);
    }

    #[test]
    fn une_version_notee_se_relit() {
        clear();
        note("test:souris", " 1.07 ");
        note("test:vide", "  ");
        assert_eq!(get("test:souris").as_deref(), Some("1.07"));
        assert_eq!(get("test:vide"), None);
        assert!(snapshot().contains_key("test:souris"));
    }
}
