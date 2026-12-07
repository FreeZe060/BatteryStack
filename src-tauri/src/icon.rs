//! Dessin des icônes du tray, dans le style des icônes système de Windows 11
//! (micro, volume, réseau) : un pictogramme au trait, monochrome, le plus
//! grand possible, et le pourcentage en petit dans le coin en bas à droite,
//! coloré selon le niveau de batterie. Un éclair en haut à droite indique
//! que l'appareil charge.
//!
//! On dessine nous-mêmes les pixels (RGBA) à partir de formes simples
//! (segments, arcs, rectangles arrondis) : pas de bibliothèque graphique ni
//! de fichiers d'images, et le dessin se fait directement à la taille exacte
//! des icônes du tray (16 px à 100 %, 20 px à 125 %, 24 px à 150 %…), ce qui
//! le garde net quelle que soit la mise à l'échelle de Windows.
//!
//! ## Comment on dessine une forme
//!
//! Pour chaque pixel, on calcule sa distance à la forme (en pixels). Un trait
//! d'épaisseur `w` couvre le pixel si la distance est inférieure à `w / 2`.
//! Entre « complètement dedans » et « complètement dehors », on garde une
//! couverture partielle sur un pixel : c'est l'anticrénelage, qui évite les
//! bords en escalier.

use crate::sources::DeviceKind;

/// Taille par défaut (100 % d'échelle), si Windows ne nous donne pas mieux.
pub const DEFAULT_SIZE: u32 = 16;

/// Ce qui change la façon de dessiner : la taille des icônes du tray (selon
/// l'échelle de l'écran) et la couleur de la barre des tâches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style {
    /// Côté de l'icône, en pixels.
    pub size: u32,
    /// Barre des tâches claire : on dessine en noir au lieu de blanc.
    pub light_taskbar: bool,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            size: DEFAULT_SIZE,
            light_taskbar: false,
        }
    }
}

type Rgb = [u8; 3];

/// Couleurs « succès / attention / erreur » de Windows 11, une version pour
/// chaque thème afin de rester lisibles sur la barre des tâches.
struct Palette {
    foreground: Rgb,
    good: Rgb,
    warning: Rgb,
    critical: Rgb,
}

const DARK: Palette = Palette {
    foreground: [255, 255, 255],
    good: [108, 203, 95],
    warning: [252, 225, 0],
    critical: [255, 153, 164],
};

const LIGHT: Palette = Palette {
    foreground: [28, 28, 28],
    good: [15, 123, 15],
    warning: [157, 93, 0],
    critical: [196, 43, 28],
};

fn palette(style: Style) -> &'static Palette {
    if style.light_taskbar {
        &LIGHT
    } else {
        &DARK
    }
}

/// Couleur du pourcentage selon le niveau et le seuil d'alerte choisi.
fn level_color(percent: u8, low_threshold: u8, palette: &Palette) -> Rgb {
    if percent <= low_threshold {
        palette.critical
    } else if percent <= 50 {
        palette.warning
    } else {
        palette.good
    }
}

/// Icône principale, affichée quand aucun appareil n'est visible :
/// une batterie, sans pourcentage.
pub fn placeholder(style: Style) -> Vec<u8> {
    let mut canvas = Canvas::new(style.size);
    let full = Transform::fit(style.size, 1.0);
    draw_pictogram(
        &mut canvas,
        &full,
        DeviceKind::Other,
        palette(style).foreground,
    );
    canvas.pixels
}

/// Icône d'un appareil : son pictogramme en grand, son pourcentage en petit
/// dans le coin en bas à droite, et un éclair en haut à droite s'il charge.
pub fn render_device(
    percent: u8,
    low_threshold: u8,
    kind: DeviceKind,
    charging: bool,
    style: Style,
) -> Vec<u8> {
    let palette = palette(style);
    let size = style.size as f32;
    let mut canvas = Canvas::new(style.size);

    // Le pictogramme occupe le haut à gauche, en laissant le coin au nombre.
    let picto = Transform::fit(style.size, PICTO_SHARE);
    draw_pictogram(&mut canvas, &picto, kind, palette.foreground);

    // Le nombre, calé en bas à droite. On efface d'abord le pictogramme
    // autour des chiffres (comme une pastille) pour qu'ils restent lisibles.
    let digits = Digits::layout(percent, size);
    let margin = (size / 16.0).max(1.0);
    canvas.erase(|x, y| coverage(digits.distance(x, y), digits.stroke / 2.0 + margin));
    let color = level_color(percent, low_threshold, palette);
    canvas.paint(color, |x, y| {
        coverage(digits.distance(x, y), digits.stroke / 2.0)
    });

    if charging {
        // Même principe que pour le nombre : on dégage un liseré autour de
        // l'éclair, puis on le peint en vert (« énergie qui rentre »).
        let bolt = Bolt::corner(size);
        canvas.erase(|x, y| coverage(bolt.distance(x, y), margin));
        canvas.paint(palette.good, |x, y| coverage(bolt.distance(x, y), 0.0));
    }
    canvas.pixels
}

