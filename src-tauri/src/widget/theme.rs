//! Thèmes du widget : les couleurs de chaque pastille, sans rien de propre
//! à Windows (testé sous Linux).
//!
//! - **Classique** : le style de la barre des tâches de Windows 11, jauge
//!   verte, jaune ou rouge selon le niveau (le rendu d'avant les thèmes) ;
//! - **Accent Windows** : la jauge, l'éclair et le survol prennent la
//!   couleur d'accent choisie dans Paramètres > Personnalisation > Couleurs ;
//! - **Néon** : couleurs vives qui « brillent » (halo autour du chiffre, du
//!   pictogramme et de la jauge), cyan → ambre → rose selon le niveau ;
//! - **Mono** : tout dans la couleur du texte, comme les icônes système ;
//! - **Fond d'écran** : comme « Accent Windows », avec la couleur dominante
//!   du fond d'écran (voir `dominant_color`).
//!
//! Quel que soit le thème, une batterie sous le seuil passe dans la couleur
//! d'alerte : c'est une information, pas une décoration.

use crate::icon;
use serde::{Deserialize, Serialize};

pub type Rgb = [u8; 3];

/// Thème choisi dans les réglages. En JSON : `"classic"`, `"accent"`,
/// `"neon"`, `"mono"` ou `"wallpaper"`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WidgetTheme {
    #[default]
    Classic,
    Accent,
    Neon,
    Mono,
    Wallpaper,
}

/// Couleurs venues de Windows, lues à part (voir `colors.rs`) : `None`
/// si on ne les connaît pas (encore).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SystemColors {
    /// Couleur d'accent, déjà dans la nuance que Windows utilise pour ce
    /// thème (plus claire sur barre sombre, plus foncée sur barre claire).
    pub accent: Option<Rgb>,
    /// Couleur dominante du fond d'écran.
    pub wallpaper: Option<Rgb>,
}

/// Tout ce qu'il faut pour dessiner une pastille dans un thème.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    /// Texte du pourcentage (au-dessus du seuil).
    pub text: Rgb,
    /// Pictogramme. `None` : couleur du niveau (néon).
    pub picto: Option<Rgb>,
    /// Remplissage de la jauge selon le niveau.
    pub good: Rgb,
    pub warning: Rgb,
    pub critical: Rgb,
    /// Éclair de charge.
    pub bolt: Rgb,
    /// « Charge haute » : jauge et éclair d'un appareil qui charge au-delà
    /// de `icon::FULL_CHARGE_PERCENT` (mieux vaut débrancher).
    pub full: Rgb,
    /// Logo « débranché » d'un appareil déconnecté.
    pub offline: Rgb,
    /// Fond au survol (couleur, opacité). Couleur `None` : celle du niveau.
    pub hover: (Option<Rgb>, f32),
    /// Liseré au survol : couleur (`None` : celle du niveau), opacité en
    /// haut puis sur le reste du contour.
    pub border: Option<Rgb>,
    pub border_top: f32,
    pub border_rest: f32,
    /// Piste de la jauge (la partie vide) : couleur (`None` : celle du
    /// niveau) et opacité.
    pub track: (Option<Rgb>, f32),
    /// Intensité du halo lumineux (néon) ; 0 : aucun.
    pub glow: f32,
    /// Le pourcentage prend la couleur du niveau (néon).
    pub tinted_text: bool,
}

impl Palette {
    /// Couleur de la jauge pour ce niveau.
    pub fn level(&self, percent: u8, low_threshold: u8) -> Rgb {
        if percent <= low_threshold {
            self.critical
        } else if percent <= 50 {
            self.warning
        } else {
            self.good
        }
    }

    /// Couleur du pourcentage : celle du texte, sauf sous le seuil (ou en
    /// néon, où tout prend la couleur du niveau).
    pub fn text_for(&self, percent: u8, low_threshold: u8) -> Rgb {
        if self.tinted_text || percent <= low_threshold {
            self.level(percent, low_threshold)
        } else {
            self.text
        }
    }
}

/// Fond approximatif de la barre des tâches de Windows 11, pour vérifier
/// qu'une couleur reste lisible dessus.
const TASKBAR_DARK: Rgb = [32, 32, 32];
const TASKBAR_LIGHT: Rgb = [238, 238, 238];

/// Contraste minimal d'une couleur de jauge ou d'éclair sur la barre : 3:1,
/// le minimum WCAG pour les éléments graphiques.
const MIN_CONTRAST: f32 = 3.0;

