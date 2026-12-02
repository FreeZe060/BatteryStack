//! La boucle de lecture : un thread qui dort la plupart du temps,
//! se réveille toutes les N secondes (60 par défaut), lit les batteries,
//! puis met à jour le tray et la fenêtre de réglages si elle est ouverte.
//!
//! On utilise un simple thread et un canal (`mpsc`) plutôt qu'un runtime
//! asynchrone : c'est ce qu'il y a de plus léger pour « attendre puis agir ».

use crate::sources::{self, Device};
use crate::state::AppState;
use crate::tray;
use std::collections::HashSet;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

/// Nom de l'événement envoyé au front React après chaque lecture.
pub const DEVICES_EVENT: &str = "devices-updated";

/// Écart au-dessus du seuil avant de pouvoir re-notifier un appareil :
/// évite une notification à chaque oscillation 20 % ↔ 21 %.
const ALERT_HYSTERESIS: u8 = 5;

/// Démarre le thread de lecture. Renvoie l'émetteur qui permet de le réveiller.
pub fn start(app: AppHandle) -> Sender<()> {
    let (wake_tx, wake_rx) = mpsc::channel::<()>();

    std::thread::spawn(move || {
        let mut sources = sources::all_sources();
        // Appareils déjà signalés comme faibles, pour ne pas notifier en boucle.
        let mut alerted: HashSet<String> = HashSet::new();

        loop {
            let devices = sources::read_all(&mut sources);
            publish(&app, devices, &mut alerted);

            let interval = app.state::<AppState>().settings().poll_interval_secs;
            // On attend soit la fin de l'intervalle, soit un réveil manuel
            // (« Actualiser », réglages modifiés). Si l'émetteur a disparu,
            // l'appli se ferme : on sort de la boucle.
            match wake_rx.recv_timeout(Duration::from_secs(interval)) {
                Ok(()) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    });

    wake_tx
}

/// Demande une lecture immédiate (menu « Actualiser », changement de réglages).
pub fn refresh_now(app: &AppHandle) {
    app.state::<AppState>().wake_poller();
}

/// Mémorise la lecture, met à jour le tray, prévient le front, notifie si besoin.
fn publish(app: &AppHandle, devices: Vec<Device>, alerted: &mut HashSet<String>) {
    let state = app.state::<AppState>();
    let settings = state.settings();
    state.set_devices(devices.clone());

    let visible: Vec<Device> = devices
        .into_iter()
        .filter(|d| !settings.is_hidden(&d.id))
        .collect();

    tray::update(app, &visible, &settings);
    // Si la fenêtre de réglages est fermée, personne n'écoute : ça ne coûte rien.
    let _ = app.emit(DEVICES_EVENT, state.devices());

    for device in &visible {
        let low = device.percent <= settings.low_battery_threshold;
        let recovered = device.percent
            > settings
                .low_battery_threshold
                .saturating_add(ALERT_HYSTERESIS);
        if low && alerted.insert(device.id.clone()) && settings.notify_low_battery {
            let _ = app
                .notification()
                .builder()
                .title("Batterie faible")
                .body(format!("{} : {} %", device.name, device.percent))
                .show();
        } else if recovered {
            alerted.remove(&device.id);
        }
    }
}
