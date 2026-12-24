//! Zusätze zum Anzeigen. Drehen und Zuschneiden macht die Grafikkarte, alles andere entsteht hier.

use image::{RgbImage, imageops};
use kern::auswahl::{Bearbeitung, Licht, Rahmen};
use kern::zuschnitt::lage;

use crate::licht::{self, Tonwerte};
use crate::rand::hintergrund;
use crate::rechnen::ausschneiden;

/// Breite des Randes. Er ist weich, mehr sieht man ihm nicht an.
const RAND: f32 = 160.0;
/// So lang ist die längere Seite des Fotos etwa auf dem Bildschirm.
const GEZEIGT: f32 = 900.0;

/// Ob das Licht überhaupt etwas ändert.
pub fn neutral(licht: &Licht) -> bool {
    *licht == Licht::default()
}

/// Das ganze Foto mit Licht und Farbe.
pub fn belichtet(foto: &RgbImage, licht: &Licht) -> RgbImage {
    let mut bild = foto.clone();
    licht::anwenden(&mut bild, licht, Tonwerte::fuer(foto, licht));
    bild
}

/// Das nächste Foto hinter dem, das gerade dran ist: blass, mit `weich` auch unscharf.
pub fn dahinter(foto: &RgbImage, saettigung: f32, weich: bool) -> RgbImage {
    let mut bild = if weich {
        let seite = foto.width().max(foto.height()) as f32;
        imageops::fast_blur(foto, 3.0 * seite / GEZEIGT)
    } else {
        foto.clone()
    };
    for punkt in bild.pixels_mut() {
        let [r, g, b] = punkt.0.map(f32::from);
        let grau = 0.213 * r + 0.715 * g + 0.072 * b;
        punkt.0 = [r, g, b].map(|w| (grau + (w - grau) * saettigung + 0.5) as u8);
    }
    bild
}

/// Was bei „Ganz“ neben dem Foto liegt, in der Form des fertigen Bildes. `groesse` ist die des
/// Fotos in der Datei. `None`, wenn kein Rand bleibt.
pub fn rand(
    foto: &RgbImage,
    groesse: (u32, u32),
    bearbeitung: &Bearbeitung,
    rahmen: &Rahmen,
) -> Option<RgbImage> {
    let zuschnitt = lage(groesse, bearbeitung, rahmen);
    if !zuschnitt.ganz {
        return None;
    }
    let ganz = |wert: f32| (wert.round() as u32).max(1);
    let [_, _, breite, hoehe] = zuschnitt.foto_im_bild();
    let hoch = RAND / zuschnitt.verhaeltnis;
    let mut innen = ausschneiden(foto, &zuschnitt, (ganz(RAND * breite), ganz(hoch * hoehe)));
    licht::anwenden(&mut innen, &bearbeitung.licht, Tonwerte::aus(foto));
    let ziel = (ganz(RAND), ganz(hoch));
    Some(hintergrund(&innen, ziel, bearbeitung.rand))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;
    use kern::auswahl::{Lage, Rand};

    fn streifen() -> RgbImage {
        RgbImage::from_fn(360, 240, |x, _| {
            Rgb(if x < 180 {
                [220, 40, 40]
            } else {
                [40, 60, 200]
            })
        })
    }

    #[test]
    fn dahinter_ist_blasser_und_weicher() {
        let foto = streifen();
        let (scharf, weich) = (dahinter(&foto, 0.35, false), dahinter(&foto, 0.35, true));
        let bunt = |p: &Rgb<u8>| p.0.iter().max().unwrap() - p.0.iter().min().unwrap();
        assert!(bunt(scharf.get_pixel(20, 20)) < bunt(foto.get_pixel(20, 20)) / 2);
        let sprung = |b: &RgbImage| b.get_pixel(179, 9)[0].abs_diff(b.get_pixel(180, 9)[0]);
        assert!(sprung(&weich) < sprung(&scharf) / 2);
    }

    #[test]
    fn rand_nur_bei_ganz_und_in_der_form_des_bildes() {
        let rahmen = Rahmen::default();
        let mut b = Bearbeitung::default();
        assert!(rand(&streifen(), (3000, 2000), &b, &rahmen).is_none());
        b.lage = Lage::Ganz;
        b.rand = Rand::Weiss;
        let weiss = rand(&streifen(), (3000, 2000), &b, &rahmen).unwrap();
        assert_eq!(weiss.dimensions(), (160, 90));
        assert_eq!(weiss.get_pixel(3, 3).0, [255; 3]);
    }
}