/// Palette du thème `theme` sur une barre claire ou sombre.
pub fn palette(theme: WidgetTheme, light: bool, system: SystemColors) -> Palette {
    match theme {
        WidgetTheme::Classic => classic(light),
        WidgetTheme::Accent => match system.accent {
            Some(accent) => tinted(light, accent),
            None => classic(light),
        },
        // Fond d'écran pas encore lu (ou illisible) : l'accent, puis le classique.
        WidgetTheme::Wallpaper => match system.wallpaper.or(system.accent) {
            Some(color) => tinted(light, color),
            None => classic(light),
        },
        WidgetTheme::Neon => neon(light),
        WidgetTheme::Mono => mono(light),
    }
}

/// Le rendu d'origine : jetons Fluent de Windows 11 et couleurs du tray.
fn classic(light: bool) -> Palette {
    let fg = icon::foreground(light);
    let base = Palette {
        text: fg,
        picto: Some(fg),
        good: icon::level_rgb(100, 0, light),
        warning: icon::level_rgb(50, 0, light),
        critical: icon::critical_rgb(light),
        bolt: icon::good_rgb(light),
        full: icon::full_charge_rgb(light),
        offline: if light { [196, 43, 28] } else { [255, 92, 92] },
        hover: (Some([255, 255, 255]), 0.06),
        border: Some([255, 255, 255]),
        border_top: 0.09,
        border_rest: 0.04,
        track: (Some(fg), 0.20),
        glow: 0.0,
        tinted_text: false,
    };
    if light {
        Palette {
            hover: (Some([255, 255, 255]), 0.70),
            border: Some([0, 0, 0]),
            border_top: 0.04,
            border_rest: 0.08,
            track: (Some(fg), 0.15),
            ..base
        }
    } else {
        base
    }
}

/// Accent Windows ou fond d'écran : une seule couleur pour la jauge (sauf
/// sous le seuil), l'éclair, et un survol teinté de cette couleur.
fn tinted(light: bool, color: Rgb) -> Palette {
    let c = readable(color, light);
    // Entre 21 et 50 %, une version plus douce de la couleur : on garde
    // l'idée « ça baisse » sans casser l'harmonie.
    let soft = mix(c, if light { [255, 255, 255] } else { TASKBAR_DARK }, 0.35);
    let classic = classic(light);
    Palette {
        good: c,
        warning: readable(soft, light),
        bolt: c,
        hover: (Some(c), if light { 0.16 } else { 0.14 }),
        border: Some(c),
        border_top: if light { 0.30 } else { 0.45 },
        border_rest: if light { 0.22 } else { 0.18 },
        track: (Some(c), if light { 0.22 } else { 0.25 }),
        ..classic
    }
}

/// Néon : couleurs saturées et halo. Sur barre claire, des teintes plus
/// profondes et un halo discret, sinon tout serait délavé.
fn neon(light: bool) -> Palette {
    let (good, warning, critical, bolt, full) = if light {
        (
            [0, 128, 168],
            [176, 92, 0],
            [204, 0, 102],
            [0, 140, 60],
            [214, 72, 0],
        )
    } else {
        (
            [0, 234, 255],
            [255, 190, 30],
            [255, 60, 150],
            [80, 255, 120],
            [255, 112, 32],
        )
    };
    Palette {
        text: good,
        picto: None,
        good,
        warning,
        critical,
        bolt,
        full,
        offline: critical,
        hover: (None, if light { 0.12 } else { 0.10 }),
        border: None,
        border_top: if light { 0.45 } else { 0.60 },
        border_rest: if light { 0.30 } else { 0.35 },
        track: (None, if light { 0.16 } else { 0.18 }),
        glow: if light { 0.30 } else { 0.65 },
        tinted_text: true,
    }
}

/// Mono : la couleur du texte partout. Seule l'alerte garde sa couleur.
fn mono(light: bool) -> Palette {
    let fg = icon::foreground(light);
    let classic = classic(light);
    Palette {
        good: fg,
        warning: fg,
        bolt: fg,
        track: (Some(fg), if light { 0.14 } else { 0.18 }),
        ..classic
    }
}

// ---------------------------------------------------------------------------
// Couleurs
// ---------------------------------------------------------------------------

/// Mélange `a` et `b` : `t` = 0 donne `a`, 1 donne `b`.
pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    [0, 1, 2].map(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8)
}

/// Luminance relative (WCAG), de 0 (noir) à 1 (blanc).
fn luminance(c: Rgb) -> f32 {
    let lin = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.040_45 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
}

