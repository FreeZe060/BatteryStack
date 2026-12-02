//! Commandes appelées depuis React avec `invoke("nom_de_la_commande")`.
//!
//! C'est l'équivalent des routes d'une API : chaque fonction marquée
//! `#[tauri::command]` est déclarée dans `lib.rs` (`generate_handler!`)
//! et appelée côté front dans `src/api.ts`. Les arguments et les valeurs
//! de retour sont convertis en JSON automatiquement grâce à serde.

use crate::settings::{self, Settings};
use crate::sources::Device;
use crate::state::AppState;
use tauri::{AppHandle, State};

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
    settings::save(&app, &settings)?;
    state.set_settings(settings.clone());
    // On relit tout de suite pour appliquer seuil, appareils masqués, etc.
    state.wake_poller();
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
