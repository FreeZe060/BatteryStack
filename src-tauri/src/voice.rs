//! Annonce vocale des batteries : un raccourci clavier (Ctrl+Alt+V par
//! défaut) et Windows dit à voix haute « Casque, 40 pour cent. Souris,
//! 15 pour cent. », pratique en jeu sans quitter l'écran.
//!
//! La voix est celle de Windows (synthèse vocale SAPI, la même que le
//! Narrateur), dans la langue de l'appli : une voix française si l'appli est
//! en français, anglaise sinon. Si Windows n'a pas de voix dans cette
//! langue, on prend sa voix par défaut plutôt que de rester muet.
//!
//! Rien ne tourne au repos : la voix est créée à l'appui du raccourci, sur
//! un thread à part, puis libérée dès la fin de la phrase. Un deuxième appui
//! pendant l'annonce la coupe net.

use crate::i18n::Lang;
use crate::settings::Settings;
use crate::sources::{Device, DeviceKind};
use crate::state::AppState;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use tauri::{AppHandle, Emitter, Manager};

/// Raccourci par défaut : V comme « voix ».
pub const DEFAULT_SHORTCUT: &str = "Ctrl+Alt+V";

/// Événement envoyé aux fenêtres au début (`true`) et à la fin (`false`)
/// d'une annonce : le bouton « Écouter » des réglages s'anime pendant ce
/// temps (voir `src/App.tsx`).
pub const SPEAKING_EVENT: &str = "voice-speaking";

/// Une annonce est-elle en cours ?
static SPEAKING: AtomicBool = AtomicBool::new(false);
/// Augmente à chaque demande d'arrêt : le thread qui parle compare avec la
/// valeur qu'il a vue au départ et se tait si elle a changé.
static GENERATION: AtomicU64 = AtomicU64::new(0);

/// Annonce les batteries, ou coupe l'annonce en cours.
/// Ne bloque jamais : la voix parle sur son propre thread.
pub fn toggle(app: &AppHandle) {
    if SPEAKING.load(Ordering::SeqCst) {
        GENERATION.fetch_add(1, Ordering::SeqCst);
        return;
    }
    let state = app.state::<AppState>();
    let text = phrase(&state.devices(), &state.settings(), crate::i18n::current());
    let lang = crate::i18n::current();
    // Une lecture fraîche pour la prochaine fois (la phrase utilise la
    // dernière lecture, au plus vieille d'un intervalle).
    state.wake_poller();
    SPEAKING.store(true, Ordering::SeqCst);
    let generation = GENERATION.load(Ordering::SeqCst);
    let app = app.clone();
    std::thread::spawn(move || {
        let _ = app.emit(SPEAKING_EVENT, true);
        speak(&text, lang, generation);
        SPEAKING.store(false, Ordering::SeqCst);
        let _ = app.emit(SPEAKING_EVENT, false);
    });
}

/// Nom parlé d'un type d'appareil.
fn kind_word(kind: DeviceKind, lang: Lang) -> Option<&'static str> {
    let (fr, en) = match kind {
        DeviceKind::Headset => ("casque", "headset"),
        DeviceKind::Mouse => ("souris", "mouse"),
        DeviceKind::Keyboard => ("clavier", "keyboard"),
        DeviceKind::Controller => ("manette", "controller"),
        // Un « appareil » ne dit rien : on lira son nom.
        DeviceKind::Other => return None,
    };
    Some(if lang == Lang::Fr { fr } else { en })
}