/// Rapport de contraste WCAG entre deux couleurs (1 à 21).
pub fn contrast(a: Rgb, b: Rgb) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// Éclaircit (barre sombre) ou fonce (barre claire) `c` juste assez pour
/// qu'il se voie sur la barre des tâches. Une couleur déjà lisible ne
/// bouge pas : un accent bleu nuit sur barre sombre devient bleu ciel, un
/// jaune sur barre claire devient moutarde.
pub fn readable(c: Rgb, light: bool) -> Rgb {
    let (bg, toward) = if light {
        (TASKBAR_LIGHT, [0, 0, 0])
    } else {
        (TASKBAR_DARK, [255, 255, 255])
    };
    (0..=20)
        .map(|step| mix(c, toward, step as f32 * 0.05))
        .find(|&candidate| contrast(candidate, bg) >= MIN_CONTRAST)
        .unwrap_or(toward)
}

/// Teinte (0 à 360°), saturation et luminosité (0 à 1) d'une couleur.
fn hsl(c: Rgb) -> (f32, f32, f32) {
    let [r, g, b] = c.map(|v| v as f32 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let l = (max + min) / 2.0;
    let d = max - min;
    if d < 1e-6 {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, s, l)
}

/// Nombre de familles de teintes pour `dominant_color` (30° chacune).
const HUE_BINS: usize = 12;

/// Couleur dominante d'une image (des pixels pris sur une vignette).
///
/// Une simple moyenne donne presque toujours un gris-brun sans intérêt. On
/// range plutôt les pixels colorés par famille de teinte (rouges, oranges,
/// jaunes…), en comptant davantage les plus saturés, et on garde la
/// moyenne de la famille la plus présente : sur un coucher de soleil, on
/// obtient l'orange, pas le marron. Si l'image est presque sans couleur
/// (noir et blanc, gris), on renvoie sa moyenne : le widget sera gris.
pub fn dominant_color(pixels: &[Rgb]) -> Option<Rgb> {
    if pixels.is_empty() {
        return None;
    }
    let mut weight = [0.0f32; HUE_BINS];
    let mut sums = [[0.0f32; 3]; HUE_BINS];
    let mut all = [0.0f32; 3];
    for &px in pixels {
        for c in 0..3 {
            all[c] += px[c] as f32;
        }
        let (h, s, l) = hsl(px);
        // Les pixels presque noirs ou presque blancs n'ont pas de vraie teinte.
        if s < 0.2 || !(0.12..=0.9).contains(&l) {
            continue;
        }
        let bin = (h / 360.0 * HUE_BINS as f32) as usize % HUE_BINS;
        // Pondération : saturation, et luminosité moyenne préférée.
        let w = s * (1.0 - (l - 0.5).abs());
        weight[bin] += w;
        for c in 0..3 {
            sums[bin][c] += px[c] as f32 * w;
        }
    }
    let n = pixels.len() as f32;
    let (best, &best_w) = weight
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))?;
    // Moins de 4 % de l'image vraiment colorée : on garde la moyenne.
    if best_w < n * 0.04 {
        return Some(all.map(|v| (v / n).round() as u8));
    }
    Some(sums[best].map(|v| (v / best_w).round().clamp(0.0, 255.0) as u8))
}

