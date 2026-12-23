//! Der Text allein auf durchsichtigem Grund, für die Vorschau. Darunter darf sich das Foto bewegen.

use image::{Rgb, RgbImage, Rgba, RgbaImage};
use kern::auswahl::Hintergrund;

use super::Satz;

impl Satz {
    /// Die Unschärfe hinter dem Text entsteht aus dem Bild darunter.
    pub fn braucht_bild(&self) -> bool {
        self.stil.hintergrund == Hintergrund::Unschaerfe
    }

    /// Text und Hintergrund, Farben schon mit der Deckkraft malgenommen. Über `unter` gelegt sieht
    /// das aus wie [`Satz::zeichnen`]. Braucht es kein Bild, zählt von `unter` nur die Größe.
    pub fn auflage(&self, unter: &RgbImage) -> RgbaImage {
        let (breite, hoehe) = unter.dimensions();
        // Der Unterschied zwischen Schwarz und Weiß verrät, wie viel durchscheint
        let auf = |grund: u8| {
            let mut bild = RgbImage::from_pixel(breite, hoehe, Rgb([grund; 3]));
            self.zeichnen(&mut bild);
            bild
        };
        let (schwarz, weiss) = (auf(0), auf(255));
        let gemalt = self.braucht_bild().then(|| {
            let mut bild = unter.clone();
            self.zeichnen(&mut bild);
            bild
        });
        RgbaImage::from_fn(breite, hoehe, |x, y| {
            let (dunkel, hell) = (schwarz.get_pixel(x, y).0, weiss.get_pixel(x, y).0);
            let durch = (0..3).map(|i| hell[i] - dunkel[i].min(hell[i])).max();
            let durch = durch.unwrap_or(0);
            let Some(gemalt) = &gemalt else {
                let [r, g, b] = dunkel;
                return Rgba([r, g, b, 255 - durch]);
            };
            let weich = self.weichgezeichnet(y as f32 + 0.5, hoehe as f32);
            let durch = f32::from(durch) / 255.0 * (1.0 - weich);
            if durch >= 1.0 {
                return Rgba([0; 4]);
            }
            let (neu, alt) = (gemalt.get_pixel(x, y).0, unter.get_pixel(x, y).0);
            let deckt = ((1.0 - durch) * 255.0).round();
            let durch = 1.0 - deckt / 255.0;
            let farbe = |i: usize| {
                let wert = f32::from(neu[i]) - f32::from(alt[i]) * durch;
                wert.round().clamp(0.0, deckt) as u8
            };
            Rgba([farbe(0), farbe(1), farbe(2), deckt as u8])
        })
    }
}

#[cfg(test)]
mod tests {
    use kern::auswahl::TextStil;

    use super::super::setzen;
    use super::*;

    #[test]
    fn aufgelegt_wie_gezeichnet() {
        let foto = RgbImage::from_fn(480, 300, |x, y| {
            Rgb([
                (x / 2) as u8,
                (y * 5 / 6) as u8,
                ((x * 7 + y * 3) % 256) as u8,
            ])
        });
        for hintergrund in [
            Hintergrund::Ohne,
            Hintergrund::Schatten,
            Hintergrund::Verlauf,
            Hintergrund::Unschaerfe,
            Hintergrund::Kasten,
        ] {
            let stil = TextStil {
                hintergrund,
                staerke: 60,
                ..TextStil::default()
            };
            let satz = setzen("4. September 2025\nAm Meer", &stil, [0.5, 1.0], 1.6);
            let mut soll = foto.clone();
            satz.zeichnen(&mut soll);
            let auflage = satz.auflage(&foto);
            let mut gedeckt = 0;
            for (x, y, oben) in auflage.enumerate_pixels() {
                let [r, g, b, a] = oben.0;
                gedeckt += u32::from(a > 0);
                for (i, farbe) in [r, g, b].into_iter().enumerate() {
                    let unten = f32::from(foto.get_pixel(x, y).0[i]);
                    let ist = f32::from(farbe) + unten * (1.0 - f32::from(a) / 255.0);
                    let um = (ist - f32::from(soll.get_pixel(x, y).0[i])).abs();
                    assert!(um <= 3.0, "{hintergrund:?} bei {x}, {y}: {um}");
                }
            }
            assert!(gedeckt > 500, "{hintergrund:?}");
        }
    }
}
