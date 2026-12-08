//! La fenêtre du widget, en Win32 pur (sans WebView) : une petite fenêtre
//! sans bordure, intégrée à la barre des tâches, juste à gauche de la zone
//! de notification.
//!
//! C'est une fenêtre « en couches » (layered) : on lui donne une image avec
//! transparence par pixel (`UpdateLayeredWindow`) et Windows s'occupe de
//! l'afficher. Rien n'est redessiné tant que rien ne change.
//!
//! Tout ce fichier s'exécute sur le thread principal de l'appli, celui qui
//! fait tourner la boucle de messages de Windows. C'est obligatoire : une
//! fenêtre reçoit ses messages sur le thread qui l'a créée.
//!
//! ## Faire partie de la barre des tâches
//!
//! Le widget est une fenêtre *enfant* de la barre des tâches
//! (`Shell_TrayWnd`), comme la météo de Windows 11. Il est donc dessiné
//! dans la barre, et pas au-dessus de tout l'écran :
//! - un onglet qu'on fait glisser, un menu ou une vidéo en plein écran
//!   passent devant lui, exactement comme devant la météo ;
//! - quand Windows fait passer la barre derrière une fenêtre en plein écran,
//!   le widget la suit, sans attendre qu'on clique sur cette fenêtre ;
//! - en masquage automatique, il glisse avec la barre.
//!
//! Parmi les fenêtres de la barre, on se remet au premier rang (contenu de
//! la barre en dessous, nous au-dessus) à chaque changement de fenêtre
//! active et à chaque tic du minuteur : ça ne concerne que la barre.
//!
//! Une fenêtre enfant « en couches » demande que l'exe se déclare compatible
//! Windows 8 et plus dans son manifeste (`windows-app-manifest.xml`).
//! Si Windows refuse quand même, on revient à l'ancienne méthode : une
//! fenêtre « toujours au premier plan » posée par-dessus la barre.
//!
//! Quand l'explorateur redémarre, la barre est détruite et notre fenêtre
//! avec elle : on la recrée dès que la nouvelle barre est là.
//!
//! ## Disparaître dès qu'un jeu passe en plein écran
//!
//! Le widget suit déjà la barre des tâches, mais on se cache aussi
//! franchement quand une appli est en plein écran (jeu, vidéo, présentation),
//! pour ne pas réapparaître une fraction de seconde lors d'un Alt+Tab. En
//! mode « par-dessus la barre » (repli), on se cache aussi quand la barre est
//! en masquage automatique. Deux indices :
//! - la fenêtre au premier plan couvre tout l'écran de la barre des tâches
//!   (`foreground_is_fullscreen`) : immédiat, dès l'Alt+Tab ;
//! - `SHQueryUserNotificationState`, la réponse de Windows lui-même, qui
//!   couvre aussi les présentations mais arrive parfois avec du retard.
//!
//! Un jeu met souvent un instant à prendre tout l'écran après avoir pris la
//! main. Après chaque changement de fenêtre active, on revérifie donc toutes
//! les 100 ms pendant 3 secondes, puis on revient à une vérification par
//! seconde (quelques appels de fonction, rien de coûteux).
//!
//! ## Animations
//!
//! `anim.rs` dit à quel moment redessiner (`next_frame`). Pendant un
//! mouvement, un troisième minuteur redessine environ 60 fois par seconde,
//! sans refaire les vérifications de plein écran ni le placement
//! (`animate`) ; dès que tout est immobile, il s'arrête. Les animations
//! restent actives même si Windows demande moins d'animations (choix du
//! projet : le réglage est souvent coupé pour les fenêtres du système, pas
//! pour les petites animations d'une appli).

use super::anim::Motion;
use super::colors;
use super::obstacle::{self, WM_OBSTACLE_CHANGED};
use super::render::{self, Frame, Item, TextRenderer};
use super::theme::{self, Palette, WidgetTheme};
use crate::sources::DeviceKind;
use std::cell::RefCell;
use std::sync::OnceLock;
use std::time::Instant;
use tauri::AppHandle;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject, GetDC,
    GetTextExtentPoint32W, GetTextFaceW, ReleaseDC, SelectObject, SetBkMode, SetTextColor,
    TextOutW, ANTIALIASED_QUALITY, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION,
    CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DIB_RGB_COLORS, FW_SEMIBOLD, HBITMAP, HDC, HFONT,
    HGDIOBJ, OUT_DEFAULT_PRECIS, TRANSPARENT,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, ScreenToClient, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::Shell::{
    SHAppBarMessage, SHQueryUserNotificationState, ABM_GETSTATE, ABS_AUTOHIDE, APPBARDATA,
    QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, FindWindowExW, FindWindowW, GetClassNameW,
    GetDesktopWindow, GetForegroundWindow, GetShellWindow, GetWindow, GetWindowLongW,
    GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, KillTimer,
    LoadCursorW, RegisterClassExW, RegisterWindowMessageW, SetTimer, SetWindowPos, ShowWindow,
    EVENT_SYSTEM_FOREGROUND, GWL_EXSTYLE, GW_OWNER, HWND_TOP, HWND_TOPMOST, IDC_HAND,
    MA_NOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_HIDE, ULW_ALPHA,
    WINEVENT_OUTOFCONTEXT, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_DWMCOLORIZATIONCOLORCHANGED,
    WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_NCDESTROY, WM_SETTINGCHANGE, WM_TIMER,
    WNDCLASSEXW, WS_CHILD, WS_CLIPSIBLINGS, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};

