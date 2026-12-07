//! Découverte automatique (« onboarding ») : au premier lancement,
//! BatteryStack reconnaît les appareils, observe l'usage réel pendant
//! quelques jours, choisit un seuil d'alerte pour chaque appareil, puis
//! montre un récap.
//!
//! ## Les étapes
//!
//! 1. **Bienvenue** (`welcomed == false`) : au tout premier lancement, la
//!    fenêtre s'ouvre sur l'écran « Bienvenue », qui montre les appareils au
//!    fur et à mesure qu'ils sont détectés. L'observation commence tout de
//!    suite, même si on ferme la fenêtre sans rien lire.
//! 2. **Observation** (`Stage::Learning`) : rien à faire, l'historique de
//!    7 jours (`history.rs`) se remplit tout seul.
//! 3. **Récap prêt** (`Stage::Ready`) : après [`LEARN_SECS`] (3 jours), on
//!    calcule un seuil par appareil, on l'applique aux appareils qui n'ont
//!    pas déjà le leur, et une notification prévient. La prochaine ouverture
//!    des réglages arrive directement sur l'écran « Ton récap ».
//! 4. **Terminé** (`Stage::Done`) : l'utilisateur a lu le récap (ou a
//!    préféré régler ses seuils lui-même). Le réglage « Relancer la
//!    découverte » repart de l'étape 2.
//!
//! ## Le seuil choisi
//!
//! L'alerte « batterie faible » doit laisser le temps de finir ce qu'on est
//! en train de faire. On mesure donc :
//!
//! - la **vitesse de décharge** réelle (% par heure, pauses comprises), la
//!   même que pour le temps restant (`estimate::rates`) ;
//! - la **session type** : durée médiane des périodes où l'appareil reste
//!   allumé sans charger (points à moins de 40 minutes d'écart), bornée
//!   entre 1 h et 4 h (une souris jamais éteinte ferait sinon des
//!   « sessions » de plusieurs jours).
//!
//! Seuil = ce que coûte une session type, plus 20 % de marge, arrondi aux
//! 5 % du dessus, entre 5 % et 40 %. Exemple : 4,5 %/h et des sessions de
//! 2 h 30 → 11 % la session → 13,5 % avec la marge → alerte à 15 %.
//!
//! Un appareil qui n'a pas assez servi garde le seuil par défaut, et un
//! seuil choisi à la main n'est jamais écrasé : le récap propose seulement
//! le nôtre.
//!
//! Emplacement : `%APPDATA%\fr.freeze060.batterystack\onboarding.json`.
//! La logique est pure et testée ; seuls `load` et `save` touchent au disque.

use crate::estimate;
use crate::history::Sample;
use crate::sources::DeviceKind;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

const DAY_SECS: u64 = 24 * 3600;
/// Durée d'observation avant de choisir les seuils.
pub const LEARN_SECS: u64 = 3 * DAY_SECS;
/// Sans aucune mesure exploitable au bout de 3 jours, on attend encore,
/// jusqu'à 7 jours au plus.
pub const MAX_LEARN_SECS: u64 = 7 * DAY_SECS;
/// Écart maximal entre deux points d'un appareil resté allumé (l'historique
/// ajoute un point au moins toutes les 30 minutes).
const ON_GAP_SECS: u64 = 40 * 60;
/// Une session plus courte ne compte pas (allumé pour vérifier un truc).
const MIN_SESSION_SECS: u64 = 15 * 60;
/// Bornes de la session type, en heures.
const MIN_SESSION_HOURS: f64 = 1.0;
const MAX_SESSION_HOURS: f64 = 4.0;
/// Session type quand on n'a pas pu en mesurer deux.
const DEFAULT_SESSION_HOURS: f64 = 2.0;
/// Marge au-dessus de ce que coûte une session type.
const MARGIN: f64 = 1.2;
/// Bornes du seuil choisi.
pub const MIN_THRESHOLD: u8 = 5;
pub const MAX_THRESHOLD: u8 = 40;

/// Événement envoyé aux fenêtres quand l'étape change (voir `src/api.ts`).
pub const EVENT: &str = "onboarding-updated";

const FILE_NAME: &str = "onboarding.json";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Stage {
    #[default]
    Learning,
    Ready,
    Done,
}

/// Pourquoi ce seuil (le front en tire sa phrase d'explication).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Reason {
    /// Calculé sur les sessions mesurées.
    Sessions,
    /// Calculé sur la vitesse de décharge, sans session type mesurée.
    Pace,
    /// Pas assez servi : seuil par défaut.
    NotEnoughData,
}

