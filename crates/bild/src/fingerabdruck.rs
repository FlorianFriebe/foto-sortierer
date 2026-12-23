//! Fingerabdruck eines Fotos: 64 Bit, die fast gleich bleiben, wenn das Motiv gleich bleibt.
//! Verglichen wird er in `kern::gruppen`.

use image::RgbImage;

use crate::groesse::winzig;

/// 9 × 8 Graustufen, je Zeile acht Vergleiche „heller als rechts daneben“. Ein Vorschaubild reicht.
pub fn fingerabdruck(bild: &RgbImage) -> u64 {
    let klein = winzig(bild, (9, 8));
    let grau = |x: u32, y: u32| {
        let [r, g, b] = klein.get_pixel(x, y).0.map(u32::from);
        r * 299 + g * 587 + b * 114
    };
    (0..8)
        .flat_map(|y| (0..8).map(move |x| (x, y)))
        .fold(0, |abdruck, (x, y)| {
            abdruck << 1 | u64::from(grau(x, y) > grau(x + 1, y))
        })
}
