//! Dessin du widget, sans rien de propre à Windows : on reçoit la liste
//! des appareils et on produit une image. Le texte est dessiné par un
//! `TextRenderer` fourni de l'extérieur (GDI sous Windows, un faux dans
//! les tests), ce qui permet de tester toute la mise en page sous Linux.
//!
//! Le widget est une rangée de « pastilles » en verre, une par appareil :
//!
//! ```text
//!  ╭──────────────╮ ╭──────────────╮
//!  │ 🎧  45 %     │ │ 🖱  52 %     │
//!  │     ▬▬▬▬──   │ │     ▬▬▬▬▬─   │
//!  ╰──────────────╯ ╰──────────────╯
//! ```
//!
//! Un appareil déconnecté (éteint, dongle débranché) garde sa place : son
//! pictogramme est estompé et un petit logo rouge « prise débranchée »
//! remplace le pourcentage et la jauge.
//!
//! Un appareil en charge reçoit un petit éclair vert juste après son
//! pourcentage (le même que dans le tray), et la jauge s'allonge sous
//! l'ensemble « chiffre + éclair ». Dès qu'il dépasse
//! `icon::FULL_CHARGE_PERCENT` en charge, l'éclair et la jauge passent en
//! orange : il vaut mieux débrancher pour ménager la batterie. Rien d'autre
//! (ni texte, ni notification) : juste la couleur.
//!
//! Les pastilles reprennent le style des boutons de la barre des tâches de
//! Windows 11 (météo, langue, « ^ ») : au repos, ni fond ni contour, le
//! contenu flotte sur la barre ; au survol, un fond discret aux coins de
//! 4 px avec un liseré à peine visible, plus clair en haut (le « relief »
//! des contrôles Fluent).
//!
//! Les mouvements (fondu du survol, chiffres qui roulent, reflet de charge)
//! sont calculés par `anim.rs` et arrivent ici sous forme de `ChipLook` :
//! ce fichier ne connaît pas le temps, il dessine un instant.

use super::theme::Palette;
use crate::icon;
use crate::sources::DeviceKind;

/// Un appareil tel que le widget l'affiche.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub kind: DeviceKind,
    pub percent: u8,
    /// La source affirme qu'il charge : on ajoute l'éclair.
    pub charging: bool,
    /// Faux : appareil déjà vu mais absent de la dernière lecture. On
    /// montre le logo de déconnexion, sans pourcentage.
    pub connected: bool,
    /// Casque dont le micro est coupé : petit badge rouge sur le pictogramme.
    pub mic_muted: bool,
}

/// Apparence d'une pastille à un instant donné (voir `anim.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ChipLook {
    /// Intensité du survol : 0 = au repos, 1 = fond et liseré complets.
    pub hover: f32,
    /// Longueur de la jauge, en pourcentage (peut être entre deux valeurs).
    pub gauge: f32,
    /// Chiffres en train de rouler depuis l'ancien pourcentage.
    pub roll: Option<Roll>,
    /// Position du reflet de charge, de 0 (à droite) à 1 (à gauche).
    pub sweep: Option<f32>,
}

impl ChipLook {
    /// Pastille immobile : tout à sa valeur finale.
    pub fn still(item: &Item, hovered: bool) -> Self {
        ChipLook {
            hover: if hovered { 1.0 } else { 0.0 },
            gauge: item.percent as f32,
            roll: None,
            sweep: None,
        }
    }
}

/// Roulement des chiffres : `from` est l'ancien pourcentage, `progress`
/// va de 0 (ancien chiffre en place) à 1 (nouveau chiffre en place).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Roll {
    pub from: u8,
    pub progress: f32,
}

/// Dessine du texte en niveaux de gris : 0 = vide, 255 = plein.
pub trait TextRenderer {
    /// Largeur et hauteur du texte, en pixels.
    fn measure(&self, text: &str) -> (u32, u32);
    /// Couverture de chaque pixel, ligne par ligne, et les dimensions.
    fn rasterize(&self, text: &str) -> (Vec<u8>, u32, u32);
}

/// Image prête pour Windows : BGRA, alpha prémultiplié (la couleur de
/// chaque pixel est déjà multipliée par son opacité, c'est ce qu'attend
/// `UpdateLayeredWindow`).
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
    /// Début et fin (en x) de chaque pastille, pour savoir laquelle est survolée.
    pub chips: Vec<(i32, i32)>,
}

impl Frame {
    /// Index de la pastille sous l'abscisse `x`, s'il y en a une.
    pub fn chip_at(&self, x: i32) -> Option<usize> {
        self.chips.iter().position(|&(a, b)| x >= a && x < b)
    }
}

/// Dimensions à 100 % d'échelle, en pixels. Calquées sur les boutons de la
/// barre des tâches de Windows 11 (40 px de haut, coins de 4 px).
mod metrics {
    pub const CHIP_HEIGHT: f32 = 40.0;
    pub const RADIUS: f32 = 4.0;
    pub const PAD_LEFT: f32 = 8.0;
    pub const ICON: f32 = 20.0;
    pub const ICON_GAP: f32 = 7.0;
    pub const PAD_RIGHT: f32 = 10.0;
    pub const SPACING: f32 = 4.0;
    pub const BAR_HEIGHT: f32 = 3.0;
    pub const BAR_GAP: f32 = 2.0;
    pub const MIN_TEXT: f32 = 30.0;
    /// Espace entre le pourcentage et l'éclair de charge.
    pub const BOLT_GAP: f32 = 3.0;
    /// Hauteur de l'éclair, en part de la hauteur du texte.
    pub const BOLT_SHARE: f32 = 0.95;
    /// Côté du logo de déconnexion.
    pub const OFFLINE_ICON: f32 = 18.0;
}