/// Le récap d'un appareil.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceRecap {
    pub id: String,
    pub name: String,
    pub kind: DeviceKind,
    /// Heures allumé par jour, en moyenne sur la période observée.
    pub hours_per_day: f64,
    /// Durée de la session type, en minutes (`None` : moins de deux sessions).
    pub session_minutes: Option<u32>,
    /// Ce que coûte une session type, en % (avant la marge).
    pub session_cost: Option<u8>,
    /// Vitesse de décharge, en % par heure.
    pub drain_per_hour: Option<f64>,
    /// Sessions mesurées.
    pub sessions: u32,
    /// Seuil proposé (`None` : pas assez de mesures).
    pub suggested: Option<u8>,
    /// Le seuil proposé a été appliqué (l'appareil n'avait pas le sien).
    pub applied: bool,
    /// Seuil propre que l'utilisateur avait déjà, laissé tel quel.
    pub kept: Option<u8>,
    pub reason: Reason,
}

/// L'état de la découverte, tel qu'il est écrit sur le disque.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Onboarding {
    pub stage: Stage,
    /// Début de l'observation (secondes Unix).
    pub started_at: u64,
    /// L'écran « Bienvenue » a été lu (ou n'a pas lieu d'être).
    pub welcomed: bool,
    /// Fin de l'observation, quand le récap a été calculé.
    pub ready_at: Option<u64>,
    pub recap: Vec<DeviceRecap>,
}

/// Ce que reçoit le front (`get_onboarding`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OnboardingView {
    #[serde(flatten)]
    pub onboarding: Onboarding,
    /// Fin prévue de l'observation (secondes Unix).
    pub ends_at: u64,
    pub learn_days: u64,
}

impl Onboarding {
    /// Premier lancement : bienvenue, puis observation.
    pub fn first_run(now: u64) -> Self {
        Onboarding {
            started_at: now,
            ..Default::default()
        }
    }

    /// Mise à jour depuis une version sans découverte : pas d'écran de
    /// bienvenue, mais l'historique déjà là compte (le récap arrive au plus
    /// tard 3 jours après la première mesure).
    pub fn upgrade(first_sample: Option<u64>, now: u64) -> Self {
        Onboarding {
            started_at: first_sample.unwrap_or(now).min(now),
            welcomed: true,
            ..Default::default()
        }
    }

    pub fn view(&self) -> OnboardingView {
        OnboardingView {
            onboarding: self.clone(),
            ends_at: self.started_at + LEARN_SECS,
            learn_days: LEARN_SECS / DAY_SECS,
        }
    }

    /// Écran sur lequel ouvrir les réglages, s'il y en a un à montrer.
    pub fn pending_view(&self) -> Option<&'static str> {
        if !self.welcomed && self.stage == Stage::Learning {
            Some("bienvenue")
        } else if self.stage == Stage::Ready {
            Some("recap")
        } else {
            None
        }
    }

    /// `true` s'il est temps de calculer le récap. `has_data` : au moins un
    /// appareil a assez servi pour mesurer sa décharge ; `any_device` : au
    /// moins un appareil a été vu (sinon il n'y a rien à récapituler).
    pub fn due(&self, now: u64, has_data: bool, any_device: bool) -> bool {
        if self.stage != Stage::Learning || !any_device {
            return false;
        }
        let elapsed = now.saturating_sub(self.started_at);
        elapsed >= MAX_LEARN_SECS || (elapsed >= LEARN_SECS && has_data)
    }
}

/// Ce que l'observation a appris d'un appareil.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Usage {
    pub hours_per_day: f64,
    /// Durée médiane des sessions, en secondes (au moins deux sessions).
    pub session_secs: Option<u64>,
    pub sessions: u32,
    pub drain_per_hour: Option<f64>,
}

