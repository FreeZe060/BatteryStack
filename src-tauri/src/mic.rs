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
    /// Applis que Windows coupe en même temps que celle-ci (même bouton
    /// muet côté système) : on ne peut pas les séparer. Noms affichés.
    pub linked: Vec<String>,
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
                linked: Vec::new(),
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

/// Le bouton muet d'une session, vu sans Windows : la logique de
/// [`apply_app_mute`] se teste ainsi avec de fausses sessions.
pub trait MuteSwitch {
    /// Clé de l'appli (« discord »).
    fn key(&self) -> &str;
    /// État lu à l'instant ; `None` si la session vient de disparaître.
    fn muted(&self) -> Option<bool>;
    fn set_muted(&self, muted: bool) -> Result<(), String>;
}

/// Coupe (ou rétablit) une seule appli sans toucher aux autres.
///
/// Sur certains PC, couper Discord coupait aussi Claude : Windows peut
/// faire partager le même bouton muet à plusieurs applis. On note donc
/// l'état de toutes les sessions avant, on coupe l'appli choisie, puis on
/// remet les autres comme elles étaient. Si les remettre rétablit aussi
/// l'appli choisie, c'est que Windows les a liées : le choix de la personne
/// l'emporte (on réapplique) et on renvoie les clés des applis liées pour
/// que la pop-up l'explique, au lieu de laisser croire à un réglage séparé.
pub fn apply_app_mute<S: MuteSwitch>(
    sessions: &[S],
    key: &str,
    state: bool,
) -> Result<Vec<String>, String> {
    let before: Vec<Option<bool>> = sessions.iter().map(MuteSwitch::muted).collect();
    let mut found = false;
    for s in sessions.iter().filter(|s| s.key() == key) {
        s.set_muted(state)?;
        found = true;
    }
    if !found {
        return Ok(Vec::new());
    }

    // Les autres applis qui ont bougé avec elle : on les remet.
    let mut touched: Vec<String> = Vec::new();
    for (s, was) in sessions.iter().zip(&before) {
        if s.key() == key {
            continue;
        }
        let (Some(was), Some(now)) = (*was, s.muted()) else {
            continue;
        };
        if now != was {
            let _ = s.set_muted(was);
            if !touched.iter().any(|k| k == s.key()) {
                touched.push(s.key().to_string());
            }
        }
    }
    if touched.is_empty() {
        return Ok(Vec::new());
    }

    // Remettre les autres a-t-il défait notre réglage ? Alors elles sont
    // liées par Windows : on garde le choix de la personne.
    let undone = sessions
        .iter()
        .filter(|s| s.key() == key)
        .any(|s| s.muted().is_some_and(|m| m != state));
    if !undone {
        return Ok(Vec::new());
    }
    for s in sessions.iter().filter(|s| s.key() == key) {
        s.set_muted(state)?;
    }
    Ok(touched)
}

/// Paires d'applis que Windows coupe ensemble, constatées depuis le
/// lancement (gardées en mémoire, pas sur le disque : ça peut changer
/// quand l'appli redémarre).
static LINKED: std::sync::Mutex<Vec<(String, String)>> = std::sync::Mutex::new(Vec::new());

fn remember_links(key: &str, others: &[String]) {
    let Ok(mut pairs) = LINKED.lock() else {
        return;
    };
    for other in others {
        let pair = if key < other.as_str() {
            (key.to_string(), other.clone())
        } else {
            (other.clone(), key.to_string())
        };
        if !pairs.contains(&pair) {
            pairs.push(pair);
        }
    }
}

/// Renseigne `linked` de chaque appli d'après les paires constatées
/// (seulement celles encore présentes dans la liste).
pub fn fill_links(apps: &mut [MicApp], pairs: &[(String, String)]) {
    let names: Vec<(String, String)> = apps
        .iter()
        .map(|a| (a.key.clone(), a.name.clone()))
        .collect();
    for app in apps.iter_mut() {
        app.linked = pairs
            .iter()
            .filter_map(|(a, b)| {
                let other = if *a == app.key {
                    b
                } else if *b == app.key {
                    a
                } else {
                    return None;
                };
                names
                    .iter()
                    .find(|(k, _)| k == other)
                    .map(|(_, n)| n.clone())
            })
            .collect();
    }
}

