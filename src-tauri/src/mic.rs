//! Le micro : le couper en entier, ou seulement pour certaines applis
//! (Discord, Chrome, OBS…), depuis la pop-up de survol du widget.
//!
//! Tout passe par l'API audio de Windows (WASAPI / Core Audio), sans pilote
//! ni logiciel de marque :
//!
//! - **tout couper** : la coupure du périphérique d'enregistrement
//!   (`IAudioEndpointVolume::SetMute`), la même que la case « Muet » des
//!   paramètres de son de Windows. On coupe *tous* les micros actifs : si
//!   Discord utilise un autre micro que celui par défaut, il est coupé aussi ;
//! - **par appli** : chaque appli qui ouvre le micro a sa « session audio »,
//!   avec son propre bouton muet (`ISimpleAudioVolume::SetMute`), comme le
//!   mélangeur de volume, mais côté enregistrement. L'appli reçoit alors du
//!   silence ; les autres entendent toujours le micro.
//!
//! Une appli peut avoir plusieurs sessions (Chrome ouvre le micro dans
//! plusieurs processus) : on les regroupe par nom d'exécutable, et couper
//! « Chrome » coupe toutes ses sessions.
//!
//! Rien ne tourne en fond : on lit l'état à la demande (pop-up ouverte,
//! pastille du widget une fois par seconde), en quelques millisecondes.

use serde::Serialize;

/// Une appli qui a ouvert le micro.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MicApp {
    /// Nom de l'exécutable en minuscules, sans « .exe » : « discord ».
    pub key: String,
    /// Nom affiché : « Discord ».
    pub name: String,
    /// L'appli enregistre en ce moment (pas seulement micro ouvert).
    pub active: bool,
    /// Toutes ses sessions sont coupées.
    pub muted: bool,
}

/// L'état du micro, tel que la pop-up l'affiche.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MicStatus {
    /// Au moins un micro est branché et actif.
    pub available: bool,
    /// Nom du micro par défaut de Windows (« Micro (HyperX Cloud Alpha Wireless) »).
    pub device: Option<String>,
    /// Tous les micros actifs sont coupés.
    pub muted: bool,
    /// Applis qui ont le micro ouvert : celles qui enregistrent d'abord.
    pub apps: Vec<MicApp>,
}

/// Une session audio brute, avant regroupement par appli.
#[derive(Debug, Clone)]
pub struct RawSession {
    pub key: String,
    pub active: bool,
    pub muted: bool,
}

/// « C:\…\Discord.exe » → « discord ».
pub fn app_key(path: &str) -> String {
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
    let stem = match file.rfind('.') {
        Some(dot) if dot > 0 => &file[..dot],
        _ => file,
    };
    stem.to_lowercase()
}