/// Mesure l'usage d'un appareil à partir de son historique.
pub fn usage(samples: &[Sample], now: u64) -> Usage {
    let mut sessions: Vec<u64> = Vec::new();
    let mut current = 0u64;
    let mut on = 0u64;
    let close = |current: &mut u64, sessions: &mut Vec<u64>| {
        if *current >= MIN_SESSION_SECS {
            sessions.push(*current);
        }
        *current = 0;
    };
    for pair in samples.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let dt = b.time().saturating_sub(a.time());
        if dt > ON_GAP_SECS {
            // Éteint entre les deux : la session s'arrête.
            close(&mut current, &mut sessions);
            continue;
        }
        on += dt;
        if a.charging() || b.charging() {
            // Branché : ce n'est plus une session sur batterie.
            close(&mut current, &mut sessions);
        } else {
            current += dt;
        }
    }
    close(&mut current, &mut sessions);

    let span = samples
        .first()
        .map(|s| now.saturating_sub(s.time()))
        .unwrap_or(0)
        .max(DAY_SECS);
    sessions.sort_unstable();
    let session_secs = (sessions.len() >= 2).then(|| sessions[sessions.len() / 2]);
    Usage {
        hours_per_day: on as f64 / 3600.0 / (span as f64 / DAY_SECS as f64),
        session_secs,
        sessions: sessions.len() as u32,
        drain_per_hour: estimate::rates(samples, now).0,
    }
}

/// Seuil proposé, son explication, et ce que coûte une session type.
pub fn suggest(usage: &Usage) -> (Option<u8>, Option<u8>, Reason) {
    let Some(rate) = usage.drain_per_hour else {
        return (None, None, Reason::NotEnoughData);
    };
    let (hours, reason) = match usage.session_secs {
        Some(secs) => (secs as f64 / 3600.0, Reason::Sessions),
        None => (DEFAULT_SESSION_HOURS, Reason::Pace),
    };
    let cost = rate * hours.clamp(MIN_SESSION_HOURS, MAX_SESSION_HOURS);
    let threshold = ((cost * MARGIN / 5.0).ceil() * 5.0)
        .clamp(f64::from(MIN_THRESHOLD), f64::from(MAX_THRESHOLD)) as u8;
    let cost = cost.round().clamp(1.0, 100.0) as u8;
    (Some(threshold), Some(cost), reason)
}

/// Un appareil à récapituler : identifiant, nom, type, seuil propre actuel.
pub struct Candidate<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub kind: DeviceKind,
    pub own_threshold: Option<u8>,
    pub samples: &'a [Sample],
}

/// Calcule le récap. Les appareils sans aucune mesure n'y sont pas.
pub fn recap(candidates: &[Candidate], now: u64) -> Vec<DeviceRecap> {
    let mut out: Vec<DeviceRecap> = candidates
        .iter()
        .filter(|c| c.samples.len() >= 2)
        .map(|c| {
            let usage = usage(c.samples, now);
            let (suggested, session_cost, reason) = suggest(&usage);
            DeviceRecap {
                id: c.id.to_string(),
                name: c.name.to_string(),
                kind: c.kind,
                hours_per_day: (usage.hours_per_day * 10.0).round() / 10.0,
                session_minutes: usage
                    .session_secs
                    .map(|s| estimate::round_minutes(s as f64 / 60.0)),
                session_cost,
                drain_per_hour: usage.drain_per_hour.map(|r| (r * 10.0).round() / 10.0),
                sessions: usage.sessions,
                suggested,
                applied: suggested.is_some() && c.own_threshold.is_none(),
                kept: c.own_threshold,
                reason,
            }
        })
        .collect();
    // Le plus utilisé d'abord.
    out.sort_by(|a, b| b.hours_per_day.total_cmp(&a.hours_per_day));
    out
}

/// L'état de la découverte, partagé entre threads (`app.manage`).
pub struct Store {
    pub onboarding: Mutex<Onboarding>,
    /// Mode démo : rien n'est écrit sur le disque.
    in_memory_only: bool,
}

impl Store {
    pub fn new(onboarding: Onboarding, in_memory_only: bool) -> Self {
        Store {
            onboarding: Mutex::new(onboarding),
            in_memory_only,
        }
    }

    pub fn get(&self) -> Onboarding {
        self.onboarding.lock().unwrap().clone()
    }

    /// Modifie l'état et l'enregistre.
    pub fn update(&self, app: &AppHandle, change: impl FnOnce(&mut Onboarding)) -> Onboarding {
        let mut onboarding = self.onboarding.lock().unwrap();
        change(&mut onboarding);
        let copy = onboarding.clone();
        drop(onboarding);
        if !self.in_memory_only {
            save(app, &copy);
        }
        copy
    }
}

