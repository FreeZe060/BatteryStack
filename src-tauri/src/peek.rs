//! La pop-up de survol du widget : on laisse la souris un instant sur une
//! pastille, et une petite carte en verre apparaît juste au-dessus avec
//! l'essentiel de l'appareil (batterie, temps restant, courbe des dernières
//! heures) et, pour un casque, le micro : le couper en entier ou seulement
//! pour certaines applis.
//!
//! ## Rester léger
//!
//! - rien n'est créé tant qu'on ne survole pas : la WebView naît au premier
//!   survol, après un court délai (`OPEN_DELAY`), pour qu'un simple passage
//!   de la souris n'ouvre rien ;
//! - en quittant, la carte se cache mais reste en mémoire `KEEP_ALIVE`
//!   secondes : passer d'une pastille à l'autre ou revenir aussitôt est
//!   instantané. Ensuite, elle est détruite : au repos, plus de WebView ;
//! - un seul petit thread surveille la souris, et seulement pendant que la
//!   carte existe (une lecture de position toutes les 100 ms).
//!
//! La carte ne prend jamais le focus (`focusable(false)`) : elle ne sort
//! pas d'un jeu ni d'un champ de texte, mais ses boutons restent cliquables.

use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::window::{Effect, EffectsBuilder};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl};

/// Label de la fenêtre (doit correspondre à `capabilities/peek.json` et à
/// `src/main.tsx`).
pub const PEEK_WINDOW: &str = "peek";
/// Envoyé à la carte quand on passe à une autre pastille.
pub const PEEK_EVENT: &str = "peek-device";
/// Envoyé à la carte quand elle se cache (elle arrête alors de lire le micro).
pub const HIDDEN_EVENT: &str = "peek-hidden";

/// Largeur de la carte, en pixels logiques.
const WIDTH: f64 = 300.0;
/// Hauteur de départ ; le front donne ensuite la vraie (`fit`).
const START_HEIGHT: f64 = 170.0;
/// Écart entre la carte et la barre des tâches / le bord de l'écran.
const MARGIN: f64 = 8.0;
/// Survol nécessaire avant d'ouvrir.
const OPEN_DELAY: Duration = Duration::from_millis(350);
/// Souris partie (ni sur la pastille ni sur la carte) depuis ce délai : on cache.
const CLOSE_DELAY: Duration = Duration::from_millis(300);
/// Carte cachée gardée en mémoire pour rouvrir sans attendre.
const KEEP_ALIVE: Duration = Duration::from_secs(30);
/// Rythme de surveillance de la souris pendant que la carte existe.
const WATCH_EVERY: Duration = Duration::from_millis(100);

/// Rectangle à l'écran, en pixels physiques.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

#[derive(Default)]
struct Peek {
    /// Pastille survolée en ce moment (identifiant de l'appareil, place).
    target: Option<(String, Rect)>,
    /// Change à chaque nouveau survol : une ouverture différée qui voit
    /// un autre numéro sait qu'elle n'est plus d'actualité.
    generation: u64,
    /// Ce que la carte montre, si elle est visible.
    shown: Option<(String, Rect)>,
    /// Hauteur demandée par le front, en pixels logiques.
    height: Option<f64>,
    /// Le thread de surveillance tourne.
    watching: bool,
}

static STATE: Mutex<Peek> = Mutex::new(Peek {
    target: None,
    generation: 0,
    shown: None,
    height: None,
    watching: false,
});

fn state() -> std::sync::MutexGuard<'static, Peek> {
    // Un thread qui a paniqué en tenant le verrou ne doit pas bloquer le
    // widget : on reprend l'état tel quel.
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// La souris arrive sur la pastille `id`, placée en `chip`. Appelé par le
/// widget, sur le thread principal : on ne crée jamais la fenêtre ici (ça
/// bloquerait l'appli, voir `summary.rs`), on passe par un autre thread.
pub fn hover(app: &AppHandle, id: String, chip: Rect) {
    let mut s = state();
    if s.target.as_ref().is_some_and(|(t, _)| *t == id) {
        return;
    }
    s.generation += 1;
    s.target = Some((id.clone(), chip));
    let generation = s.generation;
    // Carte déjà ouverte : on passe tout de suite à l'autre appareil.
    let delay = if s.shown.is_some() {
        Duration::ZERO
    } else {
        OPEN_DELAY
    };
    drop(s);
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(delay);
        let still_here = {
            let s = state();
            s.generation == generation && s.target.is_some()
        };
        if still_here {
            show(&app, id, chip);
        }
    });
}