/// Opacité du pictogramme d'un appareil déconnecté.
const OFFLINE_DIM: f32 = 0.45;

/// Taille de police du pourcentage à 100 %, en pixels.
pub const FONT_PX: f32 = 13.0;

/// Texte affiché pour un pourcentage. L'espace avant « % » est une espace
/// fine insécable, comme en typographie française.
pub fn percent_label(percent: u8) -> String {
    format!("{}{UNIT}", percent.min(100))
}

/// Ce qui suit le nombre : espace fine insécable et « % ».
const UNIT: &str = "\u{202f}%";

/// Nombre de caractères identiques au début des deux nombres. Seuls les
/// chiffres suivants roulent : de 39 à 38, le « 3 » ne bouge pas. Si le
/// nombre change de longueur (99 → 100), tout roule.
pub fn common_prefix(a: &str, b: &str) -> usize {
    if a.len() != b.len() {
        return 0;
    }
    a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count()
}

/// Dessine le widget. `scale` vaut 1,0 à 100 %, 1,5 à 150 %… `looks`
/// donne l'état des animations de chaque pastille (immobile s'il manque) ;
/// `palette`, les couleurs du thème choisi (voir `theme.rs`).
pub fn render(
    items: &[Item],
    looks: &[ChipLook],
    low_threshold: u8,
    palette: &Palette,
    scale: f32,
    text: &impl TextRenderer,
) -> Frame {
    use metrics::*;
    let px = |v: f32| (v * scale).round();

    // 1. Mise en page : largeur de chaque pastille selon son texte (et son
    //    éclair s'il charge). La jauge fera toute cette largeur.
    let labels: Vec<String> = items.iter().map(|i| percent_label(i.percent)).collect();
    let text_widths: Vec<f32> = labels
        .iter()
        .zip(items)
        .map(|(l, item)| {
            if !item.connected {
                return px(OFFLINE_ICON);
            }
            let (w, h) = text.measure(l);
            let bolt = if item.charging {
                px(BOLT_GAP) + icon::bolt_width(bolt_height(h, scale))
            } else {
                0.0
            };
            (w as f32 + bolt).max(px(MIN_TEXT))
        })
        .collect();
    let chip_widths: Vec<f32> = text_widths
        .iter()
        .map(|w| px(PAD_LEFT) + px(ICON) + px(ICON_GAP) + w + px(PAD_RIGHT))
        .collect();
    let width = (chip_widths.iter().sum::<f32>()
        + px(SPACING) * (items.len().saturating_sub(1)) as f32) as u32;
    let height = px(CHIP_HEIGHT) as u32;
    let mut canvas = Premultiplied::new(width, height);

    // 2. Dessin de chaque pastille.
    let mut chips = Vec::new();
    let mut x = 0.0;
    for (i, item) in items.iter().enumerate() {
        let w = chip_widths[i];
        let h = height as f32;
        let r = px(RADIUS);
        let (cx, cy) = (x + w / 2.0, h / 2.0);
        let look = looks
            .get(i)
            .copied()
            .unwrap_or_else(|| ChipLook::still(item, false));
        // On ne parcourt que les pixels de la pastille.
        let span = (x.floor() as i32, (x + w).ceil() as i32);
        // En charge au-delà de 85 % : couleur « charge haute » du thème,
        // pour la jauge, l'éclair (et le pictogramme en néon).
        let high = high_charge(item, low_threshold);
        let level = if high {
            palette.full
        } else {
            palette.level(item.percent, low_threshold)
        };
        // Au repos, rien : comme les autres boutons de la barre. Au survol,
        // un fond discret et un liseré d'un pixel, dont l'opacité glisse du
        // haut vers le bas (lumière qui vient d'en haut, à la Fluent). Les
        // deux apparaissent en fondu (`look.hover`).
        if look.hover > 0.001 {
            let (fill, alpha) = palette.hover;
            canvas.fill(
                fill.unwrap_or(level),
                alpha * look.hover,
                span,
                |px_x, px_y| {
                    icon::coverage(
                        icon::round_rect_sdf(px_x - cx, px_y - cy, w / 2.0, h / 2.0, r),
                        0.0,
                    )
                },
            );
            let line = scale.max(1.0);
            let border = palette.border.unwrap_or(level);
            canvas.fill(border, look.hover, span, |px_x, px_y| {
                let d = icon::round_rect_sdf(
                    px_x - cx,
                    px_y - cy,
                    w / 2.0 - line / 2.0,
                    h / 2.0 - line / 2.0,
                    r,
                );
                // 0 en haut, 1 dès le tiers de la hauteur.
                let t = (px_y / (h / 3.0)).clamp(0.0, 1.0);
                let alpha = palette.border_top + (palette.border_rest - palette.border_top) * t;
                icon::coverage(d.abs(), line / 2.0) * alpha
            });
        }

        // Pictogramme, centré verticalement.
        let icon_size = px(ICON) as u32;
        let icon_x = (x + px(PAD_LEFT)) as i32;
        let icon_y = ((h - icon_size as f32) / 2.0).round() as i32;
        let picto_rgb = palette.picto.unwrap_or(level);
        let picto = icon::pictogram_image_rgb(item.kind, icon_size, picto_rgb);
        let dim = if item.connected { 1.0 } else { OFFLINE_DIM };
        if palette.glow > 0.0 && item.connected {
            // Halo : la silhouette du pictogramme, floutée, sous le trait.
            let alpha: Vec<u8> = picto.chunks_exact(4).map(|p| p[3]).collect();
            let shape = Mask {
                data: &alpha,
                w: icon_size,
                h: icon_size,
            };
            canvas.glow(&shape, icon_x, icon_y, picto_rgb, palette.glow, px(GLOW));
        }
        canvas.blit_rgba(&picto, icon_size, icon_x, icon_y, dim);
        let text_x = (x + px(PAD_LEFT) + px(ICON) + px(ICON_GAP)) as i32;

        // Déconnecté : le logo rouge, centré verticalement, et rien d'autre.
        if !item.connected {
            let size = px(OFFLINE_ICON);
            let top = ((h - size) / 2.0).round();
            canvas.fill(
                palette.offline,
                1.0,
                span,
                unplugged_coverage(text_x as f32, top, size),
            );
            chips.push((x as i32, (x + w) as i32));
            x += w + px(SPACING);
            continue;
        }
        if item.mic_muted {
            draw_mic_off(
                &mut canvas,
                span,
                icon_x as f32 + icon_size as f32,
                icon_y as f32 + icon_size as f32,
                scale,
                palette.critical,
            );
        }

        // Pourcentage, puis la jauge en dessous ; le bloc est centré verticalement.
        let (mask, mask_w, mask_h) = text.rasterize(&labels[i]);
        let full = Mask {
            data: &mask,
            w: mask_w,
            h: mask_h,
        };
        let bar_h = px(BAR_HEIGHT).max(2.0);
        let block_h = mask_h as f32 + px(BAR_GAP) + bar_h;
        let text_y = ((h - block_h) / 2.0).round() as i32;
        // Sous le seuil, le chiffre passe aussi dans la couleur d'alerte.
        let text_color = palette.text_for(item.percent, low_threshold);
        if palette.glow > 0.0 {
            // Pendant un roulement, le halo du nouveau chiffre s'allume
            // à mesure qu'il arrive.
            let strength = match look.roll {
                Some(roll) if roll.from != item.percent => roll.progress.clamp(0.0, 1.0),
                _ => 1.0,
            };
            canvas.glow(
                &full,
                text_x,
                text_y,
                text_color,
                palette.glow * strength,
                px(GLOW),
            );
        }
        match look.roll {
            Some(roll) if roll.from != item.percent => {
                draw_rolling(
                    &mut canvas,
                    text,
                    &full,
                    item.percent,
                    roll,
                    (text_x, text_y),
                    text_color,
                );
            }
            _ => canvas.blit_mask(&full, text_x, text_y, text_color, 1.0, (0, mask_w), None),
        }

        // Éclair de charge, centré sur la hauteur du chiffre : vert, ou
        // orange comme la jauge une fois la charge haute atteinte.
        if item.charging {
            let bolt_h = bolt_height(mask_h, scale);
            let left = text_x as f32 + mask_w as f32 + px(BOLT_GAP);
            let top = text_y as f32 + (mask_h as f32 - bolt_h) / 2.0;
            canvas.fill(
                if high { palette.full } else { palette.bolt },
                1.0,
                span,
                icon::bolt_coverage(left, top, bolt_h),
            );
        }

        let bar_w = text_widths[i];
        let bar_top = text_y as f32 + mask_h as f32 + px(BAR_GAP);
        let bar_left = text_x as f32;
        let filled = bar_w * look.gauge.clamp(0.0, 100.0) / 100.0;
        let bar = |left: f32, right: f32| {
            move |px_x: f32, px_y: f32| {
                let (bcx, bcy) = ((left + right) / 2.0, bar_top + bar_h / 2.0);
                let half_w = ((right - left) / 2.0).max(bar_h / 2.0);
                icon::coverage(
                    icon::round_rect_sdf(px_x - bcx, px_y - bcy, half_w, bar_h / 2.0, bar_h / 2.0),
                    0.0,
                )
            }
        };
        let (track, track_alpha) = palette.track;
        canvas.fill(
            track.unwrap_or(level),
            track_alpha,
            span,
            bar(bar_left, bar_left + bar_w),
        );
        if palette.glow > 0.0 && look.gauge > 0.0 {
            // Halo de la jauge : une lueur qui s'éteint en s'éloignant du
            // remplissage (la distance vient du rectangle arrondi).
            let (right, radius) = (bar_left + filled, px(GLOW));
            let (bcx, bcy) = ((bar_left + right) / 2.0, bar_top + bar_h / 2.0);
            let half_w = ((right - bar_left) / 2.0).max(bar_h / 2.0);
            let strength = palette.glow * GLOW_GAUGE;
            canvas.fill(level, strength, span, move |px_x, px_y| {
                let d =
                    icon::round_rect_sdf(px_x - bcx, px_y - bcy, half_w, bar_h / 2.0, bar_h / 2.0);
                if d <= 0.0 {
                    0.0
                } else {
                    let t = d / radius;
                    (-t * t * 2.0).exp()
                }
            });
        }
        if look.gauge > 0.0 {
            canvas.fill(level, 1.0, span, bar(bar_left, bar_left + filled));
        }
        // En charge : un reflet de lumière parcourt le remplissage, de
        // droite à gauche. Une tache douce (gaussienne) plutôt qu'un trait
        // net, pour rester discret dans la barre des tâches.
        if let (Some(p), true) = (look.sweep, look.gauge > 0.0) {
            let glow = px(10.0).max(filled * 0.22);
            let center = bar_left + filled + glow - p * (filled + 2.0 * glow);
            let inside = bar(bar_left, bar_left + filled);
            canvas.fill([255, 255, 255], SWEEP_ALPHA, span, move |px_x, px_y| {
                let d = (px_x - center) / glow;
                inside(px_x, px_y) * (-d * d).exp()
            });
        }

        chips.push((x as i32, (x + w) as i32));
        x += w + px(SPACING);
    }

    Frame {
        width,
        height,
        bgra: canvas.into_bgra(),
        chips,
    }
}

