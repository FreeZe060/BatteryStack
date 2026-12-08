//! Le widget de la barre des tâches : une rangée de pastilles « verre »
//! (pictogramme, pourcentage, éclair s'il charge, jauge), posée à gauche de la zone de
//! notification, comme le widget météo de Windows 11. Un appareil déconnecté
//! garde sa pastille : pictogramme estompé et logo rouge, sans pourcentage.
//!
//! Il est optionnel (réglage « Widget dans la barre des tâches »). Quand il
//! est actif, les icônes par appareil du tray sont masquées : seule l'icône
//! BatteryStack reste, pour le menu clic droit.
//!
//! - `render.rs` : mise en page et dessin, testés sans Windows ;
//! - `anim.rs`   : les animations (survol, chiffres, charge), testées
//!   sans Windows elles aussi ;
//! - `theme.rs`  : les couleurs de chaque thème (classique, accent, néon,
//!   mono, fond d'écran), testées sans Windows ;
//! - `colors.rs` : lit l'accent et la couleur du fond d'écran de Windows ;
//! - `obstacle.rs` : repère la météo de Windows 11 pour ne pas la couvrir ;
//! - `win32.rs`  : la fenêtre native (pas de WebView : quelques centaines
//!   de Ko de mémoire, aucun CPU tant que rien ne change). Au survol d'une
//!   pastille, elle demande à `peek.rs` d'ouvrir la pop-up de l'appareil ;
//!   un casque dont le micro est coupé porte un petit badge rouge (`mic.rs`).

#[cfg_attr(not(windows), allow(dead_code))]
pub mod anim;
#[cfg(windows)]
mod colors;
#[cfg(windows)]
mod obstacle;
pub mod render;
pub mod theme;
#[cfg(windows)]
mod win32;

use crate::known::Slot;
use crate::settings::Settings;
use tauri::AppHandle;

/// À appeler une fois au démarrage.
pub fn init(app: &AppHandle) {
    #[cfg(windows)]
    win32::init(app);
    #[cfg(not(windows))]
    let _ = app;
}

/// Les pastilles du widget : une par place (voir `KnownDevices::slots`),
/// sauf les appareils masqués dans les réglages. Un appareil déconnecté
/// garde sa place, sans pourcentage ni charge.
/// Chaque pastille vient avec l'identifiant de son appareil.
pub fn items(slots: &[Slot], settings: &Settings) -> Vec<(String, render::Item)> {
    slots
        .iter()
        .filter(|s| !settings.is_hidden(s.id()))
        .map(|slot| {
            let item = match slot {
                Slot::Connected(d) => render::Item {
                    kind: d.kind,
                    percent: d.percent,
                    charging: d.is_charging(),
                    connected: true,
                    // Rempli par `win32.rs`, qui lit l'état du micro.
                    mic_muted: false,
                },
                Slot::Offline(k) => render::Item {
                    kind: k.kind,
                    percent: k.percent,
                    charging: false,
                    connected: false,
                    mic_muted: false,
                },
            };
            (slot.id().to_string(), item)
        })
        .collect()
}

/// Met à jour le widget avec ses pastilles (voir `items`). Peut être appelé
/// depuis n'importe quel thread : le travail est confié au thread principal,
/// le seul qui ait le droit de toucher aux fenêtres.
pub fn update(app: &AppHandle, items: Vec<(String, render::Item)>, settings: &Settings) {
    let enabled = settings.taskbar_widget;
    // Identifiants dans le même ordre, pour la pop-up de survol.
    let (ids, items): (Vec<String>, Vec<render::Item>) = items.into_iter().unzip();
    let threshold = settings.low_battery_threshold;
    let theme = settings.widget_theme;
    // `move` : la fermeture emporte `items` avec elle vers l'autre thread.
    let _ = app.run_on_main_thread(move || {
        #[cfg(windows)]
        win32::apply(enabled, items, ids, threshold, theme);
        #[cfg(not(windows))]
        let _ = (enabled, items, ids, threshold, theme);
    });
}