/// La phrase prononcée, ex. « Casque, 40 pour cent. Souris, 15 pour cent,
/// à recharger. »
///
/// Chaque appareil est nommé par son type (« casque », « souris »), plus
/// court et plus clair à l'oral qu'un nom de modèle. Si deux appareils ont
/// le même type (deux manettes), ou un type inconnu, on dit leur nom.
/// Le pourcentage est écrit en toutes lettres (« pour cent ») : certaines
/// voix lisent mal le signe %.
pub fn phrase(devices: &[Device], settings: &Settings, lang: Lang) -> String {
    let fr = lang == Lang::Fr;
    let visible: Vec<&Device> = devices
        .iter()
        .filter(|d| !settings.is_hidden(&d.id))
        .collect();
    if visible.is_empty() {
        return if fr {
            "Aucun appareil détecté.".into()
        } else {
            "No device found.".into()
        };
    }
    let parts: Vec<String> = visible
        .iter()
        .map(|device| {
            let same_kind = visible.iter().filter(|d| d.kind == device.kind).count();
            let name = match kind_word(device.kind, lang) {
                Some(word) if same_kind == 1 => word.to_string(),
                _ => device.name.clone(),
            };
            let mut part = format!(
                "{}, {} {}",
                capitalize(&name),
                device.percent,
                if fr { "pour cent" } else { "percent" }
            );
            if device.is_charging() {
                part.push_str(if fr { ", en charge" } else { ", charging" });
            } else if device.percent <= settings.threshold_for(&device.id) {
                part.push_str(if fr {
                    ", à recharger"
                } else {
                    ", needs charging"
                });
            }
            part.push('.');
            part
        })
        .collect();
    parts.join(" ")
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Codes de langue SAPI (LCID en hexadécimal) à essayer, dans l'ordre :
/// France puis Canada, Belgique, Suisse ; États-Unis puis Royaume-Uni,
/// Australie, Canada, Inde.
fn sapi_languages(lang: Lang) -> &'static [&'static str] {
    match lang {
        Lang::Fr => &["40C", "C0C", "80C", "100C"],
        Lang::En => &["409", "809", "C09", "1009", "4009"],
    }
}

/// Fait parler Windows et attend la fin (ou une demande d'arrêt).
#[cfg(windows)]
fn speak(text: &str, lang: Lang, generation: u64) {
    use windows::core::HSTRING;
    use windows::Win32::Media::Speech::{
        ISpVoice, SpVoice, SPF_ASYNC, SPF_IS_NOT_XML, SPF_PURGEBEFORESPEAK, SPRS_DONE,
        SPVOICESTATUS,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
    };

    // SAFETY : COM est initialisé pour ce thread seulement, et libéré à la
    // fin ; la voix (`ISpVoice`) est relâchée avant `CoUninitialize`.
    unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return;
        }
        // Bloc à part : `voice` est libérée avant `CoUninitialize`.
        {
            let Ok(voice) = CoCreateInstance::<_, ISpVoice>(&SpVoice, None, CLSCTX_ALL) else {
                CoUninitialize();
                return;
            };
            if let Some(token) = find_voice(lang) {
                let _ = voice.SetVoice(&token);
            }
            let flags = (SPF_ASYNC.0 | SPF_IS_NOT_XML.0) as u32;
            if voice.Speak(&HSTRING::from(text), flags, None).is_ok() {
                loop {
                    // Attend au plus 100 ms, puis regarde si on doit se taire.
                    let _ = voice.WaitUntilDone(100);
                    let mut status = SPVOICESTATUS::default();
                    let done = voice
                        .GetStatus(&mut status, std::ptr::null_mut())
                        .map(|()| status.dwRunningState == SPRS_DONE.0 as u32)
                        .unwrap_or(true);
                    if done {
                        break;
                    }
                    if GENERATION.load(Ordering::SeqCst) != generation {
                        // Une phrase vide qui purge la file : silence immédiat.
                        let _ = voice.Speak(
                            &HSTRING::new(),
                            (SPF_ASYNC.0 | SPF_PURGEBEFORESPEAK.0) as u32,
                            None,
                        );
                        break;
                    }
                }
            }
        }
        CoUninitialize();
    }
}