/// Vrai si l'appareil charge et a atteint `icon::FULL_CHARGE_PERCENT` :
/// sa pastille prend la couleur « charge haute » du thème. Un seuil
/// d'alerte réglé plus haut garde la priorité (l'alerte reste rouge).
fn high_charge(item: &Item, low_threshold: u8) -> bool {
    item.charging && item.percent >= icon::FULL_CHARGE_PERCENT && item.percent > low_threshold
}

/// Couverture (0 à 1) du logo « prise débranchée », dans un carré de côté
/// `size` posé en (`left`, `top`) : une fiche et une prise sur la
/// diagonale, séparées par un petit vide, chacune avec son bout de câble.
fn unplugged_coverage(left: f32, top: f32, size: f32) -> impl Fn(f32, f32) -> f32 {
    let (cx, cy) = (left + size / 2.0, top + size / 2.0);
    let k = size / 2.0;
    move |x, y| {
        // Repère tourné de 45° : `u` monte vers le coin haut droit, `v` est
        // perpendiculaire. Tout est exprimé en demi-côtés.
        let (dx, dy) = ((x - cx) / k, (y - cy) / k);
        let u = (dx - dy) * std::f32::consts::FRAC_1_SQRT_2;
        let v = (dx + dy) * std::f32::consts::FRAC_1_SQRT_2;
        let body = |c: f32| icon::round_rect_sdf(u - c, v, 0.22, 0.44, 0.12);
        let capsule = |u0: f32, u1: f32, v0: f32, r: f32| {
            let t = u.clamp(u0, u1);
            ((u - t).powi(2) + (v - v0).powi(2)).sqrt() - r
        };
        let d = body(-0.40)
            .min(body(0.50))
            .min(capsule(-0.20, -0.04, 0.19, 0.085))
            .min(capsule(-0.20, -0.04, -0.19, 0.085))
            .min(capsule(-1.10, -0.60, 0.0, 0.12))
            .min(capsule(0.70, 1.15, 0.0, 0.12));
        // Distance ramenée en pixels pour un bord net d'un pixel.
        icon::coverage(d * k, 0.0)
    }
}