/// Relit tout de suite l'état du micro (après un clic dans la pop-up),
/// sans attendre la vérification de chaque seconde.
pub fn refresh_mic(app: &AppHandle) {
    let _ = app.run_on_main_thread(|| {
        #[cfg(windows)]
        win32::refresh_mic();
    });
}

/// Couleurs de chaque thème telles que le widget les dessinerait en ce
/// moment (barre claire ou sombre, accent et fond d'écran actuels), pour
/// les aperçus de la fenêtre de réglages. Attend la lecture du fond
/// d'écran : à appeler hors du thread principal.
pub fn previews() -> Previews {
    let light = crate::taskbar::current_style().light_taskbar;
    #[cfg(windows)]
    let system = colors::current_blocking(light, std::time::Duration::from_secs(2));
    #[cfg(not(windows))]
    let system = theme::SystemColors::default();
    let preview = |t| Preview::from(&theme::palette(t, light, system));
    Previews {
        light,
        classic: preview(theme::WidgetTheme::Classic),
        accent: preview(theme::WidgetTheme::Accent),
        neon: preview(theme::WidgetTheme::Neon),
        mono: preview(theme::WidgetTheme::Mono),
        wallpaper: preview(theme::WidgetTheme::Wallpaper),
        has_accent: system.accent.is_some(),
        has_wallpaper: system.wallpaper.is_some(),
    }
}

/// Aperçus envoyés à la fenêtre de réglages (couleurs en « #rrggbb »).
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Previews {
    /// Barre des tâches claire.
    pub light: bool,
    pub classic: Preview,
    pub accent: Preview,
    pub neon: Preview,
    pub mono: Preview,
    pub wallpaper: Preview,
    /// L'accent / le fond d'écran ont pu être lus (sinon ces thèmes
    /// ressemblent au classique).
    pub has_accent: bool,
    pub has_wallpaper: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub text: String,
    /// `None` : le pictogramme prend la couleur du niveau.
    pub picto: Option<String>,
    pub good: String,
    pub warning: String,
    pub critical: String,
    pub bolt: String,
    /// `None` : la piste prend la couleur du niveau.
    pub track: Option<String>,
    pub track_alpha: f32,
    pub glow: f32,
    pub tinted_text: bool,
}

impl From<&theme::Palette> for Preview {
    fn from(p: &theme::Palette) -> Self {
        Preview {
            text: theme::hex(p.text),
            picto: p.picto.map(theme::hex),
            good: theme::hex(p.good),
            warning: theme::hex(p.warning),
            critical: theme::hex(p.critical),
            bolt: theme::hex(p.bolt),
            track: p.track.0.map(theme::hex),
            track_alpha: p.track.1,
            glow: p.glow,
            tinted_text: p.tinted_text,
        }
    }
}

/// Abscisse du bord gauche du widget, en pixels écran.
///
/// On se colle à gauche de `anchor` (le début de la zone de notification),
/// avec `margin` d'espace. Si la météo de Windows (`obstacle`, bords gauche
/// et droit) se trouve sur ce trajet, on se décale à sa gauche.
pub fn place_x(anchor: i32, width: i32, margin: i32, obstacle: Option<(i32, i32)>) -> i32 {
    let x = anchor - width - margin;
    match obstacle {
        // Chevauchement (marge comprise) : on repart du bord gauche de la météo.
        Some((left, right)) if right + margin > x && left < anchor => left - width - margin,
        _ => x,
    }
}

/// La fenêtre `window` couvre-t-elle tout l'écran `monitor` ? Rectangles
/// en `(gauche, haut, droite, bas)`, pixels écran.
///
/// C'est le signe d'un jeu ou d'une vidéo en plein écran. Une fenêtre
/// simplement agrandie s'arrête au-dessus de la barre des tâches : elle ne
/// couvre pas l'écran entier. On tolère un débordement (certains jeux
/// dépassent de quelques pixels), mais pas un manque.
pub fn covers_monitor(window: (i32, i32, i32, i32), monitor: (i32, i32, i32, i32)) -> bool {
    let (wl, wt, wr, wb) = window;
    let (ml, mt, mr, mb) = monitor;
    mr > ml && mb > mt && wl <= ml && wt <= mt && wr >= mr && wb >= mb
}