const CLASS_NAME: PCWSTR = w!("BatteryStackTaskbarWidget");
const TIMER_ID: usize = 1;
/// Minuteur rapide, actif juste après un changement de fenêtre active.
const FAST_TIMER_ID: usize = 2;
/// Minuteur des animations, actif seulement pendant un mouvement.
const ANIM_TIMER_ID: usize = 3;
/// « La souris a quitté la fenêtre ». Déclaré dans le module `Controls` du
/// crate `windows`, qu'on évite d'activer pour une seule constante.
const WM_MOUSELEAVE: u32 = 0x02A3;
/// Vérification de routine du plein écran.
const TIMER_MS: u32 = 1_000;
/// On se remet devant la barre des tâches tous les 5 tics (5 secondes).
const KEEP_ON_TOP_EVERY: u32 = 5;
const FAST_TIMER_MS: u32 = 100;
/// 30 × 100 ms : le temps qu'un jeu bascule en plein écran.
const FAST_TICKS: u32 = 30;
/// Vérifications positives d'affilée avant de se cacher (≈ 100 ms).
const HIDE_AFTER: u32 = 2;
/// Nouvel essai de création, toutes les secondes, après un redémarrage de
/// l'explorateur.
const REBUILD_MS: u32 = 1_000;
/// Espace entre le widget et la zone de notification, à 100 %.
const MARGIN: f32 = 8.0;

/// Pour ouvrir les réglages au clic. Rempli une fois au démarrage.
static APP: OnceLock<AppHandle> = OnceLock::new();

pub fn init(app: &AppHandle) {
    let _ = APP.set(app.clone());
}

/// État du widget. `thread_local!` : chaque thread a sa propre copie, et
/// seul le thread principal s'en sert. `RefCell` permet de le modifier
/// sans `Mutex`, puisqu'un seul thread y touche.
struct Widget {
    hwnd: HWND,
    /// `true` : fenêtre enfant de la barre des tâches (cas normal).
    /// `false` : repli, fenêtre « toujours au premier plan » par-dessus.
    child: bool,
    hook: HWINEVENTHOOK,
    items: Vec<Item>,
    /// Identifiant de l'appareil de chaque pastille (pour la pop-up).
    ids: Vec<String>,
    /// Micro coupé (tous les micros) : `None` s'il n'y a aucun micro.
    mic_muted: Option<bool>,
    low_threshold: u8,
    theme: WidgetTheme,
    tracking_mouse: bool,
    frame: Option<Frame>,
    /// Où en sont les animations (survol, chiffres, charge, apparition).
    motion: Motion,
    /// Dernier dessin réussi : la fenêtre est visible à `placed`, avec ces
    /// réglages. `None` : cachée (la prochaine apparition sera en fondu).
    placed: Option<Placement>,
    /// Police mise en cache entre deux images (recréée si l'échelle change).
    text: Option<GdiText>,
    /// Caché à cause du plein écran ou du masquage automatique : le
    /// minuteur le réaffichera quand ça cessera.
    hidden_by_system: bool,
    /// Vérifications « plein écran » positives d'affilée. On ne se cache
    /// qu'à partir de `HIDE_AFTER` : un menu ou un panneau de Windows qui
    /// passe un instant au premier plan ne fait plus clignoter le widget.
    hide_votes: u32,
    /// Tics du minuteur de routine, pour `KEEP_ON_TOP_EVERY`.
    ticks: u32,
    /// Tics restants du minuteur rapide (0 : arrêté).
    fast_ticks_left: u32,
}

/// Où et comment le widget est affiché en ce moment.
#[derive(Clone, Copy)]
struct Placement {
    x: i32,
    y: i32,
    scale: f32,
    /// Couleurs du thème, calculées une fois par dessin complet (les images
    /// d'animation les réutilisent sans relire le registre).
    palette: Palette,
}