/// La souris a quitté la pastille. La carte reste ouverte si la souris
/// monte dessus ; sinon le thread de surveillance la cache.
pub fn leave() {
    state().target = None;
}

/// Ferme la carte tout de suite (clic sur le widget, appareil disparu).
pub fn dismiss(app: &AppHandle) {
    let was_shown = {
        let mut s = state();
        s.target = None;
        s.generation += 1;
        s.shown.take().is_some()
    };
    if was_shown {
        if let Some(window) = app.get_webview_window(PEEK_WINDOW) {
            let _ = window.hide();
            let _ = window.emit(HIDDEN_EVENT, ());
        }
    }
}

/// Appareil montré par la carte (lu par le front au chargement).
pub fn current() -> Option<String> {
    state().shown.as_ref().map(|(id, _)| id.clone())
}

/// Le front a mesuré son contenu : on ajuste la hauteur, en gardant le
/// bas de la carte collé au-dessus de la barre des tâches.
pub fn fit(app: &AppHandle, height: f64) {
    let shown = {
        let mut s = state();
        s.height = Some(height.clamp(80.0, 640.0));
        s.shown.clone()
    };
    if let (Some((_, chip)), Some(window)) = (shown, app.get_webview_window(PEEK_WINDOW)) {
        place(app, &window, chip);
    }
}

fn show(app: &AppHandle, id: String, chip: Rect) {
    let window = match app.get_webview_window(PEEK_WINDOW) {
        Some(window) => window,
        None => match build(app) {
            Some(window) => window,
            None => return,
        },
    };
    state().shown = Some((id.clone(), chip));
    let _ = window.emit(PEEK_EVENT, &id);
    place(app, &window, chip);
    let _ = window.show();
    start_watching(app);
}

fn build(app: &AppHandle) -> Option<tauri::WebviewWindow> {
    // Hauteur inconnue tant que le front n'a rien mesuré.
    state().height = None;
    let mut builder =
        tauri::WebviewWindowBuilder::new(app, PEEK_WINDOW, WebviewUrl::App("index.html".into()))
            .title("BatteryStack")
            .inner_size(WIDTH, START_HEIGHT)
            .resizable(false)
            .decorations(false)
            .skip_taskbar(true)
            .always_on_top(true)
            .shadow(true)
            // Ne vole jamais le focus : le jeu ou le texte en cours reste actif.
            .focused(false)
            .focusable(false)
            .visible(false);
    if crate::window::supports_mica() {
        builder = builder
            .transparent(true)
            .effects(EffectsBuilder::new().effect(Effect::Acrylic).build())
            .initialization_script("window.__BATTERYSTACK_MICA__ = true;");
    }
    builder.build().ok()
}

/// Place la carte au-dessus de la pastille, centrée sur elle, sans
/// déborder de l'écran.
fn place(app: &AppHandle, window: &tauri::WebviewWindow, chip: Rect) {
    let cx = (chip.left + chip.right) / 2;
    let Some(monitor) = app
        .monitor_from_point(cx as f64, chip.top as f64)
        .ok()
        .flatten()
    else {
        return;
    };
    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    let height = state().height.unwrap_or(START_HEIGHT);
    let (w, h) = ((WIDTH * scale) as i32, (height * scale) as i32);
    let margin = (MARGIN * scale) as i32;
    let area_left = area.position.x;
    let area_right = area_left + area.size.width as i32;
    let area_bottom = area.position.y + area.size.height as i32;
    let (x, y) = popup_origin(
        cx,
        chip.top,
        w,
        h,
        margin,
        (area_left, area_right, area_bottom),
    );
    let _ = window.set_size(PhysicalSize::new(w as u32, h as u32));
    let _ = window.set_position(PhysicalPosition::new(x, y));
}

