//! Commandes appelées depuis React avec `invoke("nom_de_la_commande")`.
//!
//! C'est l'équivalent des routes d'une API : chaque fonction marquée
//! `#[tauri::command]` est déclarée dans `lib.rs` (`generate_handler!`)
//! et appelée côté front dans `src/api.ts`. Les arguments et les valeurs
//! de retour sont convertis en JSON automatiquement grâce à serde.

use crate::autostart;
use crate::contribute;
use crate::diagnostic::{self as diag, Diagnostic};
use crate::energy::EnergyView;
use crate::estimate::Estimate;
use crate::health::HealthView;
use crate::history::Sample;
use crate::i18n;
use crate::known::{self, KnownDeviceView};
use crate::poller;
use crate::records::RecordsReport;
use crate::report::DeviceWeek;
use crate::settings::{self, Settings};
use crate::sources::Device;
use crate::state::AppState;
use crate::summary;
use crate::tray;
use std::collections::BTreeMap;
use tauri::{AppHandle, Emitter, Manager, State};

#[tauri::command]
pub fn get_settings(state: State<AppState>) -> Settings {
    state.settings()
}

#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    state: State<AppState>,
    settings: Settings,
) -> Result<Settings, String> {
    let settings = settings.sanitized();
    let previous = state.settings();
    // Nouveau raccourci : on l'enregistre auprès de Windows avant de
    // sauvegarder, pour refuser tout de suite un raccourci déjà pris.
    if settings.summary_shortcut != previous.summary_shortcut
        || settings.voice_shortcut != previous.voice_shortcut
    {
        if let Err(error) =
            summary::apply(&app, &settings.summary_shortcut, &settings.voice_shortcut)
        {
            // On remet les anciens, qui marchaient.
            let _ = summary::apply(&app, &previous.summary_shortcut, &previous.voice_shortcut);
            return Err(error);
        }
    }
    settings::save(&app, &settings)?;
    state.set_settings(settings.clone());
    // API locale allumée, éteinte, ou port / réseau / jeton changés.
    crate::local_api::apply(&app, &settings);
    // Nouvelle langue : menu du tray, titre de la fenêtre, et les fenêtres
    // ouvertes (réglages, résumé) qui écoutent l'événement. Les infobulles
    // suivent avec `refresh_display` juste en dessous.
    if settings.language != previous.language && i18n::apply(settings.language) {
        tray::relabel(&app);
        if let Some(window) = app.get_webview_window(crate::window::SETTINGS_WINDOW) {
            let _ = window.set_title(&crate::window::title());
        }
        let _ = app.emit(i18n::LANGUAGE_EVENT, i18n::current().code());
    }
    // Seuil ou appareils masqués : on réaffiche la dernière lecture,
    // inutile d'interroger le matériel.
    poller::refresh_display(&app);
    // Nouvel intervalle : on réveille la boucle pour qu'il s'applique
    // tout de suite, sinon il attendrait la fin de l'attente en cours.
    if settings.poll_interval_secs != previous.poll_interval_secs {
        state.wake_poller();
    }
    Ok(settings)
}

#[tauri::command]
pub fn get_devices(state: State<AppState>) -> Vec<Device> {
    state.devices()
}

#[tauri::command]
pub fn refresh(state: State<AppState>) {
    state.wake_poller();
}

/// Bouton « Écouter » des réglages : annonce les batteries à voix haute
/// (ou coupe l'annonce en cours), comme le raccourci.
#[tauri::command]
pub fn announce_batteries(app: AppHandle) {
    crate::voice::toggle(&app);
}

/// Le résumé demande l'ouverture des réglages (bouton en bas du panneau).
/// `async` : Tauri l'exécute alors hors du thread principal. Une commande
/// synchrone qui crée une fenêtre bloque l'appli sous Windows (WebView2).
#[tauri::command]
pub async fn open_settings(app: AppHandle) {
    summary::close(&app);
    crate::peek::dismiss(&app);
    crate::window::open_settings(&app);
}

/// Le résumé ou la pop-up du widget ouvre la fiche d'un appareil.
/// `async` pour la même raison que `open_settings`.
#[tauri::command]
pub async fn open_device(app: AppHandle, id: String) {
    summary::close(&app);
    crate::peek::dismiss(&app);
    crate::window::open_device(&app, &id);
}

/// Le résumé se ferme (touche Échap).
#[tauri::command]
pub fn close_summary(app: AppHandle) {
    summary::close(&app);
}