// ---------------------------------------------------------------------------
// Éclair de charge
// ---------------------------------------------------------------------------

/// Contour de l'éclair, dans une case de 1 de large sur 1,6 de haut,
/// parcouru dans l'ordre (le dernier point rejoint le premier).
const BOLT_POINTS: [(f32, f32); 7] = [
    (0.35, 0.0),
    (0.90, 0.0),
    (0.62, 0.60),
    (1.00, 0.60),
    (0.25, 1.60),
    (0.45, 0.85),
    (0.05, 0.85),
];

/// Hauteur de l'éclair, en part du côté de l'icône.
const BOLT_SHARE: f32 = 0.5;

/// L'éclair mis en place dans le coin en haut à droite, en pixels.
struct Bolt {
    points: Vec<(f32, f32)>,
}

impl Bolt {
    /// L'éclair du tray : dans le coin en haut à droite d'une icône de `size` px.
    fn corner(size: f32) -> Self {
        let height = size * BOLT_SHARE;
        Bolt::at(size - bolt_width(height), 0.0, height)
    }

    /// Un éclair de hauteur `height` dont le coin en haut à gauche est en
    /// (`left`, `top`).
    fn at(left: f32, top: f32, height: f32) -> Self {
        let width = bolt_width(height);
        Bolt {
            points: BOLT_POINTS
                .iter()
                .map(|&(x, y)| (left + x * width, top + y * width))
                .collect(),
        }
    }

    /// Distance signée au contour : négative à l'intérieur de l'éclair.
    fn distance(&self, x: f32, y: f32) -> f32 {
        let n = self.points.len();
        let mut nearest = f32::INFINITY;
        let mut inside = false;
        for i in 0..n {
            let (x1, y1) = self.points[i];
            let (x2, y2) = self.points[(i + 1) % n];
            nearest = nearest.min(segment_distance(x, y, x1, y1, x2, y2));
            // Règle pair-impair : une demi-droite partant du point vers la
            // droite coupe le contour un nombre impair de fois s'il est dedans.
            if (y1 > y) != (y2 > y) && x < x1 + (y - y1) / (y2 - y1) * (x2 - x1) {
                inside = !inside;
            }
        }
        if inside {
            -nearest
        } else {
            nearest
        }
    }
}

/// Largeur d'un éclair de hauteur `height` (il est 1,6 fois plus haut que large).
pub fn bolt_width(height: f32) -> f32 {
    height / 1.6
}

/// Couverture (0 à 1) de l'éclair de charge posé en (`left`, `top`), haut
/// de `height` px : la même forme que dans le tray, pour le widget.
pub fn bolt_coverage(left: f32, top: f32, height: f32) -> impl Fn(f32, f32) -> f32 {
    let bolt = Bolt::at(left, top, height);
    move |x, y| coverage(bolt.distance(x, y), 0.0)
}

/// Pictogramme seul, sans pourcentage, sur `size` × `size` pixels (RGBA),
/// dans la couleur `color`. Utilisé par le widget de la barre des tâches,
/// qui choisit la couleur selon son thème.
pub fn pictogram_image_rgb(kind: DeviceKind, size: u32, color: Rgb) -> Vec<u8> {
    let mut canvas = Canvas::new(size);
    draw_pictogram(&mut canvas, &Transform::fit(size, 1.0), kind, color);
    canvas.pixels
}

/// Couleur du texte et des traits : blanc sur barre sombre, noir sur barre claire.
pub fn foreground(light_taskbar: bool) -> [u8; 3] {
    palette(Style {
        size: DEFAULT_SIZE,
        light_taskbar,
    })
    .foreground
}

/// Vert « succès » de ce thème : celui de l'éclair de charge.
pub fn good_rgb(light_taskbar: bool) -> [u8; 3] {
    palette(Style {
        size: DEFAULT_SIZE,
        light_taskbar,
    })
    .good
}

