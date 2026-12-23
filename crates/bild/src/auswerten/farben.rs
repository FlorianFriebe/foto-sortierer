//! Farben aus dem Foto für die Farbauswahl, gerechnet wie `fotoF` im Prototyp.

use image::RgbImage;

const SEITE: u32 = 36;
const HOECHSTENS: usize = 7;
/// So weit müssen zwei Farben mindestens auseinanderliegen.
const ABSTAND: f32 = 52.0;

/// Bis zu sieben deutlich verschiedene Farben, die häufigste zuerst.
pub fn farben(bild: &RgbImage) -> Vec<[u8; 3]> {
    let klein = crate::groesse::verkleinert(bild, (SEITE, SEITE));
    // Ähnliche Farben zusammenzählen: je Kanal acht Stufen
    let mut gruppen: Vec<(usize, [f32; 3], f32)> = Vec::new();
    for punkt in klein.pixels() {
        let [r, g, b] = punkt.0.map(|w| usize::from(w >> 5));
        let kennung = r << 6 | g << 3 | b;
        let werte = punkt.0.map(f32::from);
        match gruppen.iter_mut().find(|(k, ..)| *k == kennung) {
            Some((_, summe, anzahl)) => {
                summe.iter_mut().zip(werte).for_each(|(s, w)| *s += w);
                *anzahl += 1.0;
            }
            None => gruppen.push((kennung, werte, 1.0)),
        }
    }
    gruppen.sort_by(|a, b| b.2.total_cmp(&a.2));
    let mut liste: Vec<[f32; 3]> = Vec::new();
    for (_, summe, anzahl) in gruppen {
        let farbe = summe.map(|s| s / anzahl);
        let abstand = |andere: &[f32; 3]| {
            let quadrate = farbe.iter().zip(andere).map(|(a, b)| (a - b).powi(2));
            quadrate.sum::<f32>().sqrt()
        };
        if liste.iter().all(|andere| abstand(andere) > ABSTAND) {
            liste.push(farbe);
        }
        if liste.len() == HOECHSTENS {
            break;
        }
    }
    liste
        .into_iter()
        .map(|f| f.map(|w| w.round() as u8))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    #[test]
    fn haeufigste_zuerst_und_nur_verschiedene() {
        let bild = RgbImage::from_fn(360, 360, |x, _| match x {
            0..200 => Rgb([30, 60, 120]),
            200..300 => Rgb([240, 200, 40]),
            // zu nah an der ersten
            _ => Rgb([40, 70, 130]),
        });
        let f = farben(&bild);
        assert_eq!(f[0], [30, 60, 120]);
        let gelb = f[1]
            .iter()
            .zip([240_u8, 200, 40])
            .all(|(a, b)| a.abs_diff(b) <= 2);
        assert!(gelb, "{f:?}");
        let nah = f.iter().filter(|f| f[2] > 110 && f[0] < 60).count();
        assert_eq!(nah, 1, "{f:?}");
    }

    #[test]
    fn hoechstens_sieben() {
        let bild = RgbImage::from_fn(360, 360, |x, y| {
            Rgb([(x / 90 * 80) as u8, (y / 90 * 80) as u8, 128])
        });
        assert_eq!(farben(&bild).len(), 7);
        let grau = RgbImage::from_pixel(1, 1, Rgb([90; 3]));
        assert_eq!(farben(&grau), [[90; 3]]);
    }
}