/// La case « Lancer au démarrage de Windows » est-elle active ?
/// Couleurs de chaque thème du widget, pour les aperçus des réglages.
/// `async` : la lecture du fond d'écran peut prendre un instant, elle ne
/// doit pas bloquer le thread principal.
#[tauri::command]
pub async fn get_widget_previews() -> crate::widget::Previews {
    crate::widget::previews()
}

#[tauri::command]
pub fn get_autostart() -> bool {
    autostart::is_enabled()
}

/// Coche ou décoche le lancement au démarrage. Renvoie l'état réel relu
/// dans le registre, pour que la case affiche toujours la vérité.
#[tauri::command]
pub fn set_autostart(enabled: bool) -> Result<bool, String> {
    if enabled {
        autostart::enable()?;
    } else {
        autostart::disable()?;
    }
    Ok(autostart::is_enabled())
}

/// Historique des 7 derniers jours, pour les courbes des réglages.
/// Chaque point arrive en JS sous la forme `[horodatage, pourcentage, enCharge]`.
#[tauri::command]
pub fn get_history(state: State<AppState>) -> BTreeMap<String, Vec<Sample>> {
    state.history()
}

/// Santé de la batterie de chaque appareil : autonomie par charge, mois
/// après mois (voir `health.rs`).
#[tauri::command]
pub fn get_health(state: State<AppState>) -> BTreeMap<String, HealthView> {
    state.health()
}

/// Records d'autonomie de chaque appareil et badges (voir `records.rs`).
#[tauri::command]
pub fn get_records(state: State<AppState>) -> RecordsReport {
    state.records(crate::history::now())
}

/// Bilan énergie de chaque appareil : recharges, électricité et durée de
/// vie selon les habitudes de charge (voir `energy.rs`).
#[tauri::command]
pub fn get_energy(state: State<AppState>) -> BTreeMap<String, EnergyView> {
    state.energy(crate::history::now())
}

/// Temps restant de chaque appareil connecté, appris sur son historique
/// (voir `estimate.rs`). Un appareil sans assez de mesures n'y est pas.
#[tauri::command]
pub fn get_estimates(state: State<AppState>) -> BTreeMap<String, Estimate> {
    let devices = state.devices();
    let estimates = state.estimates(&devices, crate::history::now());
    devices
        .into_iter()
        .zip(estimates)
        .filter(|(_, e)| !e.is_empty())
        .map(|(d, e)| (d.id, e))
        .collect()
}

/// État de la garantie de chaque appareil dont on connaît la date d'achat
/// (voir `warranty.rs`).
#[tauri::command]
pub fn get_warranties(state: State<AppState>) -> BTreeMap<String, crate::warranty::WarrantyView> {
    state.warranties(crate::history::now())
}

/// Décharges inhabituelles des appareils connectés, avec leur cause
/// probable (voir `anomaly.rs`).
#[tauri::command]
pub fn get_anomalies(state: State<AppState>) -> BTreeMap<String, crate::anomaly::Anomaly> {
    state
        .anomalies(&state.devices(), crate::history::now())
        .into_iter()
        .map(|(d, a)| (d.id, a))
        .collect()
}

/// La semaine de chaque appareil qui a servi, du plus utilisé au moins
/// utilisé (voir `report.rs`).
#[tauri::command]
pub fn get_week_report(state: State<AppState>) -> Vec<DeviceWeek> {
    state.week_report(crate::history::now())
}

/// Langue de l'interface, une fois « Auto » résolu : `"fr"` ou `"en"`.
#[tauri::command]
pub fn get_language() -> &'static str {
    i18n::current().code()
}

/// Tous les appareils déjà vus, connectés ou non (écran « Tous les appareils »).
#[tauri::command]
pub fn get_known_devices(state: State<AppState>) -> Vec<KnownDeviceView> {
    state.known_devices()
}