/// Orange « charge haute » : la batterie charge et dépasse
/// `FULL_CHARGE_PERCENT`, mieux vaut débrancher pour la ménager. Distinct
/// du jaune (batterie moyenne) et du rouge (alerte), et lisible sur la
/// barre (contraste ≥ 3:1 : orange Fluent clair sur barre sombre, foncé
/// sur barre claire).
pub fn full_charge_rgb(light_taskbar: bool) -> [u8; 3] {
    if light_taskbar {
        [202, 80, 16]
    } else {
        [255, 140, 60]
    }
}

/// Au-delà de ce pourcentage, un appareil qui charge est « assez chargé » :
/// rester branché plus longtemps use la batterie (les lithium-ion vieillissent
/// plus vite gardées pleines).
pub const FULL_CHARGE_PERCENT: u8 = 85;

/// Rouge « critique » de ce thème : celui du micro coupé dans le widget.
pub fn critical_rgb(light_taskbar: bool) -> [u8; 3] {
    palette(Style {
        size: DEFAULT_SIZE,
        light_taskbar,
    })
    .critical
}

/// Couleur d'un niveau de batterie (vert, jaune ou rouge) pour ce thème.
pub fn level_rgb(percent: u8, low_threshold: u8, light_taskbar: bool) -> [u8; 3] {
    let style = Style {
        size: DEFAULT_SIZE,
        light_taskbar,
    };
    level_color(percent, low_threshold, palette(style))
}

/// Part du côté de l'icône occupée par le pictogramme.
const PICTO_SHARE: f32 = 0.9;

/// Hauteur des chiffres, en part du côté de l'icône.
const DIGIT_SHARE: f32 = 0.38;

// ---------------------------------------------------------------------------
// Toile de pixels
// ---------------------------------------------------------------------------

/// Image RGBA carrée, transparente au départ.
struct Canvas {
    size: u32,
    pixels: Vec<u8>,
}

impl Canvas {
    fn new(size: u32) -> Self {
        Canvas {
            size,
            pixels: vec![0; (size * size * 4) as usize],
        }
    }

    /// Peint `color` sur chaque pixel, avec l'opacité que renvoie `cover`
    /// (entre 0 et 1) pour le centre du pixel. `cover` est une fermeture :
    /// une fonction anonyme, comme une fonction fléchée en JS.
    fn paint(&mut self, color: Rgb, cover: impl Fn(f32, f32) -> f32) {
        self.for_each(cover, |px, a| {
            // Mélange « par-dessus » : la nouvelle couleur recouvre
            // l'ancienne en proportion de son opacité.
            let old_a = px[3] as f32 / 255.0;
            let out_a = a + old_a * (1.0 - a);
            for c in 0..3 {
                let old = px[c] as f32 * old_a * (1.0 - a);
                px[c] = ((color[c] as f32 * a + old) / out_a).round() as u8;
            }
            px[3] = (out_a * 255.0).round() as u8;
        });
    }

    /// Rend transparents les pixels couverts par `cover`.
    fn erase(&mut self, cover: impl Fn(f32, f32) -> f32) {
        self.for_each(cover, |px, a| {
            px[3] = (px[3] as f32 * (1.0 - a)).round() as u8;
        });
    }

    fn for_each(&mut self, cover: impl Fn(f32, f32) -> f32, mut apply: impl FnMut(&mut [u8], f32)) {
        let size = self.size as usize;
        // `chunks_exact_mut(4)` découpe le tableau en pixels de 4 octets
        // (R, G, B, A) qu'on peut modifier un par un.
        for (i, px) in self.pixels.chunks_exact_mut(4).enumerate() {
            let (x, y) = ((i % size) as f32 + 0.5, (i / size) as f32 + 0.5);
            let a = cover(x, y);
            if a > 0.0 {
                apply(px, a.min(1.0));
            }
        }
    }
}

/// Couverture d'un pixel par un trait : 1 si sa distance au tracé est
/// inférieure à `half_width`, 0 au-delà, avec un pixel de dégradé.
pub(crate) fn coverage(distance: f32, half_width: f32) -> f32 {
    (half_width - distance + 0.5).clamp(0.0, 1.0)
}

// ---------------------------------------------------------------------------
// Pictogrammes
// ---------------------------------------------------------------------------

