//! Point d'entrée de BatteryStack : démarre Tauri et branche les modules.
//!
//! Carte des modules (détails dans `docs/architecture.md`) :
//! - `alerts.rs`   : quand notifier une batterie faible ;
//! - `autostart.rs` : lancement au démarrage de Windows (registre) ;
//! - `sources/`    : lecture des batteries (Bluetooth aujourd'hui, marques plus tard) ;
//! - `estimate.rs` : temps restant « à ton rythme », appris sur l'historique ;
//! - `firmware.rs` : version du firmware de chaque appareil, notée par les sources ;
//! - `game_mode.rs` : retenir les notifications pendant le plein écran ;
//! - `headset.rs` : réglages du casque (retour de voix, extinction, annonces) ;
//! - `health.rs`  : santé de la batterie, autonomie par charge mois après mois ;
//! - `warranty.rs` : date d'achat, fin de garantie et usure anormale ;
//! - `anomaly.rs` : décharge inhabituelle et sa cause probable ;
//! - `energy.rs`  : bilan énergie, recharges, kWh et habitudes de charge ;
//! - `history.rs` : historique de 7 jours pour les courbes des réglages ;
//! - `journal.rs` : journal de chaque appareil (nouveau, firmware, batterie remplacée…) ;
//! - `i18n.rs`    : langue de l'interface (français ou anglais) ;
//! - `known.rs`   : appareils déjà vus, affichés « Non connecté » quand ils disparaissent ;
//! - `onboarding.rs` : découverte au premier lancement (seuils choisis selon l'usage, récap) ;
//! - `local_api/` : API HTTP locale en lecture seule (Rainmeter, Stream Deck, Home Assistant) ;
//! - `records.rs`  : records d'autonomie et badges (« 30 jours sans tomber à 0 % ») ;
//! - `mic.rs`     : couper le micro, en entier ou pour certaines applis ;
//! - `peek.rs`    : pop-up qui s'ouvre au survol d'une pastille du widget ;
//! - `resale.rs`  : valeur de revente estimée et rapport partageable ;
//! - `report.rs`   : rapport de fin de semaine (réglages et notification du dimanche soir) ;
//! - `parts.rs`   : batterie de rechange de chaque appareil (remplaçable ?, guide, référence) ;
//! - `poller.rs`   : boucle qui lit les batteries toutes les N secondes ;
//! - `tray.rs`     : icône de la zone de notification, infobulle, menu ;
//! - `icon.rs`     : dessin des icônes (pictogramme + pourcentage) ;
//! - `taskbar.rs`  : thème et taille des icônes de la barre des tâches ;
//! - `summary.rs`  : résumé de toutes les batteries, ouvert par un raccourci clavier ;
//! - `settings.rs` : réglages enregistrés en JSON ;
//! - `state.rs`    : état partagé entre threads ;
//! - `commands.rs` : fonctions appelées par React ;
//! - `contribute.rs` : signaler un appareil non reconnu (issue GitHub préremplie) ;
//! - `diagnostic/` : écran « Diagnostic » (qualité de connexion, conseils) ;
//! - `widget/`     : widget optionnel posé sur la barre des tâches ;
//! - `window.rs`   : fenêtre de réglages, créée à la demande.
//!
//! Au repos, il n'y a aucune fenêtre : seulement l'icône du tray et le thread
//! de lecture.

mod alerts;
mod anomaly;
mod autostart;
mod commands;
mod compare;
mod contribute;
mod diagnostic;
mod energy;
mod estimate;
mod firmware;
mod game_mode;
mod headset;
mod health;
mod history;
mod i18n;
mod icon;
mod journal;
mod known;
mod local_api;
mod mic;
mod onboarding;
mod parts;
mod peek;
mod poller;
mod records;
mod report;
mod resale;
pub mod settings;
pub mod sources;
mod state;
mod summary;
mod taskbar;
mod tray;
mod voice;
mod warranty;
mod widget;
mod window;

use state::AppState;
use tauri::{Manager, RunEvent};

/// Argument passé par l'installateur (voir `src-tauri/nsis/hooks.nsh`) pour
/// fermer proprement l'appli avant une mise à jour ou une désinstallation :
/// l'historique est enregistré et les icônes quittent la zone de notification.
const QUIT_ARG: &str = "--quit";

fn asks_to_quit<S: AsRef<str>>(args: &[S]) -> bool {
    args.iter().any(|arg| arg.as_ref() == QUIT_ARG)
}

