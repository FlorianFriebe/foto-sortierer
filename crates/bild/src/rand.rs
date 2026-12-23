//! Rand bei „Ganz“: was neben dem Foto zu sehen ist.

use image::{Rgb, RgbImage, imageops};
use kern::auswahl::Rand;

use crate::groesse::verkleinert;

/// Breite, in der die Unschärfe gerechnet wird. Mehr sieht man ihr nicht an.
const BREITE: u32 = 160;

/// Fläche in der Größe `ziel`, auf die das Foto danach gelegt wird.
pub(crate) fn hintergrund(foto: &RgbImage, ziel: (u32, u32), rand: Rand) -> RgbImage {
    let flaeche = |farbe| RgbImage::from_pixel(ziel.0, ziel.1, Rgb(farbe));
    match rand {
        Rand::Schwarz => flaeche([0; 3]),
        Rand::Weiss => flaeche([255; 3]),
        Rand::Fotofarbe => flaeche(fotofarbe(&fuellend(foto, ziel))),
        Rand::Unscharf(staerke) => unscharf(&fuellend(foto, ziel), ziel, staerke),
    }
}

/// Kleine Fassung des Fotos, die das Seitenverhältnis des Ziels ganz ausfüllt.
fn fuellend(foto: &RgbImage, ziel: (u32, u32)) -> RgbImage {
    let hoehe = (BREITE as f32 * ziel.1 as f32 / ziel.0.max(1) as f32).round();
    let hoehe = hoehe.max(1.0) as u32;
    let (b, h) = (foto.width() as f32, foto.height() as f32);
    let faktor = (BREITE as f32 / b).max(hoehe as f32 / h);
    let gross = |x: f32, mindestens: u32| ((x * faktor).ceil() as u32).max(mindestens);
    let klein = verkleinert(foto, (gross(b, BREITE), gross(h, hoehe)));
    let (x, y) = ((klein.width() - BREITE) / 2, (klein.height() - hoehe) / 2);
    imageops::crop_imm(&klein, x, y, BREITE, hoehe).to_image()
}

/// Von 0 % (kaum) bis 100 % (sehr weich), leicht abgedunkelt, damit das Foto davor hervortritt.
fn unscharf(klein: &RgbImage, ziel: (u32, u32), staerke: u8) -> RgbImage {
    let t = f32::from(staerke.min(100)) / 100.0;
    let weite = BREITE as f32 * 0.004 * 16_f32.powf(t);
    let mut weich = imageops::blur(klein, weite);
    let dunkler = 0.86 - 0.14 * t;
    for wert in weich.iter_mut() {
        *wert = (f32::from(*wert) * dunkler).round() as u8;
    }
    verkleinert(&weich, ziel)
}

/// Durchschnitt des Fotos, etwas blasser und dunkler, damit er ruhig wirkt.
fn fotofarbe(klein: &RgbImage) -> [u8; 3] {
    let mut summe = [0_u64; 3];
    for punkt in klein.pixels() {
        summe
            .iter_mut()
            .zip(punkt.0)
            .for_each(|(s, w)| *s += u64::from(w));
    }
    let anzahl = klein.pixels().len().max(1) as f32;
    let farbe = summe.map(|s| s as f32 / anzahl);
    let grau = farbe.iter().sum::<f32>() / 3.0;
    farbe.map(|w| ((grau + (w - grau) * 0.8) * 0.82).round() as u8)
}