/// Cherche une voix installée dans la langue voulue : d'abord les voix
/// SAPI classiques, puis les voix « OneCore » de Windows 10/11 (celles
/// qu'on ajoute dans Paramètres > Heure et langue > Voix), que SAPI sait
/// aussi utiliser.
#[cfg(windows)]
fn find_voice(lang: Lang) -> Option<windows::Win32::Media::Speech::ISpObjectToken> {
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::Media::Speech::{
        ISpObjectToken, ISpObjectTokenCategory, SpObjectTokenCategory, SPCAT_VOICES,
    };
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

    let categories = [
        SPCAT_VOICES,
        w!("HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Speech_OneCore\\Voices"),
    ];
    for language in sapi_languages(lang) {
        for category_id in categories {
            // SAFETY : appels COM sur ce thread, initialisé par `speak`.
            let token = unsafe {
                let Ok(category) = CoCreateInstance::<_, ISpObjectTokenCategory>(
                    &SpObjectTokenCategory,
                    None,
                    CLSCTX_ALL,
                ) else {
                    continue;
                };
                if category.SetId(category_id, false).is_err() {
                    continue;
                }
                let filter = HSTRING::from(format!("Language={language}"));
                let Ok(tokens) = category.EnumTokens(&filter, PCWSTR::null()) else {
                    continue;
                };
                let mut found: [Option<ISpObjectToken>; 1] = [None];
                let _ = tokens.Next(1, found.as_mut_ptr(), None);
                found[0].take()
            };
            if token.is_some() {
                return token;
            }
        }
    }
    None
}

/// Hors Windows (développement sous Linux) : pas de voix, on écrit la
/// phrase dans la console.
#[cfg(not(windows))]
fn speak(text: &str, _lang: Lang, _generation: u64) {
    eprintln!("[voix] {text}");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(id: &str, name: &str, kind: DeviceKind, percent: u8, charging: bool) -> Device {
        Device {
            id: id.into(),
            name: name.into(),
            percent,
            source: "demo",
            kind,
            charging: Some(charging),
        }
    }

    #[test]
    fn le_casque_et_la_souris_sont_nommes_par_leur_type() {
        let devices = [
            device("h", "HyperX Cloud Alpha", DeviceKind::Headset, 40, false),
            device("m", "Razer Naga V3 Pro", DeviceKind::Mouse, 35, false),
        ];
        assert_eq!(
            phrase(&devices, &Settings::default(), Lang::Fr),
            "Casque, 40 pour cent. Souris, 35 pour cent."
        );
        assert_eq!(
            phrase(&devices, &Settings::default(), Lang::En),
            "Headset, 40 percent. Mouse, 35 percent."
        );
    }

    #[test]
    fn batterie_faible_et_charge_sont_annoncees() {
        let devices = [
            device("h", "Casque", DeviceKind::Headset, 60, true),
            device("m", "Souris", DeviceKind::Mouse, 15, false),
        ];
        assert_eq!(
            phrase(&devices, &Settings::default(), Lang::Fr),
            "Casque, 60 pour cent, en charge. Souris, 15 pour cent, à recharger."
        );
    }

    #[test]
    fn deux_appareils_du_meme_type_sont_nommes_par_leur_nom() {
        let devices = [
            device("a", "Manette Xbox", DeviceKind::Controller, 80, false),
            device("b", "DualSense", DeviceKind::Controller, 50, false),
            device("c", "Enceinte", DeviceKind::Other, 90, false),
        ];
        assert_eq!(
            phrase(&devices, &Settings::default(), Lang::Fr),
            "Manette Xbox, 80 pour cent. DualSense, 50 pour cent. Enceinte, 90 pour cent."
        );
    }

    #[test]
    fn les_appareils_masques_sont_ignores() {
        let devices = [device("m", "Souris", DeviceKind::Mouse, 50, false)];
        let settings = Settings {
            hidden_devices: vec!["m".into()],
            ..Default::default()
        };
        assert_eq!(
            phrase(&devices, &settings, Lang::Fr),
            "Aucun appareil détecté."
        );
        assert_eq!(phrase(&[], &settings, Lang::En), "No device found.");
    }
}