/// Coin haut gauche de la carte : centrée sur `center_x`, au-dessus de
/// `bar_top` (haut de la pastille) ou du bas de la zone de travail, et
/// toujours dans l'écran. `area` : (gauche, droite, bas) de la zone de travail.
pub fn popup_origin(
    center_x: i32,
    bar_top: i32,
    width: i32,
    height: i32,
    margin: i32,
    area: (i32, i32, i32),
) -> (i32, i32) {
    let (left, right, bottom) = area;
    let x =
        (center_x - width / 2).clamp(left + margin, (right - width - margin).max(left + margin));
    // Barre en bas : la zone de travail s'arrête juste au-dessus. Si la
    // pastille est plus haut (barre ailleurs), on se colle à elle.
    let y = bottom.min(bar_top) - height - margin;
    (x, y)
}

fn start_watching(app: &AppHandle) {
    {
        let mut s = state();
        if s.watching {
            return;
        }
        s.watching = true;
    }
    let app = app.clone();
    std::thread::spawn(move || watch(app));
}

/// Cache la carte quand la souris n'est plus ni sur la pastille ni sur
/// elle, puis la détruit après `KEEP_ALIVE` sans resservir.
fn watch(app: AppHandle) {
    let mut away_since: Option<Instant> = None;
    let mut hidden_since: Option<Instant> = None;
    loop {
        std::thread::sleep(WATCH_EVERY);
        let Some(window) = app.get_webview_window(PEEK_WINDOW) else {
            state().watching = false;
            return;
        };
        let (shown, target) = {
            let s = state();
            (s.shown.clone(), s.target.clone())
        };
        if shown.is_none() {
            away_since = None;
            let since = *hidden_since.get_or_insert_with(Instant::now);
            if since.elapsed() >= KEEP_ALIVE {
                // Rouverte entre-temps ? On la garde. Les appels à la
                // fenêtre se font toujours verrou relâché : le thread
                // principal peut en avoir besoin au même moment.
                let destroy = {
                    let mut s = state();
                    let idle = s.shown.is_none();
                    if idle {
                        s.watching = false;
                        s.height = None;
                    }
                    idle
                };
                if destroy {
                    let _ = window.destroy();
                    return;
                }
            }
            continue;
        }
        hidden_since = None;

        let Ok(cursor) = app.cursor_position() else {
            continue;
        };
        let (x, y) = (cursor.x as i32, cursor.y as i32);
        let on_card = match (window.outer_position(), window.outer_size()) {
            (Ok(p), Ok(size)) => Rect {
                left: p.x,
                top: p.y,
                right: p.x + size.width as i32,
                bottom: p.y + size.height as i32,
            }
            .contains(x, y),
            _ => false,
        };
        let on_chip = target.is_some_and(|(_, chip)| chip.contains(x, y));
        if on_card || on_chip {
            away_since = None;
            continue;
        }
        let since = *away_since.get_or_insert_with(Instant::now);
        if since.elapsed() >= CLOSE_DELAY {
            away_since = None;
            let hide = {
                let mut s = state();
                let gone = s.target.is_none();
                if gone {
                    s.shown = None;
                }
                gone
            };
            if hide {
                let _ = window.hide();
                let _ = window.emit(HIDDEN_EVENT, ());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: (i32, i32, i32) = (0, 1920, 1032);

    #[test]
    fn la_carte_est_centree_au_dessus_de_la_pastille() {
        let (x, y) = popup_origin(1500, 1040, 300, 200, 8, AREA);
        assert_eq!(x, 1350);
        assert_eq!(y, 1032 - 200 - 8);
    }

    #[test]
    fn la_carte_ne_deborde_pas_a_droite() {
        let (x, _) = popup_origin(1910, 1040, 300, 200, 8, AREA);
        assert_eq!(x, 1920 - 300 - 8);
    }

    #[test]
    fn la_carte_ne_deborde_pas_a_gauche() {
        let (x, _) = popup_origin(20, 1040, 300, 200, 8, AREA);
        assert_eq!(x, 8);
    }

    #[test]
    fn rectangle_bornes() {
        let r = Rect {
            left: 10,
            top: 10,
            right: 20,
            bottom: 20,
        };
        assert!(r.contains(10, 19));
        assert!(!r.contains(20, 15));
    }
}