/// Badge « micro coupé » : une pastille rouge posée sur le coin bas droit
/// du pictogramme, avec un micro barré en blanc. `(right, bottom)` : coin
/// du pictogramme ; `badge` : couleur d'alerte du thème.
fn draw_mic_off(
    canvas: &mut Premultiplied,
    span: (i32, i32),
    right: f32,
    bottom: f32,
    scale: f32,
    badge: [u8; 3],
) {
    let s = scale.max(1.0);
    let radius = 5.0 * s;
    let (cx, cy) = (right - radius * 0.55, bottom - radius * 0.55);
    canvas.fill(badge, 1.0, span, move |x, y| {
        let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() - radius;
        icon::coverage(d, 0.0)
    });
    let white = [255, 255, 255];
    // Le micro : une gélule verticale.
    canvas.fill(white, 1.0, span, move |x, y| {
        let d = icon::segment_distance(x, y, cx, cy - 1.9 * s, cx, cy + 0.6 * s);
        icon::coverage(d, 1.25 * s)
    });
    // La barre en travers.
    canvas.fill(white, 1.0, span, move |x, y| {
        let d =
            icon::segment_distance(x, y, cx - 2.7 * s, cy - 2.7 * s, cx + 2.7 * s, cy + 2.7 * s);
        icon::coverage(d, 0.55 * s)
    });
}

/// Opacité maximale du reflet de charge.
const SWEEP_ALPHA: f32 = 0.75;

/// Rayon du halo néon, à 100 %, en pixels.
const GLOW: f32 = 3.0;

/// Part du halo appliquée à la jauge (plus fine que le texte, elle supporte
/// une lueur plus franche).
const GLOW_GAUGE: f32 = 0.9;

/// Masque de couverture du texte (0 = vide, 255 = plein).
struct Mask<'a> {
    data: &'a [u8],
    w: u32,
    h: u32,
}

