//! Dessin de l'icône du tray : un carré coloré avec le pourcentage dedans.
//!
//! On dessine nous-mêmes les pixels (32×32, RGBA) avec une mini police de
//! chiffres 3×5. Pas besoin de bibliothèque graphique ni de fichiers d'images :
//! ça reste léger et l'icône est régénérée à chaque lecture.
//!
//! Windows affiche les icônes du tray en 16×16 à 100 % d'échelle, en 32×32
//! à 200 %. On fournit du 32×32 et Windows réduit si besoin.

pub const SIZE: u32 = 32;

/// Couleurs de fond (R, G, B).
const GREEN: [u8; 3] = [46, 160, 67];
const ORANGE: [u8; 3] = [219, 130, 17];
const RED: [u8; 3] = [207, 34, 46];
const GREY: [u8; 3] = [110, 118, 129];
const WHITE: [u8; 3] = [255, 255, 255];

/// Police de chiffres 3 colonnes × 5 lignes. Chaque ligne est codée sur 3 bits,
/// le bit de gauche étant la colonne de gauche. Ex. le « 1 » : `010`, `110`, `010`…
const DIGITS: [[u8; 5]; 10] = [
    [0b111, 0b101, 0b101, 0b101, 0b111], // 0
    [0b010, 0b110, 0b010, 0b010, 0b111], // 1
    [0b111, 0b001, 0b111, 0b100, 0b111], // 2
    [0b111, 0b001, 0b111, 0b001, 0b111], // 3
    [0b101, 0b101, 0b111, 0b001, 0b001], // 4
    [0b111, 0b100, 0b111, 0b001, 0b111], // 5
    [0b111, 0b100, 0b111, 0b101, 0b111], // 6
    [0b111, 0b001, 0b001, 0b001, 0b001], // 7
    [0b111, 0b101, 0b111, 0b101, 0b111], // 8
    [0b111, 0b101, 0b111, 0b001, 0b111], // 9
];
/// Un tiret, affiché quand aucun appareil n'est trouvé.
const DASH: [u8; 5] = [0b000, 0b000, 0b111, 0b000, 0b000];

/// Couleur de fond selon le niveau et le seuil d'alerte choisi.
fn background(percent: Option<u8>, low_threshold: u8) -> [u8; 3] {
    match percent {
        None => GREY,
        Some(p) if p <= low_threshold => RED,
        Some(p) if p <= 50 => ORANGE,
        Some(_) => GREEN,
    }
}

/// Icône grise avec un tiret, affichée avant la première lecture.
pub fn placeholder() -> Vec<u8> {
    render(None, 0)
}

/// Renvoie les pixels RGBA (32 × 32 × 4 octets) de l'icône.
pub fn render(percent: Option<u8>, low_threshold: u8) -> Vec<u8> {
    let mut pixels = vec![0u8; (SIZE * SIZE * 4) as usize];
    let bg = background(percent, low_threshold);

    // Fond : carré aux coins arrondis (on laisse transparents les pixels
    // trop loin du centre de chaque coin).
    let radius = 6i32;
    for y in 0..SIZE as i32 {
        for x in 0..SIZE as i32 {
            let cx = x.clamp(radius, SIZE as i32 - 1 - radius);
            let cy = y.clamp(radius, SIZE as i32 - 1 - radius);
            let (dx, dy) = (x - cx, y - cy);
            if dx * dx + dy * dy <= radius * radius {
                put(&mut pixels, x, y, bg);
            }
        }
    }

    // Texte : « 87 », « 100 » ou « - ».
    let glyphs: Vec<[u8; 5]> = match percent {
        None => vec![DASH],
        Some(p) => p
            .min(100)
            .to_string()
            .bytes()
            .map(|b| DIGITS[(b - b'0') as usize])
            .collect(),
    };
    // Deux chiffres : pixels de 4×4 (12×20 par chiffre). Trois chiffres
    // (« 100 ») : on réduit à 3×3 pour que ça rentre.
    let (scale, gap) = if glyphs.len() >= 3 { (3, 1) } else { (4, 2) };
    let glyph_w = 3 * scale;
    let text_w = glyphs.len() as i32 * glyph_w + (glyphs.len() as i32 - 1) * gap;
    let text_h = 5 * scale;
    let left = (SIZE as i32 - text_w) / 2;
    let top = (SIZE as i32 - text_h) / 2;

    for (i, glyph) in glyphs.iter().enumerate() {
        let gx = left + i as i32 * (glyph_w + gap);
        for (row, bits) in glyph.iter().enumerate() {
            for col in 0..3 {
                if bits & (0b100 >> col) != 0 {
                    fill(
                        &mut pixels,
                        gx + col * scale,
                        top + row as i32 * scale,
                        scale,
                        WHITE,
                    );
                }
            }
        }
    }
    pixels
}

fn put(pixels: &mut [u8], x: i32, y: i32, rgb: [u8; 3]) {
    if x < 0 || y < 0 || x >= SIZE as i32 || y >= SIZE as i32 {
        return;
    }
    let i = ((y as u32 * SIZE + x as u32) * 4) as usize;
    pixels[i..i + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
}

fn fill(pixels: &mut [u8], x: i32, y: i32, size: i32, rgb: [u8; 3]) {
    for dy in 0..size {
        for dx in 0..size {
            put(pixels, x + dx, y + dy, rgb);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn l_icone_fait_32x32_en_rgba() {
        assert_eq!(render(Some(87), 20).len(), 32 * 32 * 4);
        assert_eq!(render(Some(100), 20).len(), 32 * 32 * 4);
        assert_eq!(render(None, 20).len(), 32 * 32 * 4);
    }

    #[test]
    fn la_couleur_suit_le_niveau() {
        assert_eq!(background(Some(15), 20), RED);
        assert_eq!(background(Some(40), 20), ORANGE);
        assert_eq!(background(Some(90), 20), GREEN);
        assert_eq!(background(None, 20), GREY);
    }
}
