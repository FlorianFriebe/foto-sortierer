//! Die Farben, aus denen ein Foto vor allem besteht, für die Farbauswahl (N23).

use image::RgbImage;
use kern::auswahl::Farbe;

/// So viele Farben kommen höchstens heraus.
pub const HOECHSTENS: usize = 7;
/// Das Foto wird dafür auf so viele Punkte je Seite verkleinert, wie im Prototyp.
const SEITE: usize = 36;
/// Näher liegen zwei Farben nie beieinander, als Abstand in Rot, Grün und Blau.
const ABSTAND: f32 = 52.0;

/// Häufigste zuerst. Ein Vorschaubild reicht.
pub fn hauptfarben(bild: &RgbImage) -> Vec<Farbe> {
    // Je Gruppe ähnlicher Farben: Summen und Anzahl
    let mut gruppen: Vec<(Farbe, [u32; 4])> = Vec::new();
    for punkt in verkleinert(bild) {
        let art = punkt.map(|wert| wert >> 5);
        let stelle = gruppen.iter().position(|(a, _)| *a == art);
        let stelle = stelle.unwrap_or_else(|| {
            gruppen.push((art, [0; 4]));
            gruppen.len() - 1
        });
        let summe = &mut gruppen[stelle].1;
        for (summe, wert) in summe.iter_mut().zip(punkt) {
            *summe += u32::from(wert);
        }
        summe[3] += 1;
    }
    gruppen.sort_by_key(|(_, summe)| std::cmp::Reverse(summe[3]));
    let mut farben: Vec<[f32; 3]> = Vec::new();
    for (_, [r, g, b, anzahl]) in gruppen {
        let farbe = [r, g, b].map(|summe| summe as f32 / anzahl as f32);
        let weit = |andere: &[f32; 3]| {
            let quadrate = andere.iter().zip(farbe).map(|(a, b)| (a - b) * (a - b));
            quadrate.sum::<f32>().sqrt() > ABSTAND
        };
        if farben.iter().all(weit) {
            farben.push(farbe);
        }
        if farben.len() == HOECHSTENS {
            break;
        }
    }
    let gerundet = farben.into_iter().map(|f| f.map(|wert| wert.round() as u8));
    gerundet.collect()
}

/// Mittelt das Foto auf höchstens [`SEITE`] mal [`SEITE`] Punkte.
fn verkleinert(bild: &RgbImage) -> Vec<Farbe> {
    let (breite, hoehe) = (bild.width() as usize, bild.height() as usize);
    let mut felder = vec![[0_u32; 4]; SEITE * SEITE];
    for (i, punkt) in bild.as_raw().as_chunks::<3>().0.iter().enumerate() {
        let (x, y) = (i % breite, i / breite);
        let feld = &mut felder[y * SEITE / hoehe * SEITE + x * SEITE / breite];
        for (summe, wert) in feld.iter_mut().zip(punkt) {
            *summe += u32::from(*wert);
        }
        feld[3] += 1;
    }
    let belegt = felder.into_iter().filter(|feld| feld[3] > 0);
    belegt
        .map(|[r, g, b, anzahl]| [r, g, b].map(|summe| ((summe + anzahl / 2) / anzahl) as u8))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    #[test]
    fn haeufigste_farbe_zuerst_und_aehnliches_nur_einmal() {
        let bild = RgbImage::from_fn(360, 240, |x, _| {
            Rgb(match x {
                0..200 => [200, 30, 30],
                // zu nah am Rot
                200..230 => [230, 40, 40],
                230..320 => [20, 40, 200],
                _ => [250, 250, 250],
            })
        });
        let farben = hauptfarben(&bild);
        assert_eq!(farben[..2], [[200, 30, 30], [20, 40, 200]]);
        assert!(farben.contains(&[250, 250, 250]));
        assert!(!farben.contains(&[230, 40, 40]));
    }

    #[test]
    fn auch_winzige_und_leere_bilder() {
        assert!(hauptfarben(&RgbImage::new(0, 0)).is_empty());
        let klein = RgbImage::from_pixel(2, 1, Rgb([9, 8, 7]));
        assert_eq!(hauptfarben(&klein), [[9, 8, 7]]);
        let bunt = RgbImage::from_fn(90, 90, |x, y| {
            Rgb([(x / 18 * 60) as u8, (y / 18 * 60) as u8, 90])
        });
        assert_eq!(hauptfarben(&bunt).len(), HOECHSTENS);
    }

    /// Der Prototyp verkleinert mit dem Browser. Dabei kommen dieselben vier Farben heraus, bis auf
    /// höchstens zwei von 255 Stufen.
    #[test]
    fn dieselben_farben_wie_im_prototyp() {
        let pfad = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../docs/design/prototyp/bilder/nebel.jpg"
        );
        let farben = hauptfarben(&image::open(pfad).unwrap().into_rgb8());
        let soll = [
            [0xae, 0x8c, 0x93],
            [0x13, 0x1a, 0x2d],
            [0x56, 0x54, 0x75],
            [0xea, 0xcf, 0xb1],
        ];
        for (soll, ist) in soll.iter().zip(&farben) {
            let nah = soll
                .iter()
                .zip(ist)
                .all(|(a, b): (&u8, &u8)| a.abs_diff(*b) <= 2);
            assert!(nah, "{farben:?}");
        }
        assert!((4..=5).contains(&farben.len()), "{farben:?}");
    }
}
