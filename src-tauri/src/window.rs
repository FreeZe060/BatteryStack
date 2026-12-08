//! La fenêtre de réglages (React).
//!
//! Elle n'existe pas au démarrage. On la crée au clic sur l'icône ou sur
//! « Réglages… », et Tauri la détruit à la fermeture, WebView comprise :
//! au repos, l'appli n'a aucun navigateur en mémoire.
//!
//! Sous Windows 11, la fenêtre utilise le matériau **Mica** du système : le
//! fond de la fenêtre laisse deviner, très flouté, le fond d'écran derrière
//! elle, comme les Paramètres de Windows. C'est Windows (DWM) qui dessine cet
//! effet, pas le navigateur : il ne coûte rien à l'appli. Le front dessine
//! ensuite ses cartes semi-transparentes par-dessus.

use tauri::window::{Effect, EffectsBuilder};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

/// Label de la fenêtre (doit correspondre à `capabilities/default.json`).
pub const SETTINGS_WINDOW: &str = "settings";

/// Titre de la fenêtre de réglages, dans la langue active.
pub fn title() -> String {
    format!("Voltine – {}", crate::i18n::tr("Réglages", "Settings"))
}

/// Événement envoyé à une fenêtre de réglages déjà ouverte pour changer
/// d'écran (voir `src/App.tsx`).
pub const VIEW_EVENT: &str = "show-view";

/// Écran principal de la fenêtre (les réglages).
pub const SETTINGS_VIEW: &str = "reglages";

/// Écran « Tous les appareils » de la fenêtre de réglages.
pub const DEVICES_VIEW: &str = "appareils";

/// Écran « Diagnostic » (qualité de connexion, conseils).
pub const DIAGNOSTIC_VIEW: &str = "diagnostic";

/// Écran « fiche d'un appareil », onglet Aperçu (`#appareil/<id>/apercu`,
/// voir `src/router.ts`). L'identifiant est encodé comme le fait
/// `encodeURIComponent` côté front.
pub fn device_view(id: &str) -> String {
    format!("appareil/{}/apercu", encode_component(id))
}

/// Encodage d'un morceau d'adresse, identique à `encodeURIComponent` :
/// lettres, chiffres et `-_.!~*'()` gardés, le reste en `%XX` par octet UTF-8.
pub fn encode_component(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// Ouvre la fenêtre sur la fiche d'un appareil.
pub fn open_device(app: &AppHandle, id: &str) {
    open_settings_at(app, Some(&device_view(id)));
}

/// Ouvre la fenêtre de réglages, ou la remet au premier plan si elle existe déjà.
/// Si la découverte a un écran à montrer (bienvenue, récap prêt), on
/// ouvre directement dessus.
pub fn open_settings(app: &AppHandle) {
    match crate::onboarding::pending_view(app) {
        // Fenêtre déjà ouverte : on la laisse sur l'écran où elle est.
        Some(view) if app.get_webview_window(SETTINGS_WINDOW).is_none() => {
            open_settings_at(app, Some(view))
        }
        _ => open_settings_at(app, None),
    }
}

/// Ouvre la fenêtre de réglages sur un écran précis (`Some("appareils")`),
/// ou sur l'écran où elle était (`None`).
pub fn open_settings_at(app: &AppHandle, view: Option<&str>) {
    if let Some(window) = app.get_webview_window(SETTINGS_WINDOW) {
        if let Some(view) = view {
            let _ = window.emit(VIEW_EVENT, view);
        }
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    // L'écran voulu passe par l'ancre de l'adresse (`index.html#appareils`),
    // lue par le front au chargement.
    let url = match view {
        Some(view) => format!("index.html#{view}"),
        None => "index.html".to_string(),
    };
    let mut builder = WebviewWindowBuilder::new(app, SETTINGS_WINDOW, WebviewUrl::App(url.into()))
        .title(title())
        .inner_size(440.0, 720.0)
        .min_inner_size(380.0, 480.0)
        .center();

    // Mica n'existe que sous Windows 11. Sous Windows 10, une fenêtre
    // transparente sans effet laisserait voir le bureau à travers : on garde
    // alors une fenêtre opaque, et le front peint son propre fond.
    if supports_mica() {
        builder = builder
            // La fenêtre et la WebView doivent être transparentes pour que
            // l'effet dessiné par Windows apparaisse derrière la page.
            .transparent(true)
            // `Effect::Mica` suit le thème clair/sombre de Windows tout seul.
            .effects(EffectsBuilder::new().effect(Effect::Mica).build())
            // Prévient le front, avant le chargement de la page, que le fond
            // est déjà dessiné par Windows (voir `src/main.tsx`).
            .initialization_script("window.__BATTERYSTACK_MICA__ = true;");
    }

    let _ = builder.build();
}

/// `true` si Windows sait dessiner Mica (Windows 11, build 22000 ou plus).
pub fn supports_mica() -> bool {
    #[cfg(windows)]
    {
        windows_impl::build_number() >= 22000
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(windows)]
mod windows_impl {
    use windows::core::w;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};

    /// Numéro de build de Windows (par exemple 26100), lu dans le registre.
    /// Renvoie 0 si on n'arrive pas à le lire : on considère alors que Mica
    /// n'est pas disponible, ce qui donne juste une fenêtre opaque.
    pub fn build_number() -> u32 {
        // Le registre renvoie du texte UTF-16 (le format des chaînes Windows),
        // terminé par un 0. 32 caractères suffisent largement pour un nombre.
        let mut buffer = [0u16; 32];
        // `len` est en octets, pas en caractères : un u16 fait 2 octets.
        let mut len = std::mem::size_of_val(&buffer) as u32;
        // SAFETY : on passe l'adresse du tableau et sa taille en octets ;
        // Windows n'écrit pas au-delà de `len` octets.
        let result = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"),
                w!("CurrentBuildNumber"),
                RRF_RT_REG_SZ,
                None,
                Some(buffer.as_mut_ptr() as *mut _),
                Some(&mut len),
            )
        };
        if result.is_err() {
            return 0;
        }
        // On garde les caractères avant le 0 final, puis on convertit en nombre.
        let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        String::from_utf16_lossy(&buffer[..end])
            .trim()
            .parse()
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_component_comme_le_front() {
        // Même résultat que encodeURIComponent("hid:1532:00e8/3 é").
        assert_eq!(
            encode_component("hid:1532:00e8/3 é"),
            "hid%3A1532%3A00e8%2F3%20%C3%A9"
        );
        assert_eq!(encode_component("bt-AB_cd.(1)"), "bt-AB_cd.(1)");
    }

    #[test]
    fn device_view_ouvre_l_apercu() {
        assert_eq!(device_view("razer:00e8"), "appareil/razer%3A00e8/apercu");
    }
}