/// Les pictogrammes sont dessinés dans une grille de 24 × 24 unités, comme
/// les icônes Fluent de Windows 11. `Transform` convertit ces unités en pixels.
struct Transform {
    /// Pixels par unité.
    scale: f32,
}

impl Transform {
    /// Grille calée en haut à gauche, occupant `share` du côté de l'icône.
    fn fit(size: u32, share: f32) -> Self {
        Transform {
            scale: size as f32 * share / 24.0,
        }
    }

    /// Point d'un pixel, en unités de la grille.
    fn to_grid(&self, x: f32, y: f32) -> (f32, f32) {
        (x / self.scale, y / self.scale)
    }
}

/// Une forme d'un pictogramme. Coordonnées en unités de la grille 24 × 24.
enum Shape {
    /// Segment de droite entre deux points.
    Line(f32, f32, f32, f32),
    /// Arc de cercle : centre, rayon, angles de début et de fin en degrés
    /// (0° = à droite, -90° = en haut, car l'axe y descend à l'écran).
    Arc(f32, f32, f32, f32, f32),
    /// Contour de rectangle arrondi : centre, demi-largeur, demi-hauteur, rayon.
    RoundRect(f32, f32, f32, f32, f32),
    /// Rectangle arrondi plein.
    FilledRoundRect(f32, f32, f32, f32, f32),
    /// Disque plein : centre, rayon.
    Dot(f32, f32, f32),
}

impl Shape {
    /// Distance signée du point (x, y) à la forme, en unités : négative à
    /// l'intérieur d'une forme pleine, et pour un trait, distance au tracé.
    fn distance(&self, x: f32, y: f32) -> f32 {
        match *self {
            Shape::Line(x1, y1, x2, y2) => segment_distance(x, y, x1, y1, x2, y2),
            Shape::Arc(cx, cy, r, from, to) => arc_distance(x, y, cx, cy, r, from, to),
            Shape::RoundRect(cx, cy, hw, hh, r) => round_rect_sdf(x - cx, y - cy, hw, hh, r).abs(),
            Shape::FilledRoundRect(cx, cy, hw, hh, r) => round_rect_sdf(x - cx, y - cy, hw, hh, r),
            Shape::Dot(cx, cy, r) => ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() - r,
        }
    }

    fn is_filled(&self) -> bool {
        matches!(self, Shape::FilledRoundRect(..) | Shape::Dot(..))
    }
}

/// Épaisseur du trait des pictogrammes, en unités (Fluent utilise 1,5).
const PICTO_STROKE: f32 = 1.75;

fn pictogram(kind: DeviceKind) -> &'static [Shape] {
    use Shape::*;
    match kind {
        DeviceKind::Mouse => &[
            RoundRect(12.0, 12.0, 6.0, 9.5, 6.0),
            Line(12.0, 2.5, 12.0, 8.5),
        ],
        DeviceKind::Headset => &[
            Arc(12.0, 12.5, 9.0, -180.0, 0.0),
            Line(3.0, 12.5, 3.0, 17.0),
            Line(21.0, 12.5, 21.0, 17.0),
            FilledRoundRect(5.0, 17.0, 2.5, 4.0, 1.5),
            FilledRoundRect(19.0, 17.0, 2.5, 4.0, 1.5),
        ],
        DeviceKind::Controller => &[
            RoundRect(12.0, 12.5, 10.0, 6.5, 6.0),
            Line(7.5, 10.5, 7.5, 14.5),
            Line(5.5, 12.5, 9.5, 12.5),
            Dot(15.5, 11.5, 1.25),
            Dot(18.0, 14.0, 1.25),
        ],
        DeviceKind::Keyboard => &[
            RoundRect(12.0, 12.0, 10.0, 7.0, 2.0),
            Dot(6.5, 9.5, 1.0),
            Dot(10.0, 9.5, 1.0),
            Dot(14.0, 9.5, 1.0),
            Dot(17.5, 9.5, 1.0),
            Line(8.5, 14.5, 15.5, 14.5),
        ],
        DeviceKind::Other => &[
            RoundRect(11.0, 12.0, 9.0, 6.0, 2.0),
            Line(22.0, 10.0, 22.0, 14.0),
        ],
    }
}