thread_local! {
    static WIDGET: RefCell<Option<Widget>> = const { RefCell::new(None) };
    /// Minuteur qui recrée la fenêtre après un redémarrage de l'explorateur
    /// (0 : arrêté).
    static REBUILD_TIMER: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Applique le dernier état : crée, met à jour, cache ou détruit le widget.
pub fn apply(
    enabled: bool,
    mut items: Vec<Item>,
    ids: Vec<String>,
    low_threshold: u8,
    theme: WidgetTheme,
) {
    if !enabled {
        destroy();
        return;
    }
    WIDGET.with(|cell| {
        let Ok(mut slot) = cell.try_borrow_mut() else {
            return;
        };
        if slot.is_none() {
            *slot = create();
        }
        if let Some(widget) = slot.as_mut() {
            // La fenêtre a disparu avec l'ancienne barre des tâches sans
            // qu'on le remarque : on la fera recréer.
            // SAFETY : `IsWindow` ne fait que vérifier un identifiant.
            if !unsafe { IsWindow(Some(widget.hwnd)) }.as_bool() {
                start_rebuild();
            }
            if has_headset(&items) && widget.mic_muted.is_none() {
                widget.mic_muted = crate::mic::all_muted();
            }
            mark_mic(&mut items, widget.mic_muted);
            widget.motion.sync(&items, Instant::now());
            widget.items = items;
            widget.ids = ids;
            widget.low_threshold = low_threshold;
            widget.theme = theme;
            redraw(widget);
        }
    });
}

/// Un casque est-il affiché ? Sinon, inutile de lire l'état du micro.
fn has_headset(items: &[Item]) -> bool {
    items
        .iter()
        .any(|i| i.connected && i.kind == DeviceKind::Headset)
}

/// Pose le badge « micro coupé » sur les casques.
fn mark_mic(items: &mut [Item], muted: Option<bool>) {
    for item in items.iter_mut() {
        // Un casque déconnecté n'a pas de micro à montrer.
        item.mic_muted = item.connected && item.kind == DeviceKind::Headset && muted == Some(true);
    }
}

/// Relit l'état du micro et redessine si le badge doit changer.
/// Appelé chaque seconde (s'il y a un casque) et après un clic dans la pop-up.
pub fn refresh_mic() {
    with_widget(|widget| {
        if !has_headset(&widget.items) {
            return;
        }
        let muted = crate::mic::all_muted();
        if muted == widget.mic_muted {
            return;
        }
        widget.mic_muted = muted;
        mark_mic(&mut widget.items, muted);
        let items = widget.items.clone();
        widget.motion.sync(&items, Instant::now());
        redraw(widget);
    });
}

/// La souris arrive sur la pastille `index` (ou quitte le widget) :
/// on prévient la pop-up de survol.
fn hover_peek(widget: &Widget, index: Option<usize>) {
    let Some(app) = APP.get() else {
        return;
    };
    // Pas de pop-up sur un appareil déconnecté : rien de vivant à montrer.
    let index = index.filter(|&i| widget.items.get(i).is_some_and(|it| it.connected));
    let target = index.and_then(|i| {
        let frame = widget.frame.as_ref()?;
        let (a, b) = *frame.chips.get(i)?;
        // Place réelle de la fenêtre à l'écran (et non `placed`), pour
        // rester juste si le widget devient un jour une fenêtre enfant.
        let mut window = RECT::default();
        // SAFETY : fenêtre à nous ; Windows remplit le RECT.
        unsafe { GetWindowRect(widget.hwnd, &mut window) }.ok()?;
        let rect = crate::peek::Rect {
            left: window.left + a,
            top: window.top,
            right: window.left + b,
            bottom: window.top + frame.height as i32,
        };
        Some((widget.ids.get(i)?.clone(), rect))
    });
    match target {
        Some((id, rect)) => crate::peek::hover(app, id, rect),
        None => crate::peek::leave(),
    }
}

fn destroy() {
    let widget = WIDGET.with(|cell| cell.try_borrow_mut().ok().and_then(|mut w| w.take()));
    if let Some(widget) = widget {
        // SAFETY : la fenêtre et le crochet ont été créés par nous, sur ce thread.
        obstacle::unwatch();
        colors::unwatch();
        unsafe {
            let _ = KillTimer(Some(widget.hwnd), TIMER_ID);
            let _ = KillTimer(Some(widget.hwnd), FAST_TIMER_ID);
            let _ = KillTimer(Some(widget.hwnd), ANIM_TIMER_ID);
            let _ = UnhookWinEvent(widget.hook);
            let _ = DestroyWindow(widget.hwnd);
        }
    }
}

fn create() -> Option<Widget> {
    // SAFETY : appels Win32 classiques ; les chaînes sont des constantes `w!`.
    unsafe {
        // Pas encore de barre des tâches (session qui démarre) : on
        // réessaiera à la prochaine mise à jour des appareils.
        let taskbar = FindWindowW(w!("Shell_TrayWnd"), None).ok()?;
        let (hwnd, child) = create_window(taskbar)?;
        let hook = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(on_foreground_change),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );
        Some(Widget {
            hwnd,
            child,
            hook,
            items: Vec::new(),
            ids: Vec::new(),
            mic_muted: None,
            low_threshold: 20,
            theme: WidgetTheme::default(),
            tracking_mouse: false,
            frame: None,
            motion: Motion::new(true, Instant::now()),
            placed: None,
            text: None,
            hidden_by_system: false,
            hide_votes: 0,
            ticks: 0,
            fast_ticks_left: 0,
        })
    }
}