/// Oublie un appareil déconnecté : il disparaît de la liste jusqu'à ce qu'il
/// soit de nouveau détecté. Ses réglages (seuil, masqué) sont retirés aussi,
/// pour ne rien laisser traîner dans `settings.json`.
#[tauri::command]
pub fn forget_device(
    app: AppHandle,
    state: State<AppState>,
    id: String,
) -> Result<Vec<KnownDeviceView>, String> {
    if state.devices().iter().any(|d| d.id == id) {
        // Il reviendrait à la lecture suivante : on préfère le dire.
        return Err(i18n::tr(
            "cet appareil est connecté, éteins-le d'abord",
            "this device is connected, turn it off first",
        )
        .into());
    }
    if let Some(json) = state.forget_known(&id) {
        known::save(&app, &json);
    }
    state.forget_health(&id);
    crate::journal::forget(&app, &id);
    crate::resale::forget(&app, &id);
    if let Some(json) = state.pending_health_json(false) {
        crate::health::save(&app, &json);
    }
    state.forget_records(&id);
    if let Some(json) = state.pending_records_json(false) {
        crate::records::save(&app, &json);
    }
    app.state::<crate::fw_alerts::FwAlerts>().forget(&app, &id);
    state.forget_energy(&id);
    if let Some(json) = state.pending_energy_json(false) {
        crate::energy::save(&app, &json);
    }
    let mut settings = state.settings();
    let before = settings.clone();
    settings.hidden_devices.retain(|h| h != &id);
    settings.device_thresholds.remove(&id);
    settings.purchases.remove(&id);
    if settings != before {
        settings::save(&app, &settings)?;
        state.set_settings(settings);
    }
    // Il avait sa place (déconnectée) dans le widget : on la retire.
    poller::refresh_display(&app);
    Ok(state.known_devices())
}