/// À chaque lecture : s'il est temps, calcule le récap, applique les seuils
/// proposés et renvoie la notification à envoyer (titre, texte).
pub fn tick(app: &AppHandle, now: u64) -> Option<(String, String)> {
    use crate::i18n::is_french;
    use crate::state::AppState;
    let store = app.try_state::<Store>()?;
    let state = app.state::<AppState>();
    // Le plus souvent, l'observation est finie ou loin de l'être : on
    // s'arrête là sans rien copier.
    {
        let onboarding = store.onboarding.lock().unwrap();
        if onboarding.stage != Stage::Learning || now < onboarding.started_at + LEARN_SECS {
            return None;
        }
    }
    let mut settings = state.settings();
    let history = state.history();
    let known = state.known_devices();
    let candidates: Vec<Candidate> = known
        .iter()
        .filter(|k| !settings.is_hidden(&k.device.id))
        .map(|k| Candidate {
            id: &k.device.id,
            name: &k.device.name,
            kind: k.device.kind,
            own_threshold: settings.device_thresholds.get(&k.device.id).copied(),
            samples: history.get(&k.device.id).map(Vec::as_slice).unwrap_or(&[]),
        })
        .collect();
    let devices = recap(&candidates, now);
    let has_data = devices.iter().any(|d| d.suggested.is_some());
    if !store.get().due(now, has_data, !devices.is_empty()) {
        return None;
    }

    // Les seuils proposés, pour les appareils qui n'ont pas déjà le leur.
    let applied: Vec<_> = devices.iter().filter(|d| d.applied).collect();
    for device in &applied {
        if let Some(threshold) = device.suggested {
            settings
                .device_thresholds
                .insert(device.id.clone(), threshold);
        }
    }
    if !applied.is_empty() && !crate::sources::demo::is_enabled() {
        let _ = crate::settings::save(app, &settings);
    }
    state.set_settings(settings);
    let count = applied.len();
    store.update(app, |o| {
        o.stage = Stage::Ready;
        o.ready_at = Some(now);
        o.recap = devices;
    });
    let _ = tauri::Emitter::emit(app, EVENT, ());

    let title = crate::i18n::tr("Ton récap est prêt", "Your recap is ready").to_string();
    let body = if is_french() {
        match count {
            0 => "J'ai observé ton usage. Ouvre BatteryStack pour voir le récap.".to_string(),
            1 => "J'ai observé ton usage et réglé l'alerte d'un appareil. Ouvre BatteryStack pour voir le récap.".to_string(),
            n => format!("J'ai observé ton usage et réglé l'alerte de {n} appareils. Ouvre BatteryStack pour voir le récap."),
        }
    } else {
        match count {
            0 => "I've watched how you use your devices. Open BatteryStack to see the recap.".to_string(),
            1 => "I've watched how you use your devices and tuned one alert. Open BatteryStack to see the recap.".to_string(),
            n => format!("I've watched how you use your devices and tuned {n} alerts. Open BatteryStack to see the recap."),
        }
    };
    Some((title, body))
}

/// État de départ : le fichier, ou premier lancement, ou mise à jour.
/// En mode démo : découverte terminée (« Relancer » la rejoue en mémoire).
pub fn initial(app: &AppHandle, first_sample: Option<u64>, now: u64) -> Store {
    if crate::sources::demo::is_enabled() {
        let done = Onboarding {
            stage: Stage::Done,
            welcomed: true,
            started_at: now,
            ..Default::default()
        };
        return Store::new(done, true);
    }
    let onboarding = match load(app) {
        Some(onboarding) => onboarding,
        None => {
            let fresh = if ran_before(app) {
                Onboarding::upgrade(first_sample, now)
            } else {
                Onboarding::first_run(now)
            };
            save(app, &fresh);
            fresh
        }
    };
    Store::new(onboarding, false)
}

/// Écran à montrer à l'ouverture des réglages (bienvenue ou récap).
pub fn pending_view(app: &AppHandle) -> Option<&'static str> {
    app.try_state::<Store>()?.get().pending_view()
}

// ---------------------------------------------------------------------------
// Commandes appelées par React (déclarées dans `lib.rs`, voir `src/api.ts`).
// ---------------------------------------------------------------------------

/// État de la découverte, pour les écrans « Bienvenue » et « Ton récap ».
#[tauri::command]
pub fn get_onboarding(store: tauri::State<Store>) -> OnboardingView {
    store.get().view()
}

/// L'écran de bienvenue est lu. `skip` : « je règle mes seuils moi-même »,
/// la découverte s'arrête là.
#[tauri::command]
pub fn onboarding_welcome(
    app: AppHandle,
    store: tauri::State<Store>,
    skip: bool,
) -> OnboardingView {
    store
        .update(&app, |o| {
            o.welcomed = true;
            if skip {
                o.stage = Stage::Done;
            }
        })
        .view()
}