/// Dessine un pourcentage dont les derniers chiffres roulent : l'ancien
/// chiffre s'en va (vers le haut si ça monte, vers le bas si ça descend)
/// en s'effaçant, le nouveau arrive de l'autre côté. Le mouvement est
/// coupé à la hauteur du texte, comme la fenêtre d'un compteur.
fn draw_rolling(
    canvas: &mut Premultiplied,
    text: &impl TextRenderer,
    full: &Mask,
    percent: u8,
    roll: Roll,
    (left, top): (i32, i32),
    rgb: [u8; 3],
) {
    let (old, new) = (roll.from.min(100).to_string(), percent.min(100).to_string());
    let keep = common_prefix(&old, &new);
    // Partie fixe : début commun et « % » (pris dans le texte complet).
    let fixed_end = text.measure(&new[..keep]).0;
    let number_end = text.measure(&new).0;
    canvas.blit_mask(full, left, top, rgb, 1.0, (0, fixed_end), None);
    canvas.blit_mask(full, left, top, rgb, 1.0, (number_end, full.w), None);

    // Partie qui roule. `dir` : +1 si ça monte (le nouveau vient d'en bas).
    let dir = if percent > roll.from { 1.0 } else { -1.0 };
    let travel = full.h as f32 * 0.8;
    let p = roll.progress.clamp(0.0, 1.0);
    let clip = Some((top, top + full.h as i32));
    for (label, offset, alpha) in [
        (&old, -dir * p * travel, 1.0 - p),
        (&new, dir * (1.0 - p) * travel, p),
    ] {
        let (data, w, h) = text.rasterize(label);
        let mask = Mask { data: &data, w, h };
        let y = top + offset.round() as i32;
        canvas.blit_mask(&mask, left, y, rgb, alpha, (fixed_end, w), clip);
    }
}

/// Hauteur de l'éclair pour un texte haut de `text_h` px, arrondie au
/// pixel pour rester net (et jamais sous 8 px, sinon il devient illisible).
fn bolt_height(text_h: u32, scale: f32) -> f32 {
    (text_h as f32 * metrics::BOLT_SHARE)
        .round()
        .max((8.0 * scale).round())
}

/// Image en couleurs prémultipliées (RGBA, flottants de 0 à 1).
struct Premultiplied {
    width: u32,
    height: u32,
    pixels: Vec<[f32; 4]>,
}

impl Premultiplied {
    fn new(width: u32, height: u32) -> Self {
        Premultiplied {
            width,
            height,
            pixels: vec![[0.0; 4]; (width * height) as usize],
        }
    }

    /// Pose un pixel de couleur `rgb` et d'opacité `a` « par-dessus ».
    /// En prémultiplié, la formule est simple : nouveau + ancien × (1 - a).
    fn over(&mut self, x: i32, y: i32, rgb: [u8; 3], a: f32) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 || a <= 0.0 {
            return;
        }
        let px = &mut self.pixels[(y as u32 * self.width + x as u32) as usize];
        for c in 0..3 {
            px[c] = rgb[c] as f32 / 255.0 * a + px[c] * (1.0 - a);
        }
        px[3] = a + px[3] * (1.0 - a);
    }

    /// Remplit avec `rgb` à l'opacité `alpha` × la couverture de chaque
    /// pixel, entre les colonnes `span` (le reste n'est pas parcouru : à
    /// 60 images par seconde, ça compte).
    fn fill(
        &mut self,
        rgb: [u8; 3],
        alpha: f32,
        span: (i32, i32),
        cover: impl Fn(f32, f32) -> f32,
    ) {
        let (x0, x1) = (span.0.max(0), span.1.min(self.width as i32));
        for y in 0..self.height as i32 {
            for x in x0..x1 {
                let a = cover(x as f32 + 0.5, y as f32 + 0.5);
                self.over(x, y, rgb, a * alpha);
            }
        }
    }

    /// Copie une image RGBA (non prémultipliée) carrée de côté `size`, à
    /// l'opacité `alpha`.
    fn blit_rgba(&mut self, rgba: &[u8], size: u32, left: i32, top: i32, alpha: f32) {
        for (i, px) in rgba.chunks_exact(4).enumerate() {
            let (x, y) = ((i as u32 % size) as i32, (i as u32 / size) as i32);
            self.over(
                left + x,
                top + y,
                [px[0], px[1], px[2]],
                px[3] as f32 / 255.0 * alpha,
            );
        }
    }

    /// Peint `rgb` à travers un masque de couverture (le texte), à
    /// l'opacité `alpha`, seulement pour les colonnes `cols` du masque et,
    /// si `clip` est donné, seulement entre ces deux lignes de l'image.
    #[allow(clippy::too_many_arguments)]
    fn blit_mask(
        &mut self,
        mask: &Mask,
        left: i32,
        top: i32,
        rgb: [u8; 3],
        alpha: f32,
        cols: (u32, u32),
        clip: Option<(i32, i32)>,
    ) {
        if alpha <= 0.0 {
            return;
        }
        let (c0, c1) = (cols.0.min(mask.w), cols.1.min(mask.w));
        for y in 0..mask.h {
            let py = top + y as i32;
            if clip.is_some_and(|(a, b)| py < a || py >= b) {
                continue;
            }
            for x in c0..c1 {
                let a = mask.data[(y * mask.w + x) as usize] as f32 / 255.0;
                self.over(left + x as i32, py, rgb, a * alpha);
            }
        }
    }

    /// Halo lumineux : le masque `mask` flouté sur `radius` pixels, peint
    /// en `rgb` à l'opacité `alpha`, centré sur la même position que le
    /// masque net (à dessiner avant lui).
    fn glow(&mut self, mask: &Mask, left: i32, top: i32, rgb: [u8; 3], alpha: f32, radius: f32) {
        if alpha <= 0.0 {
            return;
        }
        let r = radius.max(1.0).round() as u32;
        let (data, w, h) = blur(mask, r);
        let soft = Mask { data: &data, w, h };
        let (l, t) = (left - r as i32, top - r as i32);
        self.blit_mask(&soft, l, t, rgb, alpha.min(1.0), (0, w), None);
    }

    /// Conversion finale en octets BGRA, l'ordre que Windows attend.
    fn into_bgra(self) -> Vec<u8> {
        let to_u8 = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        self.pixels
            .iter()
            .flat_map(|p| [to_u8(p[2]), to_u8(p[1]), to_u8(p[0]), to_u8(p[3])])
            .collect()
    }
}