/// Nom lisible d'une appli à partir de son exécutable. Les plus courantes
/// ont leur vrai nom ; les autres prennent juste une majuscule.
pub fn display_name(key: &str) -> String {
    let known = match key {
        "chrome" => "Chrome",
        "msedge" | "msedgewebview2" => "Edge",
        "firefox" => "Firefox",
        "brave" => "Brave",
        "opera" | "opera_gx" => "Opera",
        "discord" | "discordptb" | "discordcanary" => "Discord",
        "obs64" | "obs32" | "obs" => "OBS",
        "ms-teams" | "teams" => "Teams",
        "zoom" => "Zoom",
        "slack" => "Slack",
        "steam" | "steamwebhelper" => "Steam",
        "skype" => "Skype",
        "telegram" => "Telegram",
        "whatsapp" => "WhatsApp",
        "teamspeak" | "ts3client_win64" => "TeamSpeak",
        "mumble" => "Mumble",
        "audacity" => "Audacity",
        "nvidia broadcast" => "NVIDIA Broadcast",
        "voicemeeter" | "voicemeeterpro" | "voicemeeter8" | "voicemeeter8x64" => "Voicemeeter",
        _ => "",
    };
    if !known.is_empty() {
        return known.to_string();
    }
    let mut chars = key.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Regroupe les sessions par appli. Une appli est « active » si une de ses
/// sessions enregistre, « coupée » si toutes ses sessions le sont (sinon le
/// bouton afficherait « coupée » alors qu'un processus entend encore).
pub fn merge(sessions: &[RawSession]) -> Vec<MicApp> {
    let mut apps: Vec<MicApp> = Vec::new();
    for s in sessions.iter().filter(|s| !s.key.is_empty()) {
        match apps.iter_mut().find(|a| a.key == s.key) {
            Some(app) => {
                app.active |= s.active;
                app.muted &= s.muted;
            }
            None => apps.push(MicApp {
                key: s.key.clone(),
                name: display_name(&s.key),
                active: s.active,
                muted: s.muted,
            }),
        }
    }
    // Celles qui enregistrent d'abord, puis par ordre alphabétique : la
    // liste ne saute pas d'une lecture à l'autre.
    apps.sort_by(|a, b| {
        b.active
            .cmp(&a.active)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    apps
}

/// Lit l'état complet du micro (micros, applis). Hors Windows : rien.
pub fn status() -> MicStatus {
    #[cfg(windows)]
    {
        imp::status().unwrap_or_default()
    }
    #[cfg(not(windows))]
    {
        MicStatus::default()
    }
}

/// Tous les micros actifs sont-ils coupés ? `None` s'il n'y a pas de micro.
/// Lecture légère (sans les sessions), pour la pastille du widget.
pub fn all_muted() -> Option<bool> {
    #[cfg(windows)]
    {
        imp::all_muted()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Coupe (ou rétablit) tous les micros actifs.
pub fn set_all_muted(muted: bool) -> Result<MicStatus, String> {
    #[cfg(windows)]
    {
        imp::set_all_muted(muted).map_err(|e| e.to_string())?;
        Ok(status())
    }
    #[cfg(not(windows))]
    {
        let _ = muted;
        Err("Windows uniquement".into())
    }
}

/// Coupe (ou rétablit) le micro pour une appli seulement.
pub fn set_app_muted(key: &str, muted: bool) -> Result<MicStatus, String> {
    #[cfg(windows)]
    {
        imp::set_app_muted(key, muted).map_err(|e| e.to_string())?;
        Ok(status())
    }
    #[cfg(not(windows))]
    {
        let _ = (key, muted);
        Err("Windows uniquement".into())
    }
}

#[cfg(windows)]
mod imp {
    use super::{merge, MicStatus, RawSession};
    use windows::core::{Interface, PWSTR};
    use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
    use windows::Win32::Foundation::{CloseHandle, S_OK};
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{
        eCapture, eConsole, AudioSessionStateActive, AudioSessionStateExpired,
        IAudioSessionControl2, IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator,
        ISimpleAudioVolume, MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
    };
    use windows::Win32::System::Com::StructuredStorage::{
        PropVariantClear, PropVariantToStringAlloc,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_MULTITHREADED, STGM_READ,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };

    type Result<T> = windows::core::Result<T>;

    /// COM doit être initialisé sur le thread qui appelle. Les commandes
    /// Tauri tournent sur des threads à part : on l'initialise le temps de
    /// l'appel. Sur le thread principal, déjà initialisé autrement (STA),
    /// l'appel échoue sans gravité et on ne désinitialise rien.
    struct Com(bool);

    impl Com {
        fn init() -> Self {
            // SAFETY : appel sans pointeur ; équilibré par `Drop` s'il réussit.
            Com(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
        }
    }

    impl Drop for Com {
        fn drop(&mut self) {
            if self.0 {
                // SAFETY : on n'appelle que si `CoInitializeEx` a réussi.
                unsafe { CoUninitialize() };
            }
        }
    }

    fn enumerator() -> Result<IMMDeviceEnumerator> {
        // SAFETY : création classique d'un objet COM du système.
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
    }

    /// Les micros branchés et activés.
    fn microphones(e: &IMMDeviceEnumerator) -> Result<Vec<IMMDevice>> {
        // SAFETY : objets COM valides, on lit l'index dans les bornes.
        unsafe {
            let list = e.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
            Ok((0..list.GetCount()?)
                .filter_map(|i| list.Item(i).ok())
                .collect())
        }
    }

    fn volume(device: &IMMDevice) -> Result<IAudioEndpointVolume> {
        // SAFETY : `Activate` renvoie l'interface demandée ou une erreur.
        unsafe { device.Activate(CLSCTX_ALL, None) }
    }

    /// Nom affiché d'un micro (« Micro (HyperX Cloud Alpha Wireless) »).
    fn friendly_name(device: &IMMDevice) -> Option<String> {
        // SAFETY : la chaîne allouée par Windows est copiée puis libérée,
        // et la PROPVARIANT est vidée.
        unsafe {
            let store = device.OpenPropertyStore(STGM_READ).ok()?;
            let mut value = store.GetValue(&PKEY_Device_FriendlyName).ok()?;
            let text = PropVariantToStringAlloc(&value).ok();
            let _ = PropVariantClear(&mut value);
            let text = text?;
            let name = text.to_string().ok();
            CoTaskMemFree(Some(text.0 as _));
            name
        }
    }

    /// Chemin de l'exécutable d'un processus (« C:\…\Discord.exe »).
    fn process_path(pid: u32) -> Option<String> {
        // SAFETY : le handle est fermé avant de sortir ; le tampon est à nous.
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buffer = [0u16; 520];
            let mut len = buffer.len() as u32;
            let ok = QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(buffer.as_mut_ptr()),
                &mut len,
            )
            .is_ok();
            let _ = CloseHandle(handle);
            ok.then(|| String::from_utf16_lossy(&buffer[..len as usize]))
        }
    }

    /// Une session d'enregistrement d'une appli, avec son bouton muet.
    struct Session {
        key: String,
        active: bool,
        volume: ISimpleAudioVolume,
    }

    /// Toutes les sessions d'applis, sur tous les micros.
    fn sessions(mics: &[IMMDevice]) -> Vec<Session> {
        let own = std::process::id();
        let mut out = Vec::new();
        for mic in mics {
            // SAFETY : objets COM valides ; index dans les bornes.
            unsafe {
                let Ok(manager) = mic.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
                    continue;
                };
                let Ok(list) = manager.GetSessionEnumerator() else {
                    continue;
                };
                for i in 0..list.GetCount().unwrap_or(0) {
                    let Ok(control) = list.GetSession(i) else {
                        continue;
                    };
                    let Ok(control) = control.cast::<IAudioSessionControl2>() else {
                        continue;
                    };
                    // Les sons du système n'ont rien à faire dans la liste.
                    if control.IsSystemSoundsSession() == S_OK {
                        continue;
                    }
                    let state = control.GetState().unwrap_or(AudioSessionStateExpired);
                    let pid = control.GetProcessId().unwrap_or(0);
                    if state == AudioSessionStateExpired || pid == 0 || pid == own {
                        continue;
                    }
                    // Processus fermé entre-temps : la session va disparaître.
                    let Some(path) = process_path(pid) else {
                        continue;
                    };
                    let Ok(volume) = control.cast::<ISimpleAudioVolume>() else {
                        continue;
                    };
                    out.push(Session {
                        key: super::app_key(&path),
                        active: state == AudioSessionStateActive,
                        volume,
                    });
                }
            }
        }
        out
    }

    fn muted(device: &IMMDevice) -> bool {
        // SAFETY : lecture simple.
        volume(device)
            .and_then(|v| unsafe { v.GetMute() })
            .map(|b| b.as_bool())
            .unwrap_or(false)
    }

    pub fn status() -> Result<MicStatus> {
        let _com = Com::init();
        let e = enumerator()?;
        let mics = microphones(&e)?;
        // SAFETY : lecture du micro par défaut, absent s'il n'y en a aucun.
        let default = unsafe { e.GetDefaultAudioEndpoint(eCapture, eConsole) }.ok();
        let raw: Vec<RawSession> = sessions(&mics)
            .into_iter()
            .map(|s| RawSession {
                // SAFETY : lecture simple.
                muted: unsafe { s.volume.GetMute() }
                    .map(|b| b.as_bool())
                    .unwrap_or(false),
                key: s.key,
                active: s.active,
            })
            .collect();
        Ok(MicStatus {
            available: !mics.is_empty(),
            device: default.as_ref().and_then(friendly_name),
            muted: !mics.is_empty() && mics.iter().all(muted),
            apps: merge(&raw),
        })
    }

    pub fn all_muted() -> Option<bool> {
        let _com = Com::init();
        let mics = microphones(&enumerator().ok()?).ok()?;
        (!mics.is_empty()).then(|| mics.iter().all(muted))
    }

    pub fn set_all_muted(state: bool) -> Result<()> {
        let _com = Com::init();
        for mic in microphones(&enumerator()?)? {
            // SAFETY : pas de contexte d'événement (pointeur nul accepté).
            unsafe { volume(&mic)?.SetMute(state, std::ptr::null())? };
        }
        Ok(())
    }

    pub fn set_app_muted(key: &str, state: bool) -> Result<()> {
        let _com = Com::init();
        let mics = microphones(&enumerator()?)?;
        for session in sessions(&mics).iter().filter(|s| s.key == key) {
            // SAFETY : pas de contexte d'événement (pointeur nul accepté).
            unsafe { session.volume.SetMute(state, std::ptr::null())? };
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(key: &str, active: bool, muted: bool) -> RawSession {
        RawSession {
            key: key.into(),
            active,
            muted,
        }
    }

    #[test]
    fn la_cle_est_le_nom_de_l_exe_en_minuscules() {
        assert_eq!(
            app_key(r"C:\Users\tim\AppData\Local\Discord\app-1.0\Discord.exe"),
            "discord"
        );
        assert_eq!(app_key("chrome.exe"), "chrome");
        assert_eq!(app_key("obs64"), "obs64");
    }

    #[test]
    fn les_applis_courantes_ont_leur_vrai_nom() {
        assert_eq!(display_name("msedge"), "Edge");
        assert_eq!(display_name("obs64"), "OBS");
        assert_eq!(display_name("discord"), "Discord");
        assert_eq!(display_name("audacity"), "Audacity");
        assert_eq!(display_name("monappli"), "Monappli");
    }

    #[test]
    fn plusieurs_sessions_d_une_appli_n_en_font_qu_une() {
        let apps = merge(&[
            s("chrome", false, true),
            s("chrome", true, false),
            s("discord", false, true),
        ]);
        assert_eq!(apps.len(), 2);
        let chrome = apps.iter().find(|a| a.key == "chrome").unwrap();
        // Une session entend encore : Chrome n'est pas « coupé ».
        assert!(chrome.active && !chrome.muted);
        assert!(apps.iter().find(|a| a.key == "discord").unwrap().muted);
    }

    #[test]
    fn celles_qui_enregistrent_passent_devant() {
        let apps = merge(&[
            s("audacity", false, false),
            s("zoom", true, false),
            s("discord", true, false),
        ]);
        let names: Vec<_> = apps.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["Discord", "Zoom", "Audacity"]);
    }
}