/// Ne retient une nouvelle valeur qu'après `needed` lectures identiques
/// d'affilée. Sert à ignorer les valeurs passagères (une position fausse
/// pendant qu'un menu de Windows s'ouvre, par exemple).
pub struct Debounce<T> {
    current: T,
    candidate: T,
    streak: u32,
    needed: u32,
}

impl<T: Copy + PartialEq> Debounce<T> {
    pub fn new(initial: T, needed: u32) -> Self {
        Debounce {
            current: initial,
            candidate: initial,
            streak: 0,
            needed: needed.max(1),
        }
    }

    /// Valeur retenue.
    pub fn get(&self) -> T {
        self.current
    }

    /// Ajoute une lecture. Renvoie `true` si la valeur retenue a changé.
    pub fn push(&mut self, reading: T) -> bool {
        if reading == self.current {
            self.streak = 0;
            return false;
        }
        if reading == self.candidate && self.streak > 0 {
            self.streak += 1;
        } else {
            self.candidate = reading;
            self.streak = 1;
        }
        if self.streak >= self.needed {
            self.current = reading;
            self.streak = 0;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::{covers_monitor, place_x, Debounce};

    #[test]
    fn une_lecture_isolee_est_ignoree() {
        let mut d = Debounce::new(Some((850, 995)), 2);
        assert!(!d.push(None));
        assert!(!d.push(Some((850, 995))));
        assert_eq!(d.get(), Some((850, 995)));
    }

    #[test]
    fn deux_lectures_identiques_sont_retenues() {
        let mut d = Debounce::new(Some((850, 995)), 2);
        assert!(!d.push(Some((840, 995))));
        assert!(d.push(Some((840, 995))));
        assert_eq!(d.get(), Some((840, 995)));
    }

    #[test]
    fn des_lectures_qui_alternent_ne_changent_rien() {
        let mut d = Debounce::new(Some((850, 995)), 2);
        for _ in 0..5 {
            assert!(!d.push(None));
            assert!(!d.push(Some((0, 10))));
        }
        assert_eq!(d.get(), Some((850, 995)));
    }

    const ECRAN: (i32, i32, i32, i32) = (0, 0, 1920, 1080);

    #[test]
    fn jeu_plein_ecran_couvre_l_ecran() {
        assert!(covers_monitor((0, 0, 1920, 1080), ECRAN));
    }

    #[test]
    fn fenetre_qui_deborde_un_peu_compte_aussi() {
        assert!(covers_monitor((-8, -8, 1928, 1088), ECRAN));
    }

    #[test]
    fn fenetre_agrandie_laisse_la_barre_des_taches() {
        // Agrandie : s'arrête au-dessus de la barre des tâches (48 px).
        assert!(!covers_monitor((-8, -8, 1928, 1040), ECRAN));
    }

    #[test]
    fn plein_ecran_sur_un_autre_ecran_ne_compte_pas() {
        assert!(!covers_monitor((1920, 0, 3840, 1080), ECRAN));
    }

    #[test]
    fn ecran_vide_ignore() {
        assert!(!covers_monitor((0, 0, 10, 10), (0, 0, 0, 0)));
    }

    #[test]
    fn sans_meteo_colle_a_la_zone_de_notification() {
        assert_eq!(place_x(1000, 200, 8, None), 792);
    }

    #[test]
    fn meteo_collee_a_la_zone_de_notification_on_passe_a_gauche() {
        // Barre alignée à gauche : météo juste avant le « ^ ».
        assert_eq!(place_x(1000, 200, 8, Some((850, 995))), 642);
    }

    #[test]
    fn meteo_a_l_autre_bout_de_la_barre_ignoree() {
        // Barre centrée : météo tout à gauche, aucun conflit.
        assert_eq!(place_x(1000, 200, 8, Some((0, 150))), 792);
    }

    #[test]
    fn meteo_juste_a_cote_mais_sans_contact_ignoree() {
        assert_eq!(place_x(1000, 200, 8, Some((600, 784))), 792);
    }
}