fn draw_pictogram(canvas: &mut Canvas, transform: &Transform, kind: DeviceKind, color: Rgb) {
    let shapes = pictogram(kind);
    // Le trait ne descend pas sous 1 pixel, sinon il devient flou à 100 %.
    let half_stroke = (PICTO_STROKE * transform.scale).max(1.0) / 2.0;
    canvas.paint(color, |x, y| {
        let (gx, gy) = transform.to_grid(x, y);
        shapes
            .iter()
            .map(|shape| {
                let d = shape.distance(gx, gy) * transform.scale;
                if shape.is_filled() {
                    coverage(d, 0.0)
                } else {
                    coverage(d, half_stroke)
                }
            })
            .fold(0.0, f32::max)
    });
}

pub(crate) fn segment_distance(px: f32, py: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    let (dx, dy) = (x2 - x1, y2 - y1);
    let len2 = dx * dx + dy * dy;
    let t = if len2 == 0.0 {
        0.0
    } else {
        (((px - x1) * dx + (py - y1) * dy) / len2).clamp(0.0, 1.0)
    };
    ((px - x1 - t * dx).powi(2) + (py - y1 - t * dy).powi(2)).sqrt()
}

fn arc_distance(px: f32, py: f32, cx: f32, cy: f32, r: f32, from: f32, to: f32) -> f32 {
    let angle = (py - cy).atan2(px - cx).to_degrees();
    if angle >= from && angle <= to {
        return (((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - r).abs();
    }
    // Hors de l'arc : distance à l'extrémité la plus proche.
    let end = |a: f32| {
        let (s, c) = a.to_radians().sin_cos();
        ((px - cx - r * c).powi(2) + (py - cy - r * s).powi(2)).sqrt()
    };
    end(from).min(end(to))
}

/// Distance signée à un rectangle arrondi centré sur l'origine
/// (formule classique d'Inigo Quilez).
pub(crate) fn round_rect_sdf(x: f32, y: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let qx = x.abs() - (hw - r);
    let qy = y.abs() - (hh - r);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - r
}

// ---------------------------------------------------------------------------
// Chiffres
// ---------------------------------------------------------------------------

/// Chiffres façon afficheur 7 segments, à traits arrondis : ils restent
/// lisibles à n'importe quelle taille, même à 6 pixels de haut.
///
/// Segments : a (haut), b (haut droit), c (bas droit), d (bas),
/// e (bas gauche), f (haut gauche), g (milieu). Un bit par segment, a = bit 0.
const SEGMENTS: [u8; 10] = [
    0b0111111, // 0 : a b c d e f
    0b0000110, // 1 : b c
    0b1011011, // 2 : a b d e g
    0b1001111, // 3 : a b c d g
    0b1100110, // 4 : b c f g
    0b1101101, // 5 : a c d f g
    0b1111101, // 6 : a c d e f g
    0b0000111, // 7 : a b c
    0b1111111, // 8 : tous
    0b1101111, // 9 : a b c d f g
];

/// Extrémités de chaque segment dans une case de 1 de large sur 2 de haut.
const SEGMENT_LINES: [(f32, f32, f32, f32); 7] = [
    (0.0, 0.0, 1.0, 0.0), // a
    (1.0, 0.0, 1.0, 1.0), // b
    (1.0, 1.0, 1.0, 2.0), // c
    (0.0, 2.0, 1.0, 2.0), // d
    (0.0, 1.0, 0.0, 2.0), // e
    (0.0, 0.0, 0.0, 1.0), // f
    (0.0, 1.0, 1.0, 1.0), // g
];

/// Le pourcentage mis en page : la liste des segments à tracer, en pixels.
struct Digits {
    lines: Vec<(f32, f32, f32, f32)>,
    /// Épaisseur du trait, en pixels.
    stroke: f32,
}

impl Digits {
    fn layout(percent: u8, size: f32) -> Self {
        let text = percent.min(100).to_string();
        let count = text.len() as f32;
        // On arrondit le trait et la taille des segments au pixel près :
        // les traits tombent alors pile sur la grille de pixels et restent nets.
        let stroke = (size * DIGIT_SHARE / 6.0).round().max(1.0);
        let gap = (stroke * 0.75).round().max(1.0);
        let mut unit = ((size * DIGIT_SHARE - stroke) / 2.0).round().max(2.0);
        let total = |unit: f32| count * (unit + stroke) + (count - 1.0) * gap;
        // « 100 » doit tenir dans 80 % du côté : on réduit si besoin.
        while total(unit) > size * 0.8 && unit > 2.0 {
            unit -= 1.0;
        }
        let height = 2.0 * unit + stroke;
        // Coin en bas à droite ; les segments passent au milieu du trait.
        let left = size - total(unit) + stroke / 2.0;
        let top = size - height + stroke / 2.0;

        let mut lines = Vec::new();
        for (i, ch) in text.chars().enumerate() {
            let digit = ch.to_digit(10).unwrap_or(0) as usize;
            let x0 = left + i as f32 * (unit + stroke + gap);
            for (bit, (x1, y1, x2, y2)) in SEGMENT_LINES.iter().enumerate() {
                if SEGMENTS[digit] & (1 << bit) != 0 {
                    lines.push((
                        x0 + x1 * unit,
                        top + y1 * unit,
                        x0 + x2 * unit,
                        top + y2 * unit,
                    ));
                }
            }
        }
        Digits { lines, stroke }
    }

    /// Distance en pixels du point au segment le plus proche.
    fn distance(&self, x: f32, y: f32) -> f32 {
        self.lines
            .iter()
            .map(|&(x1, y1, x2, y2)| segment_distance(x, y, x1, y1, x2, y2))
            .fold(f32::INFINITY, f32::min)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(size: u32, light_taskbar: bool) -> Style {
        Style {
            size,
            light_taskbar,
        }
    }

    /// Nombre de pixels visibles d'une image.
    fn opaque(pixels: &[u8]) -> usize {
        pixels.chunks_exact(4).filter(|px| px[3] > 0).count()
    }

    #[test]
    fn les_icones_ont_la_taille_demandee() {
        for size in [16, 20, 24, 32, 40] {
            let pixels = render_device(45, 20, DeviceKind::Mouse, false, style(size, false));
            assert_eq!(pixels.len(), (size * size * 4) as usize);
            assert_eq!(
                placeholder(style(size, false)).len(),
                (size * size * 4) as usize
            );
        }
    }

    #[test]
    fn chaque_pictogramme_dessine_quelque_chose() {
        for kind in [
            DeviceKind::Headset,
            DeviceKind::Mouse,
            DeviceKind::Keyboard,
            DeviceKind::Controller,
            DeviceKind::Other,
        ] {
            assert!(opaque(&render_device(80, 20, kind, false, style(24, false))) > 40);
        }
    }

    #[test]
    fn le_pourcentage_est_dans_le_coin_bas_droit() {
        let size = 24;
        let pixels = render_device(30, 20, DeviceKind::Other, false, style(size, false));
        let yellow = DARK.warning;
        let corner = (size / 2..size)
            .flat_map(|y| (size / 2..size).map(move |x| (x, y)))
            .any(|(x, y)| {
                let i = ((y * size + x) * 4) as usize;
                pixels[i..i + 3] == yellow && pixels[i + 3] == 255
            });
        assert!(corner);
    }

    #[test]
    fn l_eclair_apparait_en_haut_a_droite_pendant_la_charge() {
        let size = 24;
        let green_top_right = |pixels: &[u8]| {
            (0..size / 2).any(|y| {
                (size / 2..size).any(|x| {
                    let i = ((y * size + x) * 4) as usize;
                    pixels[i..i + 3] == DARK.good && pixels[i + 3] == 255
                })
            })
        };
        let charging = render_device(30, 20, DeviceKind::Mouse, true, style(size, false));
        let idle = render_device(30, 20, DeviceKind::Mouse, false, style(size, false));
        assert!(green_top_right(&charging));
        assert!(!green_top_right(&idle));
    }

    #[test]
    fn l_eclair_reste_dans_l_icone() {
        let bolt = Bolt::corner(16.0);
        for &(x, y) in &bolt.points {
            assert!((0.0..=16.0).contains(&x) && (0.0..=16.0).contains(&y));
        }
        // Le centre de l'éclair est bien « dedans ».
        assert!(bolt.distance(13.5, 4.0) < 0.0);
    }

    #[test]
    fn cent_pour_cent_tient_dans_l_icone() {
        let digits = Digits::layout(100, 16.0);
        for &(x1, _, x2, _) in &digits.lines {
            assert!(x1.min(x2) - digits.stroke / 2.0 >= 0.0);
        }
    }

    #[test]
    fn la_couleur_suit_le_niveau_et_le_theme() {
        assert_eq!(level_color(15, 20, &DARK), DARK.critical);
        assert_eq!(level_color(40, 20, &DARK), DARK.warning);
        assert_eq!(level_color(90, 20, &LIGHT), LIGHT.good);
        assert_ne!(DARK.foreground, LIGHT.foreground);
    }
}