/// Le récap est lu : la découverte est terminée.
#[tauri::command]
pub fn onboarding_finish(app: AppHandle, store: tauri::State<Store>) -> OnboardingView {
    store.update(&app, |o| o.stage = Stage::Done).view()
}

/// « Relancer la découverte » : on repart de l'historique déjà là (7 jours
/// au plus). S'il couvre déjà 3 jours, le récap est prêt tout de suite.
/// Les seuils posés par la découverte précédente sont retirés, pour être
/// recalculés ; ceux choisis à la main restent.
#[tauri::command]
pub fn onboarding_restart(
    app: AppHandle,
    store: tauri::State<Store>,
) -> Result<OnboardingView, String> {
    use crate::state::AppState;
    let state = app.state::<AppState>();
    let now = crate::history::now();
    let previous = store.get();
    let mut settings = state.settings();
    let before = settings.clone();
    for device in previous.recap.iter().filter(|d| d.applied) {
        if settings.device_thresholds.get(&device.id) == device.suggested.as_ref() {
            settings.device_thresholds.remove(&device.id);
        }
    }
    if settings != before {
        if !crate::sources::demo::is_enabled() {
            crate::settings::save(&app, &settings)?;
        }
        state.set_settings(settings);
    }
    let first = state
        .history()
        .values()
        .filter_map(|samples| samples.first().map(Sample::time))
        .min();
    store.update(&app, |o| *o = Onboarding::upgrade(first, now));
    // Récap tout de suite si l'historique suffit (pas de notification :
    // l'utilisateur a la fenêtre sous les yeux).
    let _ = tick(&app, now);
    crate::poller::refresh_display(&app);
    Ok(store.get().view())
}

fn path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join(FILE_NAME))
}

/// L'état enregistré, ou `None` si le fichier n'existe pas encore.
pub fn load(app: &AppHandle) -> Option<Onboarding> {
    let json = std::fs::read_to_string(path(app)?).ok()?;
    serde_json::from_str(&json).ok()
}

/// `true` si l'appli a déjà tourné sur ce PC (réglages ou historique déjà
/// écrits) : c'est une mise à jour, pas un premier lancement.
pub fn ran_before(app: &AppHandle) -> bool {
    app.path()
        .app_config_dir()
        .map(|dir| dir.join("settings.json").exists() || dir.join("history.json").exists())
        .unwrap_or(false)
}