/// Crée la fenêtre du widget dans `taskbar` (ou par-dessus, en repli) et
/// lance son minuteur. Renvoie la fenêtre et `true` si c'est une enfant de
/// la barre.
unsafe fn create_window(taskbar: HWND) -> Option<(HWND, bool)> {
    let instance = GetModuleHandleW(None).ok()?;
    // La classe de fenêtre n'est enregistrée qu'une fois par processus ;
    // un second appel échoue sans conséquence.
    let class = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(window_proc),
        hInstance: instance.into(),
        hCursor: LoadCursorW(None, IDC_HAND).unwrap_or_default(),
        lpszClassName: CLASS_NAME,
        ..Default::default()
    };
    RegisterClassExW(&class);

    // Cas normal : une fenêtre enfant de la barre des tâches, avec
    // transparence par pixel, qui ne prend jamais le focus.
    let child = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_NOACTIVATE,
        CLASS_NAME,
        w!("BatteryStack"),
        WS_CHILD | WS_CLIPSIBLINGS,
        0,
        0,
        0,
        0,
        Some(taskbar),
        None,
        Some(instance.into()),
        None,
    );
    let (hwnd, is_child) = match child {
        Ok(hwnd) => (hwnd, true),
        // Repli : pas de bouton dans la barre des tâches ni dans Alt+Tab,
        // jamais actif, toujours devant, transparence par pixel.
        Err(_) => (
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
                CLASS_NAME,
                w!("BatteryStack"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instance.into()),
                None,
            )
            .ok()?,
            false,
        ),
    };
    SetTimer(Some(hwnd), TIMER_ID, TIMER_MS, None);
    obstacle::watch(hwnd);
    colors::watch(hwnd);
    Some((hwnd, is_child))
}

/// Lance (une seule fois) le minuteur qui recrée la fenêtre du widget.
fn start_rebuild() {
    REBUILD_TIMER.with(|timer| {
        if timer.get() == 0 {
            // SAFETY : minuteur du thread (sans fenêtre), arrêté par `stop_rebuild`.
            let id = unsafe { SetTimer(None, 0, REBUILD_MS, Some(rebuild_tick)) };
            timer.set(id);
        }
    });
}

fn stop_rebuild() {
    REBUILD_TIMER.with(|timer| {
        let id = timer.replace(0);
        if id != 0 {
            // SAFETY : minuteur créé par `start_rebuild` sur ce thread.
            unsafe {
                let _ = KillTimer(None, id);
            }
        }
    });
}

/// Toutes les secondes après la disparition de notre fenêtre : la recrée
/// dès que la nouvelle barre des tâches existe.
unsafe extern "system" fn rebuild_tick(_hwnd: HWND, _msg: u32, _id: usize, _time: u32) {
    let done = WIDGET.with(|cell| {
        let Ok(mut slot) = cell.try_borrow_mut() else {
            return false;
        };
        // Widget coupé dans les réglages : plus rien à recréer.
        let Some(widget) = slot.as_mut() else {
            return true;
        };
        if IsWindow(Some(widget.hwnd)).as_bool() {
            return true;
        }
        let Ok(taskbar) = FindWindowW(w!("Shell_TrayWnd"), None) else {
            return false;
        };
        let Some((hwnd, child)) = create_window(taskbar) else {
            return false;
        };
        widget.hwnd = hwnd;
        widget.child = child;
        widget.tracking_mouse = false;
        widget.frame = None;
        widget.placed = None;
        widget.hidden_by_system = false;
        widget.hide_votes = 0;
        widget.fast_ticks_left = 0;
        redraw(widget);
        true
    });
    if done {
        stop_rebuild();
    }
}

