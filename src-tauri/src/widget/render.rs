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
//! Un appareil en charge reçoit un petit éclair vert juste après son
//! pourcentage (le même que dans le tray), et la jauge s'allonge sous
//! l'ensemble « chiffre + éclair ».
//!
//! Les pastilles reprennent le style des boutons de la barre des tâches de
//! Windows 11 (météo, langue, « ^ ») : au repos, ni fond ni contour, le
//! contenu flotte sur la barre ; au survol, un fond discret aux coins de
//! 4 px avec un liseré à peine visible, plus clair en haut (le « relief »
//! des contrôles Fluent).

use crate::icon;
use crate::sources::DeviceKind;

/// Un appareil tel que le widget l'affiche.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub kind: DeviceKind,
    pub percent: u8,
    /// La source affirme qu'il charge : on ajoute l'éclair.
    pub charging: bool,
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
}

/// Taille de police du pourcentage à 100 %, en pixels.
pub const FONT_PX: f32 = 13.0;

/// Couleurs d'une pastille survolée, selon le thème de la barre. Valeurs
/// des jetons Fluent de Windows 11 (`SubtleFillColorSecondary`,
/// `ControlStrokeColorDefault`…), celles qu'utilise la barre des tâches.
struct Glass {
    /// Fond au survol.
    hover: ([u8; 3], f32),
    /// Liseré au survol : opacité en haut, puis sur le reste du contour.
    border: [u8; 3],
    border_top: f32,
    border_rest: f32,
    track_alpha: f32,
}

const GLASS_DARK: Glass = Glass {
    hover: ([255, 255, 255], 0.06),
    border: [255, 255, 255],
    border_top: 0.09,
    border_rest: 0.04,
    track_alpha: 0.20,
};

const GLASS_LIGHT: Glass = Glass {
    hover: ([255, 255, 255], 0.70),
    border: [0, 0, 0],
    border_top: 0.04,
    border_rest: 0.08,
    track_alpha: 0.15,
};

/// Texte affiché pour un pourcentage. L'espace avant « % » est une espace
/// fine insécable, comme en typographie française.
pub fn percent_label(percent: u8) -> String {
    format!("{}\u{202f}%", percent.min(100))
}