/// Appareils branchés que BatteryStack ne sait pas encore lire, avec le
/// rapport prêt à envoyer (voir `contribute.rs`). `async` : l'énumération
/// HID prend quelques dizaines de millisecondes, hors du thread principal.
#[tauri::command]
pub async fn scan_unknown_devices() -> Vec<contribute::UnknownDevice> {
    let env = contribute::Env {
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        #[cfg(windows)]
        windows: contribute::hid::windows_version(),
        #[cfg(not(windows))]
        windows: String::new(),
    };
    if crate::sources::demo::is_enabled() {
        return contribute::unknown_devices(&contribute::demo_entries(), &env);
    }
    #[cfg(windows)]
    {
        contribute::unknown_devices(&contribute::hid::entries(), &env)
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// Ouvre l'issue préremplie dans le navigateur. Seule une adresse de
/// nouvelle issue du dépôt est acceptée : la page ne peut pas s'en servir
/// pour ouvrir autre chose.
#[tauri::command]
pub async fn open_device_report(url: String) -> Result<(), String> {
    if !contribute::is_issue_url(&url) {
        return Err("adresse refusée".to_string());
    }
    contribute::open_url(&url)
}

/// Écran « Diagnostic » : qualité de connexion de chaque appareil et
/// conseils (voir `diagnostic/`). `async` : la lecture du Wi-Fi passe par
/// un service Windows, hors du thread principal.
#[tauri::command]
pub async fn get_diagnostic(app: AppHandle) -> Diagnostic {
    let state = app.state::<AppState>();
    let known = state.known_devices();
    if crate::sources::demo::is_enabled() {
        return diag::demo(&known, crate::history::now());
    }
    let (links, since) = state.links();
    // Logiciels des marques : qui tourne, et leurs dongles lus ou non.
    let devices = state.devices();
    let read_sources: Vec<&str> = devices.iter().map(|d| d.source).collect();
    #[cfg(windows)]
    let plugged = diag::software::plugged(&contribute::hid::entries());
    #[cfg(not(windows))]
    let plugged = Vec::new();
    let software = diag::software::detect(&diag::software::processes(), &plugged, &read_sources);
    // Emplacement des dongles : hub, façade, voisins.
    #[cfg(windows)]
    let placement = diag::placement::windows::ports()
        .into_iter()
        .map(diag::placement::view)
        .collect();
    #[cfg(not(windows))]
    let placement = Vec::new();
    diag::build(
        links,
        &known,
        diag::wifi::current(),
        software,
        placement,
        since,
        state.settings().poll_interval_secs,
    )
}

/// État de l'API locale : adresse à copier, ou raison de l'échec.
#[tauri::command]
pub fn get_api_status() -> crate::local_api::ApiStatus {
    crate::local_api::status()
}

/// Partage la mesure d'autonomie d'un appareil avec le comparateur : ouvre
/// l'issue préremplie dans le navigateur (voir `compare.rs`). L'adresse est
/// fabriquée ici à partir du registre de santé, la page ne choisit que
/// l'appareil.
#[tauri::command]
pub async fn share_autonomy(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    let mut share = state
        .autonomy_share(&id)
        .ok_or_else(|| "pas encore de mesure".to_string())?;
    // Version de firmware et autonomie sur cette version, si assez mesurée.
    if let Some(extra) = app.state::<crate::fw_alerts::FwAlerts>().share_extra(&id) {
        share.extra = extra.lines();
    }
    let env = contribute::Env {
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        windows: String::new(),
    };
    contribute::open_url(&crate::compare::issue_url(&share, &env))
}

/// Appareil montré par la pop-up de survol du widget (voir `peek.rs`).
#[tauri::command]
pub fn peek_device() -> Option<String> {
    crate::peek::current()
}

/// La pop-up a mesuré son contenu : hauteur en pixels logiques.
#[tauri::command]
pub async fn peek_fit(app: AppHandle, height: f64) {
    crate::peek::fit(&app, height);
}

/// État du micro : coupé ou non, applis qui l'utilisent (voir `mic.rs`).
/// `async` : lu hors du thread principal, sans le ralentir.
#[tauri::command]
pub async fn mic_status() -> crate::mic::MicStatus {
    crate::mic::status()
}

/// Coupe ou rétablit tous les micros.
#[tauri::command]
pub async fn mic_set_all(app: AppHandle, muted: bool) -> Result<crate::mic::MicStatus, String> {
    let status = crate::mic::set_all_muted(muted)?;
    // La pastille du casque affiche tout de suite le micro coupé.
    crate::widget::refresh_mic(&app);
    Ok(status)
}

/// Coupe ou rétablit le micro pour une seule appli (« discord », « chrome »…).
#[tauri::command]
pub async fn mic_set_app(key: String, muted: bool) -> Result<crate::mic::MicStatus, String> {
    crate::mic::set_app_muted(&key, muted)
}

/// Alertes collectives de firmware qui concernent les appareils connus
/// (voir `fw_alerts.rs`), et la date du fichier public d'où elles viennent.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FirmwareAlerts {
    pub enabled: bool,
    pub updated: Option<String>,
    pub alerts: Vec<crate::fw_alerts::AlertView>,
}

#[tauri::command]
pub fn get_firmware_alerts(app: AppHandle, state: State<AppState>) -> FirmwareAlerts {
    let fw = app.state::<crate::fw_alerts::FwAlerts>();
    let settings = state.settings();
    let known: Vec<_> = state
        .known_devices()
        .into_iter()
        .filter(|k| !settings.is_hidden(&k.device.id))
        .collect();
    FirmwareAlerts {
        enabled: settings.community_alerts,
        updated: fw.updated(),
        alerts: if settings.community_alerts {
            fw.alerts(&known)
        } else {
            Vec::new()
        },
    }
}

/// Sensibilité de la souris Razer `id`, en DPI (`None` : autre marque,
/// souris endormie ou éteinte). `async` : dialogue HID hors du thread principal.
#[tauri::command]
pub async fn mouse_dpi(id: String) -> Option<u16> {
    #[cfg(windows)]
    {
        if id.starts_with("razer:") {
            return crate::sources::razer::hid::get_dpi(&id);
        }
    }
    let _ = id;
    None
}

/// Change la sensibilité de la souris Razer `id` ; renvoie la valeur relue.
#[tauri::command]
pub async fn set_mouse_dpi(id: String, dpi: u16) -> Result<u16, String> {
    #[cfg(windows)]
    {
        if id.starts_with("razer:") {
            if let Some(dpi) = crate::sources::razer::hid::set_dpi(&id, dpi) {
                return Ok(dpi);
            }
        }
    }
    let _ = (id, dpi);
    Err(crate::i18n::tr(
        "souris éteinte ou non prise en charge",
        "mouse off or not supported",
    )
    .to_string())
}

/// Change les réglages du casque (pop-up de survol). On écrit d'abord au
/// casque : s'il est éteint, rien n'est enregistré et l'erreur s'affiche.
/// `async` : l'écriture HID se fait hors du thread principal.
#[tauri::command]
pub async fn set_headset(
    app: AppHandle,
    state: State<'_, AppState>,
    prefs: crate::headset::HeadsetPrefs,
) -> Result<Settings, String> {
    let mut settings = state.settings();
    let prefs = prefs.sanitized();
    crate::headset::write(&crate::headset::changes(&settings.headset, &prefs))?;
    settings.headset = prefs;
    settings::save(&app, &settings)?;
    state.set_settings(settings.clone());
    Ok(settings)
}

/// Ouvre Paramètres > Applications > Démarrage, pour couper le lancement
/// automatique d'un logiciel de marque (écran « Diagnostic »). Adresse fixe :
/// la page ne peut rien ouvrir d'autre.
#[tauri::command]
pub async fn open_startup_apps() -> Result<(), String> {
    contribute::open_url("ms-settings:startupapps")
}