/// Lit l'état complet du micro (micros, applis). Hors Windows : rien.
pub fn status() -> MicStatus {
    #[cfg(windows)]
    {
        let mut status = imp::status().unwrap_or_default();
        if let Ok(pairs) = LINKED.lock() {
            fill_links(&mut status.apps, &pairs);
        }
        status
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
        let linked = imp::set_app_muted(key, muted)?;
        remember_links(key, &linked);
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
    use super::{merge, MicStatus, MuteSwitch, RawSession};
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

    impl MuteSwitch for Session {
        fn key(&self) -> &str {
            &self.key
        }

        fn muted(&self) -> Option<bool> {
            // SAFETY : lecture simple.
            unsafe { self.volume.GetMute() }.ok().map(|b| b.as_bool())
        }

        fn set_muted(&self, muted: bool) -> std::result::Result<(), String> {
            // SAFETY : pas de contexte d'événement (pointeur nul accepté).
            unsafe { self.volume.SetMute(muted, std::ptr::null()) }.map_err(|e| e.to_string())
        }
    }

    /// Renvoie les clés des applis que Windows coupe forcément avec elle.
    pub fn set_app_muted(key: &str, state: bool) -> std::result::Result<Vec<String>, String> {
        let _com = Com::init();
        let mics = enumerator()
            .and_then(|e| microphones(&e))
            .map_err(|e| e.to_string())?;
        super::apply_app_mute(&sessions(&mics), key, state)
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

    use std::cell::Cell;
    use std::rc::Rc;

    /// Fausse session : deux sessions peuvent partager le même bouton,
    /// comme quand Windows lie deux applis.
    struct Fake {
        key: &'static str,
        mute: Rc<Cell<bool>>,
    }

    impl MuteSwitch for Fake {
        fn key(&self) -> &str {
            self.key
        }
        fn muted(&self) -> Option<bool> {
            Some(self.mute.get())
        }
        fn set_muted(&self, muted: bool) -> Result<(), String> {
            self.mute.set(muted);
            Ok(())
        }
    }

    fn fake(key: &'static str, muted: bool) -> Fake {
        Fake {
            key,
            mute: Rc::new(Cell::new(muted)),
        }
    }

    #[test]
    fn couper_une_appli_ne_touche_pas_les_autres() {
        let list = [
            fake("discord", false),
            fake("claude", false),
            fake("discord", false),
        ];
        assert!(apply_app_mute(&list, "discord", true).unwrap().is_empty());
        assert!(list[0].mute.get() && list[2].mute.get());
        assert!(!list[1].mute.get());
    }

    /// Windows coupe une autre appli en douce, mais on peut la remettre.
    struct Echo {
        key: &'static str,
        mute: Rc<Cell<bool>>,
        echo: Option<Rc<Cell<bool>>>,
    }

    impl MuteSwitch for Echo {
        fn key(&self) -> &str {
            self.key
        }
        fn muted(&self) -> Option<bool> {
            Some(self.mute.get())
        }
        fn set_muted(&self, muted: bool) -> Result<(), String> {
            self.mute.set(muted);
            if let Some(other) = &self.echo {
                other.set(muted);
            }
            Ok(())
        }
    }

    #[test]
    fn une_appli_coupee_par_ricochet_est_remise() {
        let claude = Rc::new(Cell::new(false));
        let list = [
            Echo {
                key: "discord",
                mute: Rc::new(Cell::new(false)),
                echo: Some(claude.clone()),
            },
            Echo {
                key: "claude",
                mute: claude.clone(),
                echo: None,
            },
        ];
        assert!(apply_app_mute(&list, "discord", true).unwrap().is_empty());
        assert!(list[0].mute.get());
        assert!(!claude.get());
    }

    #[test]
    fn deux_applis_liees_par_windows_sont_signalees() {
        let shared = Rc::new(Cell::new(false));
        let list = [
            Fake {
                key: "discord",
                mute: shared.clone(),
            },
            Fake {
                key: "claude",
                mute: shared.clone(),
            },
            fake("obs64", false),
        ];
        let linked = apply_app_mute(&list, "discord", true).unwrap();
        assert_eq!(linked, ["claude"]);
        // Le choix de la personne l'emporte : Discord reste coupé.
        assert!(shared.get());
        assert!(!list[2].mute.get());
    }

    #[test]
    fn les_liens_s_affichent_des_deux_cotes() {
        let mut apps = merge(&[
            s("discord", true, true),
            s("claude", false, true),
            s("zoom", false, false),
        ]);
        fill_links(
            &mut apps,
            &[
                ("claude".into(), "discord".into()),
                ("x".into(), "zoom".into()),
            ],
        );
        let get = |k: &str| apps.iter().find(|a| a.key == k).unwrap().linked.clone();
        assert_eq!(get("discord"), ["Claude"]);
        assert_eq!(get("claude"), ["Discord"]);
        // L'autre appli n'est plus là : rien à afficher.
        assert!(get("zoom").is_empty());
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
