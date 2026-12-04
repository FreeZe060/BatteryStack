//! Repère le bouton « Widgets » de Windows 11 (la météo) dans la barre des
//! tâches, pour que notre widget ne se pose pas dessus.
//!
//! Quand les icônes de la barre des tâches sont alignées à gauche, Windows
//! place la météo à droite, collée à la zone de notification : exactement là
//! où va notre widget. Ce bouton n'est pas une fenêtre Win32 (c'est du XAML
//! dessiné par l'explorateur), `FindWindowEx` ne le voit donc pas. On passe
//! par UI Automation, l'API d'accessibilité qu'utilisent les lecteurs
//! d'écran : elle connaît chaque élément de la barre, avec sa position.
//!
//! UI Automation interroge l'explorateur, un autre processus : un appel peut
//! prendre quelques dizaines de millisecondes, voire bloquer si
//! l'explorateur ne répond plus. On le fait donc sur un thread à part, toutes
//! les quelques secondes, jamais sur le thread principal. Le résultat est
//! rangé dans une variable partagée, et le widget est prévenu par un message
//! Windows quand il change.

use super::Debounce;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use windows::core::BSTR;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::Variant::{VariantClear, VARIANT, VT_BSTR};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, TreeScope_Descendants, UIA_AutomationIdPropertyId,
};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_APP};

/// Message envoyé au widget quand la zone de la météo a changé.
pub const WM_OBSTACLE_CHANGED: u32 = WM_APP + 1;

/// Identifiant UI Automation du bouton météo/widgets de Windows 11.
const WIDGETS_BUTTON_ID: &str = "WidgetsButton";

/// Délai entre deux vérifications. La météo change de largeur quand son
/// texte change (« Ensoleillé » → « Temps dégagé »), d'où ce suivi régulier.
const POLL: Duration = Duration::from_secs(2);

/// Lectures identiques d'affilée avant d'accepter une nouvelle position :
/// pendant l'ouverture du panneau météo ou d'un menu, la barre donne parfois
/// une position fausse, un court instant.
const CONFIRMATIONS: u32 = 2;

/// Bords gauche et droit (en pixels écran) du bouton météo, s'il est
/// affiché dans la barre des tâches.
static OBSTACLE: Mutex<Option<(i32, i32)>> = Mutex::new(None);

/// Fenêtre du widget à prévenir (0 = pas de widget). Un `HWND` n'est qu'un
/// nombre : on le range dans un entier atomique pour le partager entre threads.
static TARGET: AtomicIsize = AtomicIsize::new(0);

/// Dernière position connue du bouton météo.
pub fn current() -> Option<(i32, i32)> {
    OBSTACLE.lock().ok().and_then(|o| *o)
}

/// Commence à suivre la météo pour ce widget (lance le thread au premier appel).
pub fn watch(hwnd: HWND) {
    TARGET.store(hwnd.0 as isize, Ordering::Relaxed);
    static STARTED: OnceLock<()> = OnceLock::new();
    STARTED.get_or_init(|| {
        let _ = std::thread::Builder::new()
            .name("widget-meteo".into())
            .spawn(run);
    });
}

/// Arrête de prévenir le widget (il vient d'être détruit).
pub fn unwatch() {
    TARGET.store(0, Ordering::Relaxed);
    if let Ok(mut o) = OBSTACLE.lock() {
        *o = None;
    }
}

fn run() {
    // SAFETY : initialise COM pour ce thread, qui n'a aucune fenêtre.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    // SAFETY : création classique de l'objet COM d'UI Automation.
    let automation: Option<IUIAutomation> =
        unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.ok();
    let Some(automation) = automation else {
        return;
    };
    // La première lecture est prise telle quelle ; ensuite, une position
    // ne remplace la précédente qu'après deux lectures identiques d'affilée.
    let mut stable: Option<Debounce<Option<(i32, i32)>>> = None;
    loop {
        let target = TARGET.load(Ordering::Relaxed);
        if target == 0 {
            stable = None;
        } else if let Ok(found) = find_widgets_button(&automation) {
            let changed = match stable.as_mut() {
                Some(stable) => stable.push(found),
                None => {
                    stable = Some(Debounce::new(found, CONFIRMATIONS));
                    true
                }
            };
            let value = stable.as_ref().map(|s| s.get()).unwrap_or(found);
            if let Ok(mut o) = OBSTACLE.lock() {
                *o = value;
            }
            if changed {
                // SAFETY : si la fenêtre a disparu entre-temps, l'appel
                // échoue simplement.
                unsafe {
                    let _ = PostMessageW(
                        Some(HWND(target as *mut _)),
                        WM_OBSTACLE_CHANGED,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            }
        }
        std::thread::sleep(POLL);
    }
}

/// Cherche le bouton météo dans la barre des tâches principale.
///
/// - `Ok(Some(..))` : trouvé, avec ses bords gauche et droit ;
/// - `Ok(None)` : la barre a répondu, il n'y a pas de météo ;
/// - `Err(())` : la barre n'a pas répondu correctement. C'est fréquent
///   pendant qu'un panneau ou un menu de la barre est ouvert : on garde
///   alors la dernière position connue au lieu de croire la météo partie.
fn find_widgets_button(automation: &IUIAutomation) -> Result<Option<(i32, i32)>, ()> {
    // SAFETY : appels COM sur des objets valides ; `FindWindowW` ne fait que
    // chercher une fenêtre par sa classe.
    unsafe {
        let taskbar = FindWindowW(windows::core::w!("Shell_TrayWnd"), None).map_err(drop)?;
        let root = automation.ElementFromHandle(taskbar).map_err(drop)?;
        let mut id = bstr_variant(WIDGETS_BUTTON_ID);
        let condition = automation.CreatePropertyCondition(UIA_AutomationIdPropertyId, &id);
        // Libère la chaîne que porte le VARIANT.
        let _ = VariantClear(&mut id);
        let condition = condition.map_err(drop)?;
        let button = match root.FindFirst(TreeScope_Descendants, &condition) {
            Ok(button) => button,
            // Aucun élément trouvé : l'appel « réussit » avec un pointeur
            // nul, que le crate `windows` traduit en erreur sans code.
            Err(e) if e.code().is_ok() => return Ok(None),
            Err(_) => return Err(()),
        };
        // Bouton désactivé dans les réglages : il peut rester dans l'arbre,
        // mais caché.
        if button.CurrentIsOffscreen().map_err(drop)?.as_bool() {
            return Ok(None);
        }
        let rect = button.CurrentBoundingRectangle().map_err(drop)?;
        Ok((rect.right > rect.left).then_some((rect.left, rect.right)))
    }
}

/// Un VARIANT qui contient une chaîne (BSTR) : le type « valeur
/// quelconque » de COM. À libérer avec `VariantClear`.
fn bstr_variant(text: &str) -> VARIANT {
    let mut variant = VARIANT::default();
    // SAFETY : on remplit l'union selon son étiquette `vt` ; le BSTR
    // appartient désormais au VARIANT, qui le libérera dans `VariantClear`.
    unsafe {
        let inner = &mut *variant.Anonymous.Anonymous;
        inner.vt = VT_BSTR;
        inner.Anonymous.bstrVal = std::mem::ManuallyDrop::new(BSTR::from(text));
    }
    variant
}