/// Couleur en texte « #rrggbb », pour la fenêtre de réglages.
pub fn hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: SystemColors = SystemColors {
        accent: None,
        wallpaper: None,
    };

    #[test]
    fn le_theme_classique_garde_les_couleurs_du_tray() {
        for light in [false, true] {
            let p = palette(WidgetTheme::Classic, light, NONE);
            assert_eq!(p.level(80, 20), icon::level_rgb(80, 20, light));
            assert_eq!(p.level(40, 20), icon::level_rgb(40, 20, light));
            assert_eq!(p.level(10, 20), icon::level_rgb(10, 20, light));
            assert_eq!(p.bolt, icon::good_rgb(light));
            assert_eq!(p.glow, 0.0);
        }
    }

    #[test]
    fn sans_accent_connu_on_retombe_sur_le_classique() {
        let classic = palette(WidgetTheme::Classic, false, NONE);
        assert_eq!(palette(WidgetTheme::Accent, false, NONE), classic);
        assert_eq!(palette(WidgetTheme::Wallpaper, false, NONE), classic);
    }

    #[test]
    fn le_fond_d_ecran_se_rabat_sur_l_accent() {
        let accent = SystemColors {
            accent: Some([0, 120, 212]),
            wallpaper: None,
        };
        assert_eq!(
            palette(WidgetTheme::Wallpaper, false, accent),
            palette(WidgetTheme::Accent, false, accent)
        );
    }

    #[test]
    fn l_alerte_reste_rouge_dans_tous_les_themes() {
        let system = SystemColors {
            accent: Some([0, 120, 212]),
            wallpaper: Some([200, 80, 20]),
        };
        for theme in [
            WidgetTheme::Classic,
            WidgetTheme::Accent,
            WidgetTheme::Mono,
            WidgetTheme::Wallpaper,
        ] {
            for light in [false, true] {
                let p = palette(theme, light, system);
                assert_eq!(p.level(10, 20), icon::level_rgb(10, 20, light), "{theme:?}");
                assert_eq!(p.text_for(10, 20), p.critical);
            }
        }
    }

    #[test]
    fn mono_n_a_qu_une_couleur_au_dessus_du_seuil() {
        let p = palette(WidgetTheme::Mono, false, NONE);
        assert_eq!(p.level(90, 20), p.text);
        assert_eq!(p.level(40, 20), p.text);
        assert_eq!(p.bolt, p.text);
    }

    #[test]
    fn le_neon_colore_le_texte_et_brille() {
        let p = palette(WidgetTheme::Neon, false, NONE);
        assert!(p.glow > 0.0);
        assert_eq!(p.text_for(90, 20), p.good);
        assert_eq!(p.text_for(40, 20), p.warning);
        assert_ne!(p.good, p.warning);
    }

    #[test]
    fn toutes_les_jauges_sont_lisibles_sur_la_barre() {
        let system = SystemColors {
            // Bleu nuit et jaune pâle : les deux cas difficiles.
            accent: Some([10, 20, 70]),
            wallpaper: Some([255, 250, 180]),
        };
        for theme in [
            WidgetTheme::Classic,
            WidgetTheme::Accent,
            WidgetTheme::Neon,
            WidgetTheme::Mono,
            WidgetTheme::Wallpaper,
        ] {
            for light in [false, true] {
                let bg = if light { TASKBAR_LIGHT } else { TASKBAR_DARK };
                let p = palette(theme, light, system);
                for c in [p.good, p.warning, p.critical, p.bolt, p.full] {
                    assert!(
                        contrast(c, bg) >= 2.9,
                        "{theme:?} clair={light} {c:?} : {}",
                        contrast(c, bg)
                    );
                }
            }
        }
    }

    #[test]
    fn la_charge_haute_se_distingue_dans_tous_les_themes() {
        // Accent et fond d'écran gardent l'orange du classique ; mono aussi,
        // comme l'alerte : c'est une information. Le néon a son orange vif.
        let system = SystemColors {
            accent: Some([0, 120, 212]),
            wallpaper: Some([40, 160, 90]),
        };
        for theme in [
            WidgetTheme::Classic,
            WidgetTheme::Accent,
            WidgetTheme::Neon,
            WidgetTheme::Mono,
            WidgetTheme::Wallpaper,
        ] {
            for light in [false, true] {
                let p = palette(theme, light, system);
                assert_ne!(p.full, p.good, "{theme:?}");
                assert_ne!(p.full, p.bolt, "{theme:?}");
                assert_ne!(p.full, p.critical, "{theme:?}");
            }
        }
    }

    #[test]
    fn readable_ne_touche_pas_une_couleur_deja_lisible() {
        assert_eq!(readable([96, 205, 255], false), [96, 205, 255]);
        let dark_blue = readable([10, 20, 70], false);
        assert!(contrast(dark_blue, TASKBAR_DARK) >= MIN_CONTRAST);
        assert!(dark_blue[2] > dark_blue[0], "reste bleu : {dark_blue:?}");
    }

    #[test]
    fn la_couleur_dominante_ignore_le_gris() {
        // 70 % de gris, 30 % d'orange : l'orange l'emporte.
        let mut px = vec![[90, 90, 90]; 70];
        px.extend(vec![[240, 130, 30]; 20]);
        px.extend(vec![[220, 110, 40]; 10]);
        let c = dominant_color(&px).unwrap();
        let (h, s, _) = hsl(c);
        assert!((20.0..40.0).contains(&h), "teinte {h}");
        assert!(s > 0.6);
    }

    #[test]
    fn la_famille_la_plus_presente_gagne() {
        let mut px = vec![[30, 90, 200]; 60]; // bleu
        px.extend(vec![[200, 40, 40]; 40]); // rouge
        let c = dominant_color(&px).unwrap();
        assert!(c[2] > c[0], "{c:?}");
    }

    #[test]
    fn image_sans_couleur_donne_sa_moyenne() {
        let px = vec![[20, 20, 20], [220, 220, 220]];
        assert_eq!(dominant_color(&px), Some([120, 120, 120]));
        assert_eq!(dominant_color(&[]), None);
    }

    #[test]
    fn le_theme_s_enregistre_en_minuscules() {
        let json = serde_json::to_string(&WidgetTheme::Wallpaper).unwrap();
        assert_eq!(json, "\"wallpaper\"");
        let t: WidgetTheme = serde_json::from_str("\"neon\"").unwrap();
        assert_eq!(t, WidgetTheme::Neon);
    }

    #[test]
    fn hex_en_minuscules() {
        assert_eq!(hex([0, 120, 212]), "#0078d4");
    }
}
