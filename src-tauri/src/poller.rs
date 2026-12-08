//! La boucle de lecture : un thread qui dort la plupart du temps,
//! se réveille toutes les N secondes (60 par défaut), lit les batteries,
//! puis met à jour l'affichage.
//!
//! On utilise un simple thread et un canal (`mpsc`) plutôt qu'un runtime
//! asynchrone : c'est ce qu'il y a de plus léger pour « attendre puis agir ».
//!
//! Pour rester sobre, on ne touche à l'affichage que si quelque chose a
//! changé : la plupart des lectures donnent le même résultat que la
//! précédente, et dans ce cas l'appli ne fait rien d'autre que dormir.

use crate::anomaly;
use crate::energy;
use crate::game_mode::{self, Pending};
use crate::health;
use crate::history;
use crate::i18n::{is_french, tr};
use crate::known;
use crate::records;
use crate::report;
use crate::sources;
use crate::state::{AppState, Shown};
use crate::taskbar;
use crate::tray;
use crate::warranty;
use crate::widget;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

/// Nom de l'événement envoyé au front React quand la liste d'appareils change.
pub const DEVICES_EVENT: &str = "devices-updated";

/// Démarre le thread de lecture. Renvoie l'émetteur qui permet de le réveiller.
pub fn start(app: AppHandle) -> Sender<()> {
    let (wake_tx, wake_rx) = mpsc::channel::<()>();

    std::thread::spawn(move || {
        let mut sources = sources::all_sources();
        let demo_mode = sources::demo::is_enabled();
        loop {
            let (devices, reads) = sources::read_all_timed(&mut sources);
            let state = app.state::<AppState>();
            // Qualité de connexion : temps de réponse et décrochages, en
            // mémoire seulement (voir `diagnostic/link.rs`).
            if !demo_mode {
                state.record_links(
                    &reads,
                    history::now(),
                    state.settings().poll_interval_secs,
                    crate::diagnostic::user_active(),
                );
            }
            // `set_devices` renvoie `true` seulement si la lecture diffère
            // de la précédente.
            // Historique : un point si quelque chose a bougé, et le fichier
            // n'est réécrit qu'au plus toutes les 15 minutes.
            if let Some(json) = state.record_history(&devices, history::now()) {
                history::save(&app, &json);
            }
            // Santé de la batterie : registre mensuel, même rythme d'écriture.
            if let Some(json) = state.pending_health_json(false) {
                health::save(&app, &json);
            }
            // Records et badges : même rythme d'écriture.
            if let Some(json) = state.pending_records_json(false) {
                records::save(&app, &json);
            }
            // Journal de chaque appareil : nouveau, firmware, retour…
            crate::journal::observe(&app, &devices);
            // Bilan énergie : registre mensuel, même rythme d'écriture.
            if let Some(json) = state.pending_energy_json(false) {
                energy::save(&app, &json);
            }
            // Appareils déjà vus : la fiche de chacun suit sa dernière lecture,
            // pour pouvoir l'afficher « Non connecté » quand il disparaît.
            if let Some(json) = state.record_known(&devices, history::now()) {
                known::save(&app, &json);
            }
            if state.set_devices(devices) {
                // Si la fenêtre de réglages est fermée, personne n'écoute.
                let _ = app.emit(DEVICES_EVENT, state.devices());
            }
            refresh_display(&app);

            // En mode démo, on relit toutes les 3 secondes pour voir bouger l'icône.
            let interval = if demo_mode {
                sources::demo::DEMO_INTERVAL
            } else {
                Duration::from_secs(state.settings().poll_interval_secs)
            };
            // On attend soit la fin de l'intervalle, soit un réveil manuel
            // (« Actualiser », intervalle modifié). Si l'émetteur a disparu,
            // l'appli se ferme : on sort de la boucle.
            match wake_rx.recv_timeout(interval) {
                Ok(()) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    });

    wake_tx
}

/// Demande une lecture immédiate des périphériques (menu « Actualiser »).
pub fn refresh_now(app: &AppHandle) {
    app.state::<AppState>().wake_poller();
}

/// Met à jour le tray et les notifications à partir de la dernière lecture,
/// sans interroger le matériel. Appelé après chaque lecture et quand un
/// réglage change (seuil, appareils masqués).
pub fn refresh_display(app: &AppHandle) {
    let state = app.state::<AppState>();
    let settings = state.settings();
    let visible: Vec<_> = state
        .devices()
        .into_iter()
        .filter(|d| !settings.is_hidden(&d.id))
        .collect();

    // Thème clair/sombre et échelle de l'écran : relus à chaque fois (une
    // lecture du registre, quasi gratuite) pour suivre les changements.
    let style = taskbar::current_style();

    // Redessiner les icônes coûte peu, mais rien est encore moins cher :
    // on ne le fait que si ce qui est affiché change vraiment.
    // Temps restant de chaque appareil, pour les infobulles. Il ne change
    // qu'avec un nouveau point d'historique : l'arrondi (10 min, 1 h) évite
    // de redessiner à chaque lecture.
    let estimates = state.estimates(&visible, history::now());
    // Le widget montre aussi les appareils déconnectés, à leur place, avec
    // un logo rouge au lieu du pourcentage.
    let widget_items = if settings.taskbar_widget {
        let connected = state.devices();
        state.with_widget_slots(&connected, |slots| widget::items(slots, &settings))
    } else {
        Vec::new()
    };
    let shown = Shown {
        devices: visible.clone(),
        estimates: estimates.clone(),
        thresholds: visible
            .iter()
            .map(|d| settings.threshold_for(&d.id))
            .collect(),
        style,
        widget: settings.taskbar_widget,
        widget_items: widget_items.clone(),
        lang: crate::i18n::current(),
    };
    if state.set_shown(shown) {
        tray::update(app, &visible, &estimates, &settings, style);
        widget::update(app, widget_items, &settings);
    }

    // Mode jeu : tant qu'une appli est en plein écran, les notifications
    // attendent ; à la sortie, celles en attente partent en une seule.
    let hold = settings.quiet_in_fullscreen && game_mode::user_is_busy();
    if !hold {
        if let Some((title, body)) = state.release_notifications() {
            show(app, &title, &body);
        }
    }
    let notify = |item: Pending| {
        if hold {
            state.hold_notification(item);
        } else {
            show(app, &item.title, &item.body);
        }
    };

    let newly_low = state.check_alerts(&visible, &settings);
    if settings.notify_low_battery {
        for device in newly_low {
            let (name, percent) = (&device.name, device.percent);
            notify(Pending {
                key: format!("low:{}", device.id),
                title: tr("Batterie faible", "Low battery").into(),
                body: if is_french() {
                    format!("{name} : {percent} %")
                } else {
                    format!("{name}: {percent}%")
                },
                line: if is_french() {
                    format!("{name} : batterie faible ({percent} %)")
                } else {
                    format!("{name}: low battery ({percent}%)")
                },
            });
        }
    }

    for item in warranty_alerts(app, &settings) {
        notify(item);
    }

    // Décharge inhabituelle : une notification par appareil et par jour.
    if settings.notify_anomaly && !sources::demo::is_enabled() {
        let now = history::now();
        for (device, found) in state.anomalies(&visible, now) {
            if !state.should_notify_anomaly(&device.id, now) {
                continue;
            }
            let name = &device.name;
            let cause = anomaly::cause_text(found.cause, device.kind, is_french());
            let ratio = if is_french() {
                format!("{:.1}", found.ratio).replace('.', ",")
            } else {
                format!("{:.1}", found.ratio)
            };
            notify(Pending {
                key: format!("anomaly:{}", device.id),
                title: if is_french() {
                    format!("{name} se vide vite")
                } else {
                    format!("{name} is draining fast")
                },
                body: if is_french() {
                    format!("{ratio}× plus vite que d'habitude. Cause probable : {cause}.")
                } else {
                    format!("{ratio}× faster than usual. Likely cause: {cause}.")
                },
                line: if is_french() {
                    format!("{name} : se vide {ratio}× plus vite que d'habitude")
                } else {
                    format!("{name}: draining {ratio}× faster than usual")
                },
            });
        }
    }

    if let Some(item) = weekly_report(app, &settings) {
        notify(item);
    }

    // Découverte : au bout de 3 jours, seuils choisis et récap prêt.
    if let Some((title, body)) = crate::onboarding::tick(app, history::now()) {
        notify(Pending {
            key: "onboarding".into(),
            line: body.clone(),
            title,
            body,
        });
    }

    let newly_full = state.check_full_charge(&visible);
    if settings.notify_full_charge {
        for device in newly_full {
            let name = &device.name;
            notify(Pending {
                key: format!("full:{}", device.id),
                title: tr("Charge terminée", "Fully charged").into(),
                body: if is_french() {
                    format!("{name} est chargé à 100 %, tu peux le débrancher.")
                } else {
                    format!("{name} is charged to 100%, you can unplug it.")
                },
                line: if is_french() {
                    format!("{name} : chargé à 100 %")
                } else {
                    format!("{name}: charged to 100%")
                },
            });
        }
    }
}

/// Rapport de la semaine (`report.rs`) : le dimanche à partir de 19 h, une
/// fois par semaine, si le réglage est actif. Les appareils masqués n'y
/// sont pas.
fn weekly_report(app: &AppHandle, settings: &crate::settings::Settings) -> Option<Pending> {
    if !settings.weekly_report || sources::demo::is_enabled() {
        return None;
    }
    let state = app.state::<AppState>();
    let key = report::due(report::local_now(), state.last_report().as_deref())?;
    // Noté avant l'envoi : une semaine vide ne doit pas être réévaluée à
    // chaque lecture de la soirée.
    state.set_last_report(Some(key.clone()));
    report::save_last(app, &key);

    let weeks: Vec<_> = state
        .week_report(history::now())
        .into_iter()
        .filter(|w| !settings.is_hidden(&w.id))
        .collect();
    let known = state.known_devices();
    let named: Vec<report::Named> = weeks
        .iter()
        .filter_map(|week| {
            let device = &known.iter().find(|k| k.device.id == week.id)?.device;
            Some(report::Named {
                week,
                name: &device.name,
                kind: device.kind,
            })
        })
        .collect();
    let (title, body) = report::notification(&named, is_french())?;
    Some(Pending {
        key: format!("week:{key}"),
        line: body.clone(),
        title,
        body,
    })
}

/// Fin de garantie proche et usure anormale (`warranty.rs`) : une alerte
/// par appareil et par date de fin, gardée dans `warranty.json`.
fn warranty_alerts(app: &AppHandle, settings: &crate::settings::Settings) -> Vec<Pending> {
    if settings.purchases.is_empty() || sources::demo::is_enabled() {
        return Vec::new();
    }
    let state = app.state::<AppState>();
    let known = state.known_devices();
    let french = is_french();
    let mut items = Vec::new();
    for (id, view) in state.warranties(history::now()) {
        if !view.act_now || settings.is_hidden(&id) {
            continue;
        }
        let Some(sent) = state.mark_warranty_sent(warranty::alert_key(&id, &view)) else {
            continue;
        };
        warranty::save(app, &sent);
        let name = known
            .iter()
            .find(|k| k.device.id == id)
            .map(|k| k.device.name.clone())
            .unwrap_or_else(|| id.clone());
        let end = warranty::long_date(&view.end_date, french);
        let health = view.health.unwrap_or(0);
        items.push(Pending {
            key: format!("warranty:{id}"),
            title: if french {
                format!("Garantie : {name}")
            } else {
                format!("Warranty: {name}")
            },
            body: if french {
                format!(
                    "Sa batterie s'use plus vite que la normale ({health} % de santé, {} % attendus). La garantie se termine le {end} : pense à contacter le fabricant.",
                    view.expected_health
                )
            } else {
                format!(
                    "Its battery is wearing faster than normal ({health}% health, {}% expected). The warranty ends on {end}: consider contacting the manufacturer.",
                    view.expected_health
                )
            },
            line: if french {
                format!("{name} : usure anormale, garantie jusqu'au {end}")
            } else {
                format!("{name}: abnormal wear, warranty ends {end}")
            },
        });
    }
    items
}

/// Affiche une notification Windows. Un échec (notifications coupées par
/// l'utilisateur) n'a pas de conséquence : on l'ignore.
fn show(app: &AppHandle, title: &str, body: &str) {
    let _ = app.notification().builder().title(title).body(body).show();
}