pub fn save(app: &AppHandle, onboarding: &Onboarding) {
    let Some(path) = path(app) else { return };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_string(onboarding) {
        let _ = std::fs::write(path, json);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: u64 = 3600;
    const T0: u64 = 1_765_000_000;

    /// Une session : un point toutes les 30 minutes pendant `hours`, en
    /// perdant `per_hour` % par heure.
    fn session(start: u64, from: u8, hours: u64, per_hour: u8) -> Vec<Sample> {
        (0..=hours * 2)
            .map(|i| {
                let lost = (i as u32 * u32::from(per_hour) / 2) as u8;
                Sample(start + i * 1800, from.saturating_sub(lost), 0)
            })
            .collect()
    }

    /// Trois jours avec une session de `hours` par soir.
    fn three_evenings(hours: u64, per_hour: u8) -> Vec<Sample> {
        let mut out = Vec::new();
        for day in 0..3u64 {
            let from = 100 - (day as u8) * (hours as u8) * per_hour;
            out.extend(session(T0 + day * DAY_SECS, from, hours, per_hour));
        }
        out
    }

    #[test]
    fn la_session_type_est_la_mediane() {
        let samples = three_evenings(2, 6);
        let u = usage(&samples, T0 + 3 * DAY_SECS);
        assert_eq!(u.sessions, 3);
        assert_eq!(u.session_secs, Some(2 * H));
        let rate = u.drain_per_hour.unwrap();
        assert!((rate - 6.0).abs() < 0.5, "{rate}");
        // 2 h par jour sur 3 jours.
        assert!((u.hours_per_day - 2.0).abs() < 0.1, "{}", u.hours_per_day);
    }

    #[test]
    fn le_seuil_couvre_une_session_avec_de_la_marge() {
        // 6 %/h × 2 h = 12 % → 14,4 % avec la marge → 15 %.
        let u = Usage {
            hours_per_day: 2.0,
            session_secs: Some(2 * H),
            sessions: 3,
            drain_per_hour: Some(6.0),
        };
        assert_eq!(suggest(&u), (Some(15), Some(12), Reason::Sessions));
    }

    #[test]
    fn une_souris_jamais_eteinte_garde_une_session_de_4_h() {
        let u = Usage {
            hours_per_day: 24.0,
            session_secs: Some(3 * DAY_SECS),
            sessions: 2,
            drain_per_hour: Some(1.0),
        };
        // 1 %/h × 4 h = 4 % → 4,8 % → 5 %.
        assert_eq!(suggest(&u).0, Some(5));
    }

    #[test]
    fn le_seuil_reste_entre_5_et_40() {
        let gourmand = Usage {
            drain_per_hour: Some(30.0),
            session_secs: Some(4 * H),
            ..Default::default()
        };
        assert_eq!(suggest(&gourmand).0, Some(MAX_THRESHOLD));
        let sobre = Usage {
            drain_per_hour: Some(0.2),
            ..Default::default()
        };
        assert_eq!(
            suggest(&sobre),
            (Some(MIN_THRESHOLD), Some(1), Reason::Pace)
        );
    }

    #[test]
    fn sans_mesure_pas_de_seuil() {
        assert_eq!(
            suggest(&Usage::default()),
            (None, None, Reason::NotEnoughData)
        );
    }

    #[test]
    fn la_charge_coupe_la_session() {
        let mut samples = session(T0, 80, 1, 10);
        let last = samples.last().unwrap().time();
        samples.push(Sample(last + 1800, 72, 1));
        samples.extend(session(last + 3600, 90, 1, 10));
        let u = usage(&samples, last + 4 * H);
        assert_eq!(u.sessions, 2);
        assert_eq!(u.session_secs, Some(H));
    }

    #[test]
    fn un_seuil_choisi_a_la_main_n_est_pas_ecrase() {
        let samples = three_evenings(2, 6);
        let candidates = [
            Candidate {
                id: "razer:naga",
                name: "Naga",
                kind: DeviceKind::Mouse,
                own_threshold: None,
                samples: &samples,
            },
            Candidate {
                id: "hyperx:casque",
                name: "Cloud Alpha",
                kind: DeviceKind::Headset,
                own_threshold: Some(30),
                samples: &samples,
            },
            Candidate {
                id: "jamais-servi",
                name: "Manette",
                kind: DeviceKind::Controller,
                own_threshold: None,
                samples: &[],
            },
        ];
        let r = recap(&candidates, T0 + 3 * DAY_SECS);
        assert_eq!(r.len(), 2);
        let naga = r.iter().find(|d| d.id == "razer:naga").unwrap();
        assert!(naga.applied);
        assert_eq!(naga.suggested, Some(15));
        let casque = r.iter().find(|d| d.id == "hyperx:casque").unwrap();
        assert!(!casque.applied);
        assert_eq!(casque.kept, Some(30));
    }

    #[test]
    fn le_recap_arrive_apres_3_jours_ou_7_sans_mesure() {
        let o = Onboarding::first_run(T0);
        assert!(!o.due(T0 + 2 * DAY_SECS, true, true));
        assert!(o.due(T0 + 3 * DAY_SECS, true, true));
        assert!(!o.due(T0 + 3 * DAY_SECS, false, true));
        assert!(o.due(T0 + 7 * DAY_SECS, false, true));
        // Aucun appareil vu : rien à récapituler.
        assert!(!o.due(T0 + 8 * DAY_SECS, false, false));
    }

    #[test]
    fn ecran_a_ouvrir() {
        let mut o = Onboarding::first_run(T0);
        assert_eq!(o.pending_view(), Some("bienvenue"));
        o.welcomed = true;
        assert_eq!(o.pending_view(), None);
        o.stage = Stage::Ready;
        assert_eq!(o.pending_view(), Some("recap"));
        o.stage = Stage::Done;
        assert_eq!(o.pending_view(), None);
    }

    #[test]
    fn une_mise_a_jour_reprend_l_historique_sans_bienvenue() {
        let o = Onboarding::upgrade(Some(T0 - 5 * DAY_SECS), T0);
        assert!(o.welcomed);
        assert!(o.due(T0, true, true));
    }

    #[test]
    fn un_ancien_fichier_incomplet_se_relit() {
        let o: Onboarding = serde_json::from_str(r#"{"stage":"done"}"#).unwrap();
        assert_eq!(o.stage, Stage::Done);
        assert!(o.recap.is_empty());
    }
}