/// Dessine le widget. `scale` vaut 1,0 à 100 %, 1,5 à 150 %…
pub fn render(
    items: &[Item],
    low_threshold: u8,
    light_taskbar: bool,
    scale: f32,
    hovered: Option<usize>,
    text: &impl TextRenderer,
) -> Frame {
    use metrics::*;
    let px = |v: f32| (v * scale).round();
    let glass = if light_taskbar {
        &GLASS_LIGHT
    } else {
        &GLASS_DARK
    };
    let fg = icon::foreground(light_taskbar);

    // 1. Mise en page : largeur de chaque pastille selon son texte (et son
    //    éclair s'il charge). La jauge fera toute cette largeur.
    let labels: Vec<String> = items.iter().map(|i| percent_label(i.percent)).collect();
    let text_widths: Vec<f32> = labels
        .iter()
        .zip(items)
        .map(|(l, item)| {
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
        // Au repos, rien : comme les autres boutons de la barre. Au survol,
        // un fond discret et un liseré d'un pixel, dont l'opacité glisse du
        // haut vers le bas (lumière qui vient d'en haut, à la Fluent).
        if hovered == Some(i) {
            let (fill, alpha) = glass.hover;
            canvas.fill(fill, alpha, |px_x, px_y| {
                icon::coverage(
                    icon::round_rect_sdf(px_x - cx, px_y - cy, w / 2.0, h / 2.0, r),
                    0.0,
                )
            });
            let line = scale.max(1.0);
            canvas.fill(glass.border, 1.0, |px_x, px_y| {
                let d = icon::round_rect_sdf(
                    px_x - cx,
                    px_y - cy,
                    w / 2.0 - line / 2.0,
                    h / 2.0 - line / 2.0,
                    r,
                );
                // 0 en haut, 1 dès le tiers de la hauteur.
                let t = (px_y / (h / 3.0)).clamp(0.0, 1.0);
                let alpha = glass.border_top + (glass.border_rest - glass.border_top) * t;
                icon::coverage(d.abs(), line / 2.0) * alpha
            });
        }

        // Pictogramme, centré verticalement.
        let icon_size = px(ICON) as u32;
        let icon_x = (x + px(PAD_LEFT)) as i32;
        let icon_y = ((h - icon_size as f32) / 2.0).round() as i32;
        let picto = icon::pictogram_image(item.kind, icon_size, light_taskbar);
        canvas.blit_rgba(&picto, icon_size, icon_x, icon_y);

        // Pourcentage, puis la jauge en dessous ; le bloc est centré verticalement.
        let (mask, mask_w, mask_h) = text.rasterize(&labels[i]);
        let bar_h = px(BAR_HEIGHT).max(2.0);
        let block_h = mask_h as f32 + px(BAR_GAP) + bar_h;
        let text_x = (x + px(PAD_LEFT) + px(ICON) + px(ICON_GAP)) as i32;
        let text_y = ((h - block_h) / 2.0).round() as i32;
        let level = icon::level_rgb(item.percent, low_threshold, light_taskbar);
        // Sous le seuil, le chiffre passe aussi dans la couleur d'alerte.
        let text_color = if item.percent <= low_threshold {
            level
        } else {
            fg
        };
        canvas.blit_mask(&mask, mask_w, mask_h, text_x, text_y, text_color);

        // Éclair de charge, vert, centré sur la hauteur du chiffre.
        if item.charging {
            let bolt_h = bolt_height(mask_h, scale);
            let left = text_x as f32 + mask_w as f32 + px(BOLT_GAP);
            let top = text_y as f32 + (mask_h as f32 - bolt_h) / 2.0;
            let good = icon::good_rgb(light_taskbar);
            canvas.fill(good, 1.0, icon::bolt_coverage(left, top, bolt_h));
        }

        let bar_w = text_widths[i];
        let bar_top = text_y as f32 + mask_h as f32 + px(BAR_GAP);
        let bar_left = text_x as f32;
        let filled = bar_w * item.percent.min(100) as f32 / 100.0;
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
        canvas.fill(fg, glass.track_alpha, bar(bar_left, bar_left + bar_w));
        if item.percent > 0 {
            canvas.fill(level, 1.0, bar(bar_left, bar_left + filled));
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

    /// Remplit avec `rgb` à l'opacité `alpha` × la couverture de chaque pixel.
    fn fill(&mut self, rgb: [u8; 3], alpha: f32, cover: impl Fn(f32, f32) -> f32) {
        for y in 0..self.height as i32 {
            for x in 0..self.width as i32 {
                let a = cover(x as f32 + 0.5, y as f32 + 0.5);
                self.over(x, y, rgb, a * alpha);
            }
        }
    }

    /// Copie une image RGBA (non prémultipliée) carrée de côté `size`.
    fn blit_rgba(&mut self, rgba: &[u8], size: u32, left: i32, top: i32) {
        for (i, px) in rgba.chunks_exact(4).enumerate() {
            let (x, y) = ((i as u32 % size) as i32, (i as u32 / size) as i32);
            self.over(
                left + x,
                top + y,
                [px[0], px[1], px[2]],
                px[3] as f32 / 255.0,
            );
        }
    }

    /// Peint `rgb` à travers un masque de couverture (le texte).
    fn blit_mask(&mut self, mask: &[u8], w: u32, h: u32, left: i32, top: i32, rgb: [u8; 3]) {
        for y in 0..h {
            for x in 0..w {
                let a = mask[(y * w + x) as usize] as f32 / 255.0;
                self.over(left + x as i32, top + y as i32, rgb, a);
            }
        }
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

#[cfg(test)]
mod tests {
    use super::*;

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
            },
            Item {
                kind: DeviceKind::Mouse,
                percent: 100,
                charging: false,
            },
        ]
    }

    #[test]
    fn une_pastille_par_appareil_sans_chevauchement() {
        let frame = render(&items(), 20, false, 1.0, None, &BlockText);
        assert_eq!(frame.chips.len(), 2);
        assert!(frame.chips[0].1 < frame.chips[1].0);
        assert_eq!(frame.bgra.len(), (frame.width * frame.height * 4) as usize);
        assert_eq!(frame.chip_at(frame.chips[1].0 + 1), Some(1));
        assert_eq!(frame.chip_at(-5), None);
    }

    #[test]
    fn le_widget_suit_l_echelle_de_l_ecran() {
        let small = render(&items(), 20, false, 1.0, None, &BlockText);
        let big = render(&items(), 20, false, 1.5, None, &BlockText);
        assert_eq!(small.height, 40);
        assert_eq!(big.height, 60);
        assert!(big.width > small.width);
    }

    #[test]
    fn les_couleurs_sont_bien_premultipliees() {
        for light in [false, true] {
            let frame = render(&items(), 20, light, 1.25, Some(0), &BlockText);
            for px in frame.bgra.chunks_exact(4) {
                assert!(px[0] <= px[3] && px[1] <= px[3] && px[2] <= px[3]);
            }
        }
    }

    #[test]
    fn le_survol_change_le_rendu() {
        let normal = render(&items(), 20, false, 1.0, None, &BlockText);
        let hovered = render(&items(), 20, false, 1.0, Some(0), &BlockText);
        assert_ne!(normal.bgra, hovered.bgra);
    }

    #[test]
    fn au_repos_ni_fond_ni_contour() {
        // Seuls le pictogramme, le texte et la jauge sont dessinés : les
        // coins de la pastille restent totalement transparents.
        let frame = render(&items(), 20, false, 1.0, None, &BlockText);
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
            let idle = render(&items(), 20, light, 1.0, None, &BlockText);
            let busy = render(&charging, 20, light, 1.0, None, &BlockText);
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
        let idle = render(&items(), 20, false, 1.25, None, &BlockText);
        let busy = render(&charging, 20, false, 1.25, None, &BlockText);
        let width = |f: &Frame, i: usize| f.chips[i].1 - f.chips[i].0;
        assert!(width(&busy, 1) > width(&idle, 1));
        assert_eq!(width(&busy, 0), width(&idle, 0));
        assert!(busy.chips[0].1 < busy.chips[1].0);
    }

    #[test]
    fn sans_appareil_l_image_est_vide() {
        let frame = render(&[], 20, false, 1.0, None, &BlockText);
        assert_eq!((frame.width, frame.chips.len()), (0, 0));
    }

    #[test]
    fn le_pourcentage_a_une_espace_fine() {
        assert_eq!(percent_label(45), "45\u{202f}%");
        assert_eq!(percent_label(250), "100\u{202f}%");
    }
}