/// Redessine et repositionne le widget, ou le cache s'il ne doit pas se voir.
fn redraw(widget: &mut Widget) {
    // SAFETY : `FindWindowW` ne fait que chercher une fenêtre par sa classe.
    let taskbar = unsafe { FindWindowW(w!("Shell_TrayWnd"), None) };
    let Ok(taskbar) = taskbar else {
        hide(widget);
        return;
    };
    if widget.items.is_empty() || widget.hidden_by_system {
        hide(widget);
        return;
    }

    let scale = unsafe { GetDpiForWindow(taskbar) }.max(96) as f32 / 96.0;
    let light = crate::taskbar::current_style().light_taskbar;
    let system = colors::current(light, widget.theme == WidgetTheme::Wallpaper);
    let palette = theme::palette(widget.theme, light, system);
    let now = Instant::now();
    let Some(frame) = draw(widget, scale, &palette, now) else {
        return;
    };

    let Some((x, y)) = position(taskbar, &frame, scale) else {
        hide(widget);
        return;
    };
    // Il était caché (démarrage, fin du plein écran) : il revient en fondu.
    if widget.placed.is_none() {
        widget.motion.appear(now);
    }
    let opacity = widget.motion.opacity(now);
    if widget.child {
        // Coordonnées dans la barre des tâches, et non plus à l'écran.
        let mut origin = POINT { x, y };
        // SAFETY : on passe l'adresse d'un POINT que Windows convertit, puis
        // on déplace notre propre fenêtre.
        unsafe {
            let _ = ScreenToClient(taskbar, &mut origin);
            let _ = SetWindowPos(
                widget.hwnd,
                Some(HWND_TOP),
                origin.x,
                origin.y,
                frame.width as i32,
                frame.height as i32,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
        upload(widget.hwnd, &frame, None, opacity);
    } else {
        upload(widget.hwnd, &frame, Some(POINT { x, y }), opacity);
        keep_on_top(widget);
    }
    widget.frame = Some(frame);
    widget.placed = Some(Placement {
        x,
        y,
        scale,
        palette,
    });
    schedule(widget, now);
}

/// Image suivante d'une animation : même place, mêmes réglages, seul le
/// dessin change. Les vérifications (plein écran, position) restent au
/// rythme des autres minuteurs.
fn animate(widget: &mut Widget) {
    let Some(placed) = widget.placed else {
        stop_animation(widget);
        return;
    };
    let now = Instant::now();
    let Some(frame) = draw(widget, placed.scale, &placed.palette, now) else {
        return;
    };
    // La largeur ne change qu'avec la liste des appareils, qui passe par
    // `redraw` ; par sécurité, on replace si jamais elle a bougé.
    if widget.frame.as_ref().map(|f| f.width) != Some(frame.width) {
        redraw(widget);
        return;
    }
    // Une fenêtre enfant reste où `redraw` l'a mise : pas de position.
    let origin = (!widget.child).then_some(POINT {
        x: placed.x,
        y: placed.y,
    });
    upload(widget.hwnd, &frame, origin, widget.motion.opacity(now));
    widget.frame = Some(frame);
    schedule(widget, now);
}

/// Dessine le widget tel qu'il doit être à l'instant `now`.
fn draw(widget: &mut Widget, scale: f32, palette: &Palette, now: Instant) -> Option<Frame> {
    if widget.text.as_ref().map(|t| t.scale) != Some(scale) {
        widget.text = None;
        widget.text = Some(GdiText::new(scale)?);
    }
    let text = widget.text.as_ref()?;
    let looks = widget.motion.looks(now);
    Some(render::render(
        &widget.items,
        &looks,
        widget.low_threshold,
        palette,
        scale,
        text,
    ))
}

/// Programme la prochaine image d'animation, ou arrête le minuteur si plus
/// rien ne bouge.
fn schedule(widget: &Widget, now: Instant) {
    match widget.motion.next_frame(now) {
        Some(delay) => {
            let ms = delay.as_millis().clamp(10, u32::MAX as u128) as u32;
            // SAFETY : fenêtre à nous ; un minuteur du même numéro est remplacé.
            unsafe { SetTimer(Some(widget.hwnd), ANIM_TIMER_ID, ms, None) };
        }
        None => stop_animation(widget),
    }
}

fn stop_animation(widget: &Widget) {
    // SAFETY : fenêtre à nous.
    unsafe {
        let _ = KillTimer(Some(widget.hwnd), ANIM_TIMER_ID);
    }
}

fn hide(widget: &mut Widget) {
    // Plein écran, plus d'appareil… : la pop-up de survol part avec nous.
    if widget.placed.is_some() {
        if let Some(app) = APP.get() {
            crate::peek::dismiss(app);
        }
    }
    widget.placed = None;
    stop_animation(widget);
    // SAFETY : fenêtre à nous.
    unsafe {
        let _ = ShowWindow(widget.hwnd, SW_HIDE);
    }
}

/// Coin haut gauche du widget, à l'écran : collé à gauche de la zone de
/// notification (ou de la météo de Windows 11 si elle s'y trouve) et centré
/// verticalement dans la barre des tâches.
fn position(taskbar: HWND, frame: &Frame, scale: f32) -> Option<(i32, i32)> {
    let mut bar = RECT::default();
    // SAFETY : on passe l'adresse de RECT que Windows remplit.
    unsafe { GetWindowRect(taskbar, &mut bar) }.ok()?;
    // La zone de notification (« ^ », icônes, horloge). Si on ne la trouve
    // pas, on se met à une distance raisonnable du bord droit.
    let tray = unsafe { FindWindowExW(Some(taskbar), None, w!("TrayNotifyWnd"), None) }
        .ok()
        .and_then(|tray| {
            let mut rect = RECT::default();
            unsafe { GetWindowRect(tray, &mut rect) }.ok()?;
            let valid = rect.right > rect.left && rect.left > bar.left && rect.right <= bar.right;
            valid.then_some(rect.left)
        });
    let right = tray.unwrap_or(bar.right - (300.0 * scale) as i32);
    let x = super::place_x(
        right,
        frame.width as i32,
        (MARGIN * scale) as i32,
        obstacle::current(),
    );
    let y = bar.top + (bar.bottom - bar.top - frame.height as i32) / 2;
    (x > bar.left).then_some((x, y))
}

/// Met à jour `hidden_by_system`. Se cacher demande `HIDE_AFTER`
/// vérifications positives d'affilée ; réapparaître est immédiat.
/// Renvoie `true` si l'état a changé.
fn update_hidden(widget: &mut Widget, taskbar: HWND) -> bool {
    widget.hide_votes = if should_hide(taskbar, widget.child) {
        widget.hide_votes.saturating_add(1)
    } else {
        0
    };
    let hidden = widget.hide_votes >= HIDE_AFTER;
    let changed = hidden != widget.hidden_by_system;
    widget.hidden_by_system = hidden;
    changed
}

/// Plein écran (jeu, vidéo, présentation) ou, pour le repli par-dessus la
/// barre, barre en masquage automatique (une fenêtre enfant, elle, glisse
/// avec la barre).
fn should_hide(taskbar: HWND, child: bool) -> bool {
    if foreground_is_fullscreen(taskbar) {
        return true;
    }
    // SAFETY : fonctions sans pointeur, sauf APPBARDATA qu'on initialise.
    unsafe {
        let fullscreen = matches!(
            SHQueryUserNotificationState(),
            // Pas `QUNS_BUSY` : Windows le renvoie aussi quand un de ses
            // panneaux est ouvert (météo, menu de la barre…). Les fenêtres
            // plein écran qu'il signale sont détectées par
            // `foreground_is_fullscreen`.
            Ok(QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE)
        );
        let mut data = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            ..Default::default()
        };
        let autohide =
            !child && SHAppBarMessage(ABM_GETSTATE, &mut data) as u32 & ABS_AUTOHIDE != 0;
        fullscreen || autohide
    }
}

/// La fenêtre au premier plan couvre-t-elle tout l'écran où se trouve la
/// barre des tâches ? Un jeu en plein écran sur un autre écran ne cache pas
/// le widget : il ne le recouvre pas.
fn foreground_is_fullscreen(taskbar: HWND) -> bool {
    // SAFETY : fonctions de lecture ; on passe l'adresse de structures
    // qu'on initialise et que Windows remplit.
    unsafe {
        let window = GetForegroundWindow();
        if window.is_invalid()
            || window == GetDesktopWindow()
            || window == GetShellWindow()
            || !IsWindowVisible(window).as_bool()
            || IsIconic(window).as_bool()
        {
            return false;
        }
        // Les panneaux et menus de Windows (météo, clic droit sur la barre,
        // zone de notification…) sont souvent des fenêtres transparentes
        // grandes comme l'écran. Ils appartiennent à l'explorateur, n'ont
        // pas de bouton dans la barre des tâches (fenêtre outil, « sans
        // activation » ou possédée par une autre) : un jeu, jamais.
        let mut shell_pid = 0;
        let mut window_pid = 0;
        GetWindowThreadProcessId(taskbar, Some(&mut shell_pid));
        GetWindowThreadProcessId(window, Some(&mut window_pid));
        let ex_style = GetWindowLongW(window, GWL_EXSTYLE) as u32;
        let flyout_style = WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0;
        if window_pid == shell_pid
            || ex_style & flyout_style != 0
            || GetWindow(window, GW_OWNER).is_ok_and(|owner| !owner.is_invalid())
        {
            return false;
        }
        // Le bureau (fond d'écran) et la barre des tâches couvrent eux
        // aussi l'écran ou y touchent : ce ne sont pas des jeux.
        let mut class = [0u16; 32];
        let len = GetClassNameW(window, &mut class).max(0) as usize;
        let class = String::from_utf16_lossy(&class[..len.min(class.len())]);
        if matches!(
            class.as_str(),
            "Progman"
                | "WorkerW"
                | "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "Windows.UI.Core.CoreWindow"
                | "XamlExplorerHostIslandWindow"
                | "Xaml_WindowedPopupClass"
        ) {
            return false;
        }
        let mut rect = RECT::default();
        if GetWindowRect(window, &mut rect).is_err() {
            return false;
        }
        let monitor = MonitorFromWindow(taskbar, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return false;
        }
        let m = info.rcMonitor;
        super::covers_monitor(
            (rect.left, rect.top, rect.right, rect.bottom),
            (m.left, m.top, m.right, m.bottom),
        )
    }
}

/// Fenêtre enfant : premier rang parmi les fenêtres de la barre des tâches
/// (devant son contenu, jamais devant les autres applis). Repli : devant
/// tout l'écran, puisque la barre est elle-même « toujours au premier plan ».
fn keep_on_top(widget: &Widget) {
    let order = if widget.child { HWND_TOP } else { HWND_TOPMOST };
    // SAFETY : fenêtre à nous ; on ne change ni la taille ni la position.
    unsafe {
        let _ = SetWindowPos(
            widget.hwnd,
            Some(order),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
}

/// Envoie l'image à Windows : on la copie dans un bitmap GDI, puis
/// `UpdateLayeredWindow` l'affiche avec sa transparence.
/// `opacity` (0 à 1) s'applique à toute l'image : c'est le fondu d'apparition.
/// `origin` : nouvelle position à l'écran, ou `None` pour ne pas bouger.
fn upload(hwnd: HWND, frame: &Frame, origin: Option<POINT>, opacity: f32) {
    // SAFETY : chaque objet GDI créé ici est libéré avant de sortir.
    unsafe {
        let screen = GetDC(None);
        let memory = CreateCompatibleDC(Some(screen));
        if let Some((bitmap, bits)) = dib_section(memory, frame.width, frame.height) {
            std::ptr::copy_nonoverlapping(frame.bgra.as_ptr(), bits, frame.bgra.len());
            let old = SelectObject(memory, bitmap.into());
            let blend = BLENDFUNCTION {
                BlendOp: windows::Win32::Graphics::Gdi::AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: (opacity.clamp(0.0, 1.0) * 255.0).round() as u8,
                AlphaFormat: windows::Win32::Graphics::Gdi::AC_SRC_ALPHA as u8,
            };
            let _ = windows::Win32::UI::WindowsAndMessaging::UpdateLayeredWindow(
                hwnd,
                Some(screen),
                origin.as_ref().map(|p| p as *const POINT),
                Some(&SIZE {
                    cx: frame.width as i32,
                    cy: frame.height as i32,
                }),
                Some(memory),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            SelectObject(memory, old);
            let _ = DeleteObject(bitmap.into());
        }
        let _ = DeleteDC(memory);
        ReleaseDC(None, screen);
    }
}

/// Bitmap 32 bits « de haut en bas » dont on peut écrire les pixels.
unsafe fn dib_section(dc: HDC, width: u32, height: u32) -> Option<(HBITMAP, *mut u8)> {
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width as i32,
            // Hauteur négative : la première ligne est en haut, comme notre image.
            biHeight: -(height as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    let bitmap = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
    (!bits.is_null()).then_some((bitmap, bits as *mut u8))
}

/// Texte dessiné par GDI avec la police de Windows 11.
struct GdiText {
    /// Échelle pour laquelle la police a été créée.
    scale: f32,
    dc: HDC,
    font: HFONT,
    old: HGDIOBJ,
}

impl GdiText {
    fn new(scale: f32) -> Option<Self> {
        let height = -(render::FONT_PX * scale).round() as i32;
        // SAFETY : objets GDI libérés dans `Drop`.
        unsafe {
            let dc = CreateCompatibleDC(None);
            if dc.is_invalid() {
                return None;
            }
            // « Segoe UI Variable » est la police de Windows 11 ; sous
            // Windows 10 elle n'existe pas et on prend « Segoe UI ».
            let mut font = make_font(height, w!("Segoe UI Variable Text"));
            let mut old = SelectObject(dc, font.into());
            let mut face = [0u16; 32];
            let len = GetTextFaceW(dc, Some(&mut face)).max(0) as usize;
            if !String::from_utf16_lossy(&face[..len.min(32)]).starts_with("Segoe UI Variable") {
                SelectObject(dc, old);
                let _ = DeleteObject(font.into());
                font = make_font(height, w!("Segoe UI"));
                old = SelectObject(dc, font.into());
            }
            Some(GdiText {
                scale,
                dc,
                font,
                old,
            })
        }
    }
}

unsafe fn make_font(height: i32, face: PCWSTR) -> HFONT {
    CreateFontW(
        height,
        0,
        0,
        0,
        FW_SEMIBOLD.0 as i32,
        0,
        0,
        0,
        DEFAULT_CHARSET,
        OUT_DEFAULT_PRECIS,
        CLIP_DEFAULT_PRECIS,
        // Anticrénelage en niveaux de gris : ClearType ajouterait des
        // franges colorées, visibles sur un fond transparent.
        ANTIALIASED_QUALITY,
        0,
        face,
    )
}

impl TextRenderer for GdiText {
    fn measure(&self, text: &str) -> (u32, u32) {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut size = SIZE::default();
        // SAFETY : `wide` vit jusqu'à la fin de l'appel.
        let _ = unsafe { GetTextExtentPoint32W(self.dc, &wide, &mut size) };
        (size.cx.max(0) as u32, size.cy.max(0) as u32)
    }

    fn rasterize(&self, text: &str) -> (Vec<u8>, u32, u32) {
        let (width, height) = self.measure(text);
        if width == 0 || height == 0 {
            return (Vec::new(), 0, 0);
        }
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut mask = vec![0u8; (width * height) as usize];
        // SAFETY : on écrit en blanc sur noir dans un bitmap à nous, puis on
        // lit ses `width × height` pixels de 4 octets.
        unsafe {
            if let Some((bitmap, bits)) = dib_section(self.dc, width, height) {
                let previous = SelectObject(self.dc, bitmap.into());
                SetTextColor(self.dc, COLORREF(0x00FF_FFFF));
                SetBkMode(self.dc, TRANSPARENT);
                let _ = TextOutW(self.dc, 0, 0, &wide);
                let pixels = std::slice::from_raw_parts(bits, (width * height * 4) as usize);
                // Texte blanc sur fond noir : la luminosité (canal vert) donne
                // directement la couverture de chaque pixel.
                for (m, px) in mask.iter_mut().zip(pixels.chunks_exact(4)) {
                    *m = px[1];
                }
                SelectObject(self.dc, previous);
                let _ = DeleteObject(bitmap.into());
            }
        }
        (mask, width, height)
    }
}

impl Drop for GdiText {
    fn drop(&mut self) {
        // SAFETY : on remet l'ancien objet avant de supprimer la police.
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.font.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// Appelé par Windows quand la fenêtre active change.
unsafe extern "system" fn on_foreground_change(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    with_widget(|widget| {
        if let Ok(taskbar) = FindWindowW(w!("Shell_TrayWnd"), None) {
            update_hidden(widget, taskbar);
        }
        redraw(widget);
        // Le jeu peut prendre tout l'écran un peu après avoir pris la main :
        // on surveille de près pendant quelques secondes.
        widget.fast_ticks_left = FAST_TICKS;
        SetTimer(Some(widget.hwnd), FAST_TIMER_ID, FAST_TIMER_MS, None);
    });
}

/// Le plein écran a-t-il commencé ou cessé depuis le dernier dessin ? Si
/// oui, on redessine (ce qui cache ou réaffiche le widget).
fn recheck_hidden(widget: &mut Widget) -> bool {
    // SAFETY : `FindWindowW` ne fait que chercher une fenêtre par sa classe.
    let Ok(taskbar) = (unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }) else {
        return false;
    };
    if update_hidden(widget, taskbar) {
        redraw(widget);
    }
    widget.hidden_by_system
}

/// Exécute `f` sur le widget s'il existe et n'est pas déjà en cours d'usage
/// (Windows peut nous rappeler pendant un `SetWindowPos`, par exemple).
fn with_widget(f: impl FnOnce(&mut Widget)) {
    WIDGET.with(|cell| {
        if let Ok(mut slot) = cell.try_borrow_mut() {
            if let Some(widget) = slot.as_mut() {
                f(widget);
            }
        }
    });
}

/// Message envoyé par Windows quand l'explorateur redémarre.
fn taskbar_created() -> u32 {
    static MESSAGE: OnceLock<u32> = OnceLock::new();
    *MESSAGE.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}

/// Reçoit les messages de Windows pour notre fenêtre (souris, minuteur…).
unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        // Un clic ne doit pas activer la fenêtre (et voler le focus).
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => {
            // Abscisse de la souris : les 16 bits bas de `lparam`, signés.
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            with_widget(|widget| {
                if !widget.tracking_mouse {
                    // Demande à Windows de nous prévenir quand la souris sort.
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    widget.tracking_mouse = TrackMouseEvent(&mut track).is_ok();
                }
                let hovered = widget.frame.as_ref().and_then(|f| f.chip_at(x));
                if hovered != widget.motion.hovered() {
                    widget.motion.set_hovered(hovered, Instant::now());
                    animate(widget);
                    hover_peek(widget, hovered);
                }
            });
            return LRESULT(0);
        }
        WM_MOUSELEAVE => {
            with_widget(|widget| {
                widget.tracking_mouse = false;
                if widget.motion.hovered().is_some() {
                    widget.motion.set_hovered(None, Instant::now());
                    animate(widget);
                }
                crate::peek::leave();
            });
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            if let Some(app) = APP.get() {
                // Un clic sur une pastille ouvre la fiche de cet appareil
                // (celui que montre la pop-up de survol), sinon l'accueil.
                let hovered = crate::peek::current();
                crate::peek::dismiss(app);
                match hovered {
                    Some(id) => crate::window::open_device(app, &id),
                    None => crate::window::open_settings(app),
                }
            }
            return LRESULT(0);
        }
        WM_TIMER if wparam.0 == ANIM_TIMER_ID => {
            with_widget(animate);
            return LRESULT(0);
        }
        WM_TIMER if wparam.0 == FAST_TIMER_ID => {
            with_widget(|widget| {
                recheck_hidden(widget);
                widget.fast_ticks_left = widget.fast_ticks_left.saturating_sub(1);
                if widget.fast_ticks_left == 0 {
                    let _ = KillTimer(Some(hwnd), FAST_TIMER_ID);
                }
            });
            return LRESULT(0);
        }
        WM_TIMER => {
            with_widget(|widget| {
                let was_hidden = widget.hidden_by_system;
                let hide_now = recheck_hidden(widget);
                widget.ticks = widget.ticks.wrapping_add(1);
                // Micro coupé ou rétabli ailleurs (Windows, Discord, bouton
                // du casque) : le badge suit, à la seconde près.
                if !hide_now && has_headset(&widget.items) {
                    let muted = crate::mic::all_muted();
                    if muted != widget.mic_muted {
                        widget.mic_muted = muted;
                        mark_mic(&mut widget.items, muted);
                        let items = widget.items.clone();
                        widget.motion.sync(&items, Instant::now());
                        redraw(widget);
                    }
                }
                let visible = !hide_now && widget.frame.is_some() && !widget.items.is_empty();
                // Si on vient d'être redessiné, on est déjà devant. Une
                // fenêtre enfant ne gêne personne en se remettant au premier
                // rang de la barre : on le fait à chaque tic.
                let due = widget.child || widget.ticks % KEEP_ON_TOP_EVERY == 0;
                if visible && !was_hidden && due {
                    keep_on_top(widget);
                }
            });
            return LRESULT(0);
        }
        // Thème, échelle, résolution ou barre des tâches qui change : on
        // recalcule tout.
        WM_SETTINGCHANGE | WM_DISPLAYCHANGE | WM_DPICHANGED => with_widget(redraw),
        // Nouvelle couleur d'accent, ou fond d'écran analysé.
        WM_DWMCOLORIZATIONCOLORCHANGED => with_widget(redraw),
        colors::WM_COLORS_CHANGED => {
            with_widget(redraw);
            return LRESULT(0);
        }
        // La météo est apparue, a bougé ou changé de largeur.
        WM_OBSTACLE_CHANGED => {
            with_widget(redraw);
            return LRESULT(0);
        }
        m if m == taskbar_created() => with_widget(redraw),
        // Notre fenêtre est détruite. Si ce n'est pas nous (widget coupé),
        // c'est l'explorateur qui a redémarré en emportant la barre : on
        // recrée la fenêtre dès que possible. Le minuteur s'arrête seul si
        // le widget n'existe plus.
        WM_NCDESTROY => start_rebuild(),
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}