/// Flou d'un masque : deux passes de flou « boîte » de rayon `r`, en
/// horizontal puis en vertical (deux passes ≈ un flou gaussien). Le masque
/// est agrandi de `r` pixels de chaque côté pour que le halo déborde.
fn blur(mask: &Mask, r: u32) -> (Vec<u8>, u32, u32) {
    let (w, h) = (mask.w + 2 * r, mask.h + 2 * r);
    let mut buf = vec![0.0f32; (w * h) as usize];
    for y in 0..mask.h {
        for x in 0..mask.w {
            buf[((y + r) * w + x + r) as usize] = mask.data[(y * mask.w + x) as usize] as f32;
        }
    }
    let r = r as i32;
    let pass = |src: &[f32], horizontal: bool| -> Vec<f32> {
        let mut out = vec![0.0f32; src.len()];
        let n = (2 * r + 1) as f32;
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                let mut sum = 0.0;
                for k in -r..=r {
                    let (sx, sy) = if horizontal { (x + k, y) } else { (x, y + k) };
                    if sx >= 0 && sy >= 0 && sx < w as i32 && sy < h as i32 {
                        sum += src[(sy * w as i32 + sx) as usize];
                    }
                }
                out[(y * w as i32 + x) as usize] = sum / n;
            }
        }
        out
    };
    let mut once = pass(&pass(&buf, true), false);
    once = pass(&pass(&once, true), false);
    buf = once;
    (
        buf.iter()
            .map(|v| v.round().clamp(0.0, 255.0) as u8)
            .collect(),
        w,
        h,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widget::theme::{self, SystemColors, WidgetTheme};

    fn pal(light: bool) -> Palette {
        theme::palette(WidgetTheme::Classic, light, SystemColors::default())
    }

    /// Faux moteur de texte : chaque caractère est un bloc plein de 7 × 12.
    struct BlockText;

    impl TextRenderer for BlockText {
        fn measure(&self, text: &str) -> (u32, u32) {
            (text.chars().count() as u32 * 7, 12)
        }
        fn rasterize(&self, text: &str) -> (Vec<u8>, u32, u32) {
            let (w, h) = self.measure(text);
            (vec![255; (w * h) as usize], w, h)
        }
    }

    fn items() -> Vec<Item> {
        vec![
            Item {
                kind: DeviceKind::Headset,
                percent: 45,
                charging: false,
                connected: true,
                mic_muted: false,
            },
            Item {
                kind: DeviceKind::Mouse,
                percent: 100,
                charging: false,
                connected: true,
                mic_muted: false,
            },
        ]
    }

    /// Rendu immobile, avec la pastille `hovered` survolée.
    fn draw(items: &[Item], light: bool, scale: f32, hovered: Option<usize>) -> Frame {
        let looks: Vec<ChipLook> = items
            .iter()
            .enumerate()
            .map(|(i, item)| ChipLook::still(item, hovered == Some(i)))
            .collect();
        render(items, &looks, 20, &pal(light), scale, &BlockText)
    }

    #[test]
    fn une_pastille_par_appareil_sans_chevauchement() {
        let frame = draw(&items(), false, 1.0, None);
        assert_eq!(frame.chips.len(), 2);
        assert!(frame.chips[0].1 < frame.chips[1].0);
        assert_eq!(frame.bgra.len(), (frame.width * frame.height * 4) as usize);
        assert_eq!(frame.chip_at(frame.chips[1].0 + 1), Some(1));
        assert_eq!(frame.chip_at(-5), None);
    }

    #[test]
    fn le_widget_suit_l_echelle_de_l_ecran() {
        let small = draw(&items(), false, 1.0, None);
        let big = draw(&items(), false, 1.5, None);
        assert_eq!(small.height, 40);
        assert_eq!(big.height, 60);
        assert!(big.width > small.width);
    }

    #[test]
    fn les_couleurs_sont_bien_premultipliees() {
        for light in [false, true] {
            let frame = draw(&items(), light, 1.25, Some(0));
            for px in frame.bgra.chunks_exact(4) {
                assert!(px[0] <= px[3] && px[1] <= px[3] && px[2] <= px[3]);
            }
        }
    }

    #[test]
    fn le_survol_change_le_rendu() {
        let normal = draw(&items(), false, 1.0, None);
        let hovered = draw(&items(), false, 1.0, Some(0));
        assert_ne!(normal.bgra, hovered.bgra);
    }

    #[test]
    fn au_repos_ni_fond_ni_contour() {
        // Seuls le pictogramme, le texte et la jauge sont dessinés : les
        // coins de la pastille restent totalement transparents.
        let frame = draw(&items(), false, 1.0, None);
        let alpha = |x: u32, y: u32| frame.bgra[((y * frame.width + x) * 4 + 3) as usize];
        assert_eq!(alpha(1, 1), 0);
        assert_eq!(alpha(frame.width / 4, 0), 0);
        assert_eq!(alpha(frame.width / 4, frame.height - 1), 0);
    }

    /// Vrai si un pixel de la pastille `chip` a exactement la couleur `rgb`
    /// (pleine opacité).
    fn has_color(frame: &Frame, chip: usize, rgb: [u8; 3]) -> bool {
        let (a, b) = frame.chips[chip];
        (0..frame.height).any(|y| {
            (a.max(0) as u32..b as u32).any(|x| {
                let i = ((y * frame.width + x) * 4) as usize;
                frame.bgra[i..i + 4] == [rgb[2], rgb[1], rgb[0], 255]
            })
        })
    }

    #[test]
    fn l_eclair_apparait_quand_l_appareil_charge() {
        // 45 % sur un seuil de 20 : jauge jaune, donc le seul vert possible
        // est celui de l'éclair.
        let mut charging = items();
        charging[0].charging = true;
        for light in [false, true] {
            let green = icon::good_rgb(light);
            let idle = draw(&items(), light, 1.0, None);
            let busy = draw(&charging, light, 1.0, None);
            assert!(!has_color(&idle, 0, green));
            assert!(has_color(&busy, 0, green));
        }
    }

    #[test]
    fn l_eclair_elargit_la_pastille_sans_chevauchement() {
        // « 100 % » remplit déjà la largeur minimale : l'éclair doit
        // agrandir la pastille, sans toucher à sa voisine.
        let mut charging = items();
        charging[1].charging = true;
        let idle = draw(&items(), false, 1.25, None);
        let busy = draw(&charging, false, 1.25, None);
        let width = |f: &Frame, i: usize| f.chips[i].1 - f.chips[i].0;
        assert!(width(&busy, 1) > width(&idle, 1));
        assert_eq!(width(&busy, 0), width(&idle, 0));
        assert!(busy.chips[0].1 < busy.chips[1].0);
    }

    #[test]
    fn un_appareil_deconnecte_a_un_logo_rouge_sans_pourcentage() {
        let mut offline = items();
        offline[0].connected = false;
        for light in [false, true] {
            let on = draw(&items(), light, 1.0, None);
            let off = draw(&offline, light, 1.0, None);
            // Le logo rouge est là, la pastille est plus étroite (pas de
            // texte de 30 px minimum) et sa voisine n'a pas bougé de forme.
            assert!(has_color(&off, 0, pal(light).offline));
            assert!(!has_color(&on, 0, pal(light).offline));
            let width = |f: &Frame, i: usize| f.chips[i].1 - f.chips[i].0;
            assert!(width(&off, 0) < width(&on, 0));
            assert_eq!(width(&off, 1), width(&on, 1));
            // Ni jauge ni texte : aucune couleur de niveau (45 % = jaune).
            let level = icon::level_rgb(45, 20, light);
            assert!(has_color(&on, 0, level));
            assert!(!has_color(&off, 0, level));
        }
    }

    #[test]
    fn le_micro_coupe_ajoute_un_badge_rouge() {
        let mut muted = items();
        muted[0].mic_muted = true;
        for light in [false, true] {
            let red = icon::critical_rgb(light);
            let idle = draw(&items(), light, 1.0, None);
            let busy = draw(&muted, light, 1.0, None);
            // 45 % au-dessus du seuil : pas de rouge sans le badge.
            assert!(!has_color(&idle, 0, red));
            assert!(has_color(&busy, 0, red));
            assert_eq!(idle.width, busy.width);
        }
    }

    #[test]
    fn le_pictogramme_d_un_appareil_deconnecte_est_estompe() {
        let mut offline = items();
        offline[0].connected = false;
        let on = draw(&items(), false, 1.0, None);
        let off = draw(&offline, false, 1.0, None);
        // Pixel le plus opaque de la zone du pictogramme (8 à 28 px).
        let max_alpha = |f: &Frame| {
            (0..f.height)
                .flat_map(|y| (8..28).map(move |x| (x, y)))
                .map(|(x, y)| f.bgra[((y * f.width + x) * 4 + 3) as usize])
                .max()
                .unwrap()
        };
        assert!(max_alpha(&off) < max_alpha(&on) / 2 + 10);
    }

    #[test]
    fn sans_appareil_l_image_est_vide() {
        let frame = draw(&[], false, 1.0, None);
        assert_eq!((frame.width, frame.chips.len()), (0, 0));
    }

    #[test]
    fn le_pourcentage_a_une_espace_fine() {
        assert_eq!(percent_label(45), "45\u{202f}%");
        assert_eq!(percent_label(250), "100\u{202f}%");
    }

    #[test]
    fn le_survol_apparait_en_fondu() {
        let all = items();
        let mut look = ChipLook::still(&all[0], false);
        let alpha_at =
            |frame: &Frame| frame.bgra[((frame.height / 2) * frame.width + 2) as usize * 4 + 3];
        let rest = alpha_at(&render(&all, &[look], 20, &pal(false), 1.0, &BlockText));
        look.hover = 0.5;
        let half = alpha_at(&render(&all, &[look], 20, &pal(false), 1.0, &BlockText));
        look.hover = 1.0;
        let full = alpha_at(&render(&all, &[look], 20, &pal(false), 1.0, &BlockText));
        assert!(rest < half && half < full, "{rest} < {half} < {full}");
    }

    #[test]
    fn seuls_les_chiffres_qui_changent_roulent() {
        assert_eq!(common_prefix("39", "38"), 1);
        assert_eq!(common_prefix("39", "29"), 0);
        assert_eq!(common_prefix("99", "100"), 0);
        assert_eq!(common_prefix("7", "7"), 1);
    }

    #[test]
    fn le_roulement_change_le_rendu_puis_s_arrete() {
        let all = vec![Item {
            kind: DeviceKind::Mouse,
            percent: 38,
            charging: false,
            connected: true,
            mic_muted: false,
        }];
        let still = ChipLook::still(&all[0], false);
        let rolling = ChipLook {
            roll: Some(Roll {
                from: 39,
                progress: 0.5,
            }),
            ..still
        };
        let done = ChipLook {
            roll: Some(Roll {
                from: 39,
                progress: 1.0,
            }),
            ..still
        };
        let a = render(&all, &[still], 20, &pal(false), 1.0, &BlockText);
        let b = render(&all, &[rolling], 20, &pal(false), 1.0, &BlockText);
        let c = render(&all, &[done], 20, &pal(false), 1.0, &BlockText);
        assert_ne!(a.bgra, b.bgra);
        assert_eq!(a.bgra, c.bgra);
    }

    #[test]
    fn la_charge_haute_passe_en_orange() {
        // Une pastille en charge : orange dès 85 %, vert en dessous, et
        // jamais d'orange quand elle ne charge pas.
        let chip = |percent: u8, charging: bool| {
            vec![Item {
                kind: DeviceKind::Mouse,
                percent,
                charging,
                connected: true,
                mic_muted: false,
            }]
        };
        for light in [false, true] {
            let orange = pal(light).full;
            assert_eq!(orange, icon::full_charge_rgb(light));
            let green = icon::good_rgb(light);
            let at = |p, c| draw(&chip(p, c), light, 1.0, None);
            assert!(has_color(&at(85, true), 0, orange));
            assert!(has_color(&at(100, true), 0, orange));
            assert!(!has_color(&at(85, true), 0, green));
            assert!(!has_color(&at(84, true), 0, orange));
            assert!(has_color(&at(84, true), 0, green));
            assert!(!has_color(&at(95, false), 0, orange));
            // Les autres couleurs du thème restent bien différentes.
            assert_ne!(orange, icon::level_rgb(50, 20, light));
            assert_ne!(orange, icon::level_rgb(10, 20, light));
        }
    }

    #[test]
    fn le_reflet_de_charge_eclaircit_la_jauge() {
        let all = vec![Item {
            kind: DeviceKind::Mouse,
            percent: 80,
            charging: true,
            connected: true,
            mic_muted: false,
        }];
        let still = ChipLook::still(&all[0], false);
        let shine = ChipLook {
            sweep: Some(0.5),
            ..still
        };
        let a = render(&all, &[still], 20, &pal(false), 1.0, &BlockText);
        let b = render(&all, &[shine], 20, &pal(false), 1.0, &BlockText);
        assert_ne!(a.bgra, b.bgra);
        for px in b.bgra.chunks_exact(4) {
            assert!(px[0] <= px[3] && px[1] <= px[3] && px[2] <= px[3]);
        }
    }

    #[test]
    fn chaque_theme_change_le_rendu() {
        let system = SystemColors {
            accent: Some([0, 120, 212]),
            wallpaper: Some([230, 120, 40]),
        };
        let mut seen: Vec<Vec<u8>> = Vec::new();
        for t in [
            WidgetTheme::Classic,
            WidgetTheme::Accent,
            WidgetTheme::Neon,
            WidgetTheme::Mono,
            WidgetTheme::Wallpaper,
        ] {
            let p = theme::palette(t, false, system);
            let looks: Vec<ChipLook> = items().iter().map(|i| ChipLook::still(i, false)).collect();
            let frame = render(&items(), &looks, 20, &p, 1.0, &BlockText);
            for px in frame.bgra.chunks_exact(4) {
                assert!(px[0] <= px[3] && px[1] <= px[3] && px[2] <= px[3], "{t:?}");
            }
            assert!(
                !seen.contains(&frame.bgra),
                "{t:?} identique à un autre thème"
            );
            seen.push(frame.bgra);
        }
    }

    #[test]
    fn le_halo_neon_deborde_autour_de_la_jauge() {
        // Juste sous la jauge, le classique laisse le pixel vide ; le néon
        // l'éclaire un peu.
        let all = items();
        let looks: Vec<ChipLook> = all.iter().map(|i| ChipLook::still(i, false)).collect();
        let neon = theme::palette(WidgetTheme::Neon, false, SystemColors::default());
        let a = render(&all, &looks, 20, &pal(false), 1.0, &BlockText);
        let b = render(&all, &looks, 20, &neon, 1.0, &BlockText);
        let lit = |f: &Frame| f.bgra.chunks_exact(4).filter(|p| p[3] > 0).count();
        assert!(lit(&b) > lit(&a));
    }

    #[test]
    fn le_flou_garde_l_energie_au_centre() {
        let data = vec![255u8; 9];
        let mask = Mask {
            data: &data,
            w: 3,
            h: 3,
        };
        let (out, w, h) = blur(&mask, 2);
        assert_eq!((w, h), (7, 7));
        let center = out[(3 * w + 3) as usize];
        assert!(center > out[0] && center > 0);
    }
}
