//! Couleurs que les thèmes empruntent à Windows : la couleur d'accent et la
//! couleur dominante du fond d'écran.
//!
//! - L'accent se lit dans le registre (une lecture, quasi gratuite) : on la
//!   refait à chaque mise à jour du widget.
//! - Le fond d'écran est une image à décoder (parfois en 4K) : on ne le fait
//!   que s'il a changé (autre fichier, ou fichier modifié), sur un thread à
//!   part, et on prévient le widget par un message Windows quand la couleur
//!   est prête. En attendant, le thème « Fond d'écran » prend l'accent.
//!
//! Le décodage passe par WIC (Windows Imaging Component), le décodeur
//! d'images intégré à Windows : JPEG, PNG, BMP… sans bibliothèque en plus.

use super::theme::{self, Rgb};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};
use windows::core::HSTRING;
use windows::Win32::Foundation::{GENERIC_READ, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGRA, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom,
    WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::UI::WindowsAndMessaging::{
    PostMessageW, SystemParametersInfoW, SPI_GETDESKWALLPAPER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    WM_APP,
};
use windows_registry::CURRENT_USER;

/// Message envoyé au widget quand la couleur du fond d'écran est prête.
pub const WM_COLORS_CHANGED: u32 = WM_APP + 2;

/// Côté de la vignette analysée : assez pour trouver la couleur dominante,
/// assez petit pour que l'analyse soit instantanée.
const THUMB: u32 = 48;

/// Fond d'écran analysé : son identité (chemin et date de modification, ou
/// la couleur unie) et la couleur trouvée.
struct Wallpaper {
    key: Option<String>,
    color: Option<Rgb>,
}

static WALLPAPER: Mutex<Wallpaper> = Mutex::new(Wallpaper {
    key: None,
    color: None,
});

/// Un décodage est en cours (on n'en lance pas un second).
static BUSY: AtomicBool = AtomicBool::new(false);

/// Fenêtre du widget à prévenir (0 = aucune).
static TARGET: AtomicIsize = AtomicIsize::new(0);

pub fn watch(hwnd: HWND) {
    TARGET.store(hwnd.0 as isize, Ordering::Relaxed);
}

pub fn unwatch() {
    TARGET.store(0, Ordering::Relaxed);
}

/// Couleurs actuelles, dans les nuances adaptées à une barre claire ou
/// sombre. `wallpaper` : faut-il (re)lire le fond d'écran ? Inutile si le
/// thème choisi ne s'en sert pas.
pub fn current(light: bool, wallpaper: bool) -> theme::SystemColors {
    if wallpaper {
        refresh_wallpaper();
    }
    theme::SystemColors {
        accent: accent(light),
        wallpaper: if wallpaper {
            WALLPAPER.lock().ok().and_then(|w| w.color)
        } else {
            None
        },
    }
}

/// Comme `current`, mais attend (au plus `timeout`) la fin d'une analyse
/// du fond d'écran en cours. Pour la fenêtre de réglages, qui affiche un
/// aperçu : jamais depuis le thread principal.
pub fn current_blocking(light: bool, timeout: Duration) -> theme::SystemColors {
    refresh_wallpaper();
    let start = Instant::now();
    while BUSY.load(Ordering::Acquire) && start.elapsed() < timeout {
        std::thread::sleep(Duration::from_millis(25));
    }
    current(light, true)
}

/// Couleur d'accent de Windows, dans la nuance que Windows 11 utilise
/// lui-même pour ce thème.
///
/// `AccentPalette` contient 8 couleurs RGBA, de la plus claire à la plus
/// foncée : clair 3, clair 2, clair 1, accent, foncé 1, foncé 2, foncé 3.
/// Sur fond sombre, Windows prend « clair 2 » ; sur fond clair, « foncé 1 »
/// (les jetons `AccentFillColorDefault` de WinUI).
fn accent(light: bool) -> Option<Rgb> {
    let palette = CURRENT_USER
        .open(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent")
        .and_then(|key| key.get_value("AccentPalette"))
        .ok()
        .filter(|v| v.len() >= 28);
    if let Some(p) = palette {
        let i = if light { 4 } else { 1 } * 4;
        return Some([p[i], p[i + 1], p[i + 2]]);
    }
    // Vieux Windows : la couleur d'accent seule, au format 0xAABBGGRR.
    let abgr = CURRENT_USER
        .open(r"Software\Microsoft\Windows\DWM")
        .and_then(|key| key.get_u32("AccentColor"))
        .ok()?;
    Some([abgr as u8, (abgr >> 8) as u8, (abgr >> 16) as u8])
}

/// Relance l'analyse si le fond d'écran a changé depuis la dernière fois.
fn refresh_wallpaper() {
    let source = wallpaper_source();
    let key = source.as_ref().map(|s| s.key());
    let changed = WALLPAPER.lock().map(|w| w.key != key).unwrap_or(false);
    if !changed || BUSY.swap(true, Ordering::AcqRel) {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("widget-fond-ecran".into())
        .spawn(move || {
            let color = source.and_then(|s| s.color());
            if let Ok(mut w) = WALLPAPER.lock() {
                w.key = key;
                w.color = color;
            }
            BUSY.store(false, Ordering::Release);
            let target = TARGET.load(Ordering::Relaxed);
            if target != 0 {
                // SAFETY : on poste un message à notre propre fenêtre ; si elle
                // n'existe plus, l'appel échoue sans conséquence.
                unsafe {
                    let _ = PostMessageW(
                        Some(HWND(target as *mut _)),
                        WM_COLORS_CHANGED,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            }
        });
    if spawned.is_err() {
        BUSY.store(false, Ordering::Release);
    }
}

/// D'où vient le fond d'écran : une image, ou une couleur unie.
enum Source {
    Image(String, Option<SystemTime>),
    Solid(Rgb),
}

impl Source {
    /// Identité du fond : change si l'image ou la couleur change.
    fn key(&self) -> String {
        match self {
            Source::Image(path, modified) => format!("{path}|{modified:?}"),
            Source::Solid(c) => theme::hex(*c),
        }
    }

    fn color(self) -> Option<Rgb> {
        match self {
            Source::Solid(c) => Some(c),
            Source::Image(path, _) => theme::dominant_color(&thumbnail(&path)?),
        }
    }
}

fn wallpaper_source() -> Option<Source> {
    let mut buf = [0u16; 260];
    // SAFETY : Windows écrit au plus `buf.len()` caractères dans `buf`.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buf.len() as u32,
            Some(buf.as_mut_ptr() as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    }
    .is_ok();
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let path = String::from_utf16_lossy(&buf[..len]);
    if ok && !path.is_empty() {
        let modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        return Some(Source::Image(path, modified));
    }
    // Pas d'image : couleur unie, rangée en texte « R G B ».
    let text = CURRENT_USER
        .open(r"Control Panel\Colors")
        .and_then(|key| key.get_string("Background"))
        .ok()?;
    let rgb: Vec<u8> = text
        .split_whitespace()
        .filter_map(|v| v.parse().ok())
        .collect();
    (rgb.len() == 3).then(|| Source::Solid([rgb[0], rgb[1], rgb[2]]))
}

/// Vignette `THUMB` × `THUMB` de l'image, en pixels RGB. `None` si Windows
/// ne sait pas la lire (format inconnu, fichier disparu…).
fn thumbnail(path: &str) -> Option<Vec<Rgb>> {
    // SAFETY : appels COM classiques sur des objets créés ici ; le tampon
    // passé à `CopyPixels` fait exactement la taille demandée.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let decoder = factory
            .CreateDecoderFromFilename(
                &HSTRING::from(path),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let scaler = factory.CreateBitmapScaler().ok()?;
        scaler
            .Initialize(&frame, THUMB, THUMB, WICBitmapInterpolationModeFant)
            .ok()?;
        let converter = factory.CreateFormatConverter().ok()?;
        converter
            .Initialize(
                &scaler,
                &GUID_WICPixelFormat32bppBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
            .ok()?;
        let mut bgra = vec![0u8; (THUMB * THUMB * 4) as usize];
        converter
            .CopyPixels(std::ptr::null(), THUMB * 4, &mut bgra)
            .ok()?;
        Some(bgra.chunks_exact(4).map(|p| [p[2], p[1], p[0]]).collect())
    }
}