pub fn run() {
    let quit_requested = asks_to_quit(&std::env::args().collect::<Vec<_>>());
    let app = tauri::Builder::default()
        // Doit être le premier plugin : si l'appli tourne déjà, la 2e instance
        // se ferme et demande à la 1re d'ouvrir ses réglages.
        // Sauf si c'est Windows qui la relance au démarrage : on ne veut pas
        // de fenêtre qui s'ouvre toute seule à l'ouverture de session.
        // Avec `--quit`, c'est l'installateur qui demande à la 1re de se fermer.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if asks_to_quit(&args) {
                app.exit(0);
            } else if !autostart::launched_at_startup(&args) {
                window::open_settings(app);
            }
        }))
        .plugin(tauri_plugin_notification::init())
        .plugin(summary::plugin())
        .manage(AppState::default())
        .manage(journal::JournalState::default())
        .manage(resale::ResaleState::default())
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::save_settings,
            commands::get_devices,
            commands::refresh,
            commands::open_settings,
            commands::open_device,
            commands::close_summary,
            commands::get_history,
            commands::get_week_report,
            commands::get_health,
            commands::get_records,
            commands::get_warranties,
            commands::get_anomalies,
            commands::get_energy,
            commands::get_estimates,
            commands::get_language,
            commands::get_known_devices,
            commands::forget_device,
            commands::get_widget_previews,
            commands::get_autostart,
            commands::set_autostart,
            commands::scan_unknown_devices,
            commands::open_device_report,
            onboarding::get_onboarding,
            onboarding::onboarding_welcome,
            onboarding::onboarding_finish,
            onboarding::onboarding_restart,
            commands::get_diagnostic,
            commands::get_api_status,
            commands::announce_batteries,
            commands::share_autonomy,
            commands::peek_device,
            commands::peek_fit,
            commands::mic_status,
            commands::mic_set_all,
            commands::mic_set_app,
            commands::mouse_dpi,
            commands::set_mouse_dpi,
            commands::set_headset,
            journal::get_journal,
            resale::get_resale,
            resale::set_purchase_price,
            resale::save_resale_report,
            parts::get_parts,
            parts::open_part_link,
            commands::open_startup_apps
        ])
        .setup(move |app| {
            // `--quit` alors qu'aucune instance ne tournait : rien à fermer,
            // on s'arrête avant de créer la moindre icône.
            if quit_requested {
                std::process::exit(0);
            }
            let handle = app.handle().clone();
            let state = app.state::<AppState>();
            let settings = settings::load(&handle);
            // Langue de Windows, ou celle choisie dans les réglages : avant
            // tout texte affiché (notification, menu du tray…).
            i18n::apply(settings.language);
            // Entrée de démarrage écrite par une ancienne version (sans
            // guillemets) ou pour un autre emplacement de l'exe : on la remet
            // d'aplomb pour que le prochain démarrage de Windows fonctionne.
            autostart::repair();
            // Raccourci déjà pris par une autre appli : on démarre quand
            // même, sans raccourci, et on le dit (sinon le raccourci ne fait
            // rien sans qu'on sache pourquoi) ; les réglages permettent d'en
            // choisir un autre.
            if let Err(error) = summary::apply(
                &handle,
                &settings.summary_shortcut,
                &settings.voice_shortcut,
            ) {
                use tauri_plugin_notification::NotificationExt;
                let _ = handle
                    .notification()
                    .builder()
                    .title(i18n::tr("Raccourci indisponible", "Shortcut unavailable"))
                    .body(format!(
                        "{error}. {}",
                        i18n::tr(
                            "Choisis-en un autre dans les réglages.",
                            "Pick another one in the settings.",
                        )
                    ))
                    .show();
            }
            // API locale (si elle est activée) : elle lit l'état à chaque
            // requête, elle peut donc démarrer avant la première lecture.
            local_api::apply(&handle, &settings);
            state.set_settings(settings);
            let history = load_history(&handle);
            state.set_health(load_health(&handle, &history.history));
            state.set_records(load_records(&handle, &history.history));
            state.set_energy(load_energy(&handle, &history.history));
            state.set_history(history);
            state.set_known(load_known(&handle));
            journal::init(&handle, &state.known_devices());
            resale::init(&handle);
            state.set_last_report(report::load_last(&handle));
            // Découverte : premier lancement, mise à jour, ou état enregistré.
            let first_sample = state
                .history()
                .values()
                .filter_map(|samples| samples.first().map(|s| s.time()))
                .min();
            let discovery = onboarding::initial(&handle, first_sample, history::now());
            let welcome = discovery.get().pending_view() == Some("bienvenue");
            app.manage(discovery);
            state.set_warranty_sent(warranty::load(&handle));
            tray::create(&handle)?;
            widget::init(&handle);
            // Tout premier lancement (pas au démarrage de Windows) : la
            // fenêtre s'ouvre sur l'écran de bienvenue.
            if welcome && !autostart::launched_at_startup(&std::env::args().collect::<Vec<_>>()) {
                window::open_settings(&handle);
            }
            state.set_waker(poller::start(handle));
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("impossible de démarrer Voltine");

    app.run(|app, event| {
        // Juste avant de quitter : on écrit les derniers points de l'historique
        // et les fiches des appareils connus.
        if let RunEvent::Exit = event {
            if let Some(json) = app.state::<AppState>().pending_history_json() {
                history::save(app, &json);
            }
            if let Some(json) = app.state::<AppState>().pending_known_json() {
                known::save(app, &json);
            }
            if let Some(json) = app.state::<AppState>().pending_health_json(true) {
                health::save(app, &json);
            }
            if let Some(json) = app.state::<AppState>().pending_records_json(true) {
                records::save(app, &json);
            }
            journal::flush(app);
            if let Some(json) = app.state::<AppState>().pending_energy_json(true) {
                energy::save(app, &json);
            }
        }
        // Par défaut, Tauri quitte quand la dernière fenêtre est fermée.
        // Nous, on veut rester dans le tray : on annule cette sortie-là.
        // `code` vaut `None` dans ce cas, et `Some(..)` quand on appelle
        // `app.exit(0)` depuis le menu « Quitter », qu'on laisse passer.
        if let RunEvent::ExitRequested {
            code: None, api, ..
        } = event
        {
            api.prevent_exit();
        }
    });
}

/// Historique au démarrage : le fichier sur le disque, ou en mode démo une
/// semaine inventée (jamais écrite sur le disque).
fn load_history(app: &tauri::AppHandle) -> history::HistoryStore {
    if sources::demo::is_enabled() {
        let mut demo = history::History::default();
        for (id, samples) in sources::demo::history_seed(history::now()) {
            demo.insert(&id, samples);
        }
        return history::HistoryStore::new(demo, true);
    }
    history::HistoryStore::new(history::load(app), false)
}

/// Registre de santé au démarrage : le fichier sur le disque ; au premier
/// lancement de cette version, rempli avec l'historique de 7 jours ; en mode
/// démo, un an inventé (jamais écrit sur le disque).
fn load_health(app: &tauri::AppHandle, history: &history::History) -> health::HealthStore {
    if sources::demo::is_enabled() {
        let mut demo = health::Health::default();
        for (id, months) in sources::demo::health_seed(history::now()) {
            demo.insert(&id, months);
        }
        return health::HealthStore::new(demo, true);
    }
    let health = health::load(app).unwrap_or_else(|| health::Health::from_history(history));
    health::HealthStore::new(health, false)
}

/// Records au démarrage : le fichier sur le disque ; au premier lancement de
/// cette version, remplis avec l'historique de 7 jours ; en mode démo, deux
/// mois inventés (jamais écrits sur le disque).
fn load_records(app: &tauri::AppHandle, history: &history::History) -> records::RecordsStore {
    if sources::demo::is_enabled() {
        let mut demo = records::Records::default();
        for (id, device) in sources::demo::records_seed(history::now()) {
            demo.insert(&id, device);
        }
        return records::RecordsStore::new(demo, true);
    }
    let records = records::load(app).unwrap_or_else(|| records::Records::from_history(history));
    records::RecordsStore::new(records, false)
}

/// Registre énergie au démarrage : le fichier sur le disque ; au premier
/// lancement de cette version, rempli avec l'historique de 7 jours ; en mode
/// démo, six mois inventés (jamais écrits sur le disque).
fn load_energy(app: &tauri::AppHandle, history: &history::History) -> energy::EnergyStore {
    if sources::demo::is_enabled() {
        let mut demo = energy::Energy::default();
        for (id, device) in sources::demo::energy_seed(history::now()) {
            demo.insert(&id, device);
        }
        return energy::EnergyStore::new(demo, true);
    }
    let energy = energy::load(app).unwrap_or_else(|| energy::Energy::from_history(history));
    energy::EnergyStore::new(energy, false)
}

/// Appareils déjà vus au démarrage : le fichier sur le disque, ou en mode
/// démo un clavier « vu hier » (jamais écrit sur le disque).
fn load_known(app: &tauri::AppHandle) -> known::KnownStore {
    if sources::demo::is_enabled() {
        let mut demo = known::KnownDevices::default();
        for device in sources::demo::known_seed(history::now()) {
            demo.insert(device);
        }
        return known::KnownStore::new(demo, true);
    }
    known::KnownStore::new(known::load(app), false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quit_seulement_avec_l_argument_exact() {
        assert!(asks_to_quit(&["voltine.exe", "--quit"]));
        assert!(!asks_to_quit(&["voltine.exe", "--autostart"]));
        assert!(!asks_to_quit(&["voltine.exe", "--quitter"]));
    }
}
