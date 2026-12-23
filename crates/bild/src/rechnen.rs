//! Der eine Rechenweg vom Foto zum fertigen Bild, für Vorschau und Datei gleich:
//! drehen, begradigen, zuschneiden, verkleinern, Licht, Rand.
//!
//! Das Licht kommt erst nach dem Verkleinern, damit nur die Punkte gerechnet werden, die man sieht.
//! Es hängt nur vom einzelnen Punkt ab. Einen Unterschied macht das höchstens an harten Kanten,
//! an denen ein Regler die Farben schon abschneidet.

use image::{RgbImage, imageops};
use kern::auswahl::{Bearbeitung, Rahmen};
use kern::zuschnitt::{Zuschnitt, lage};
use rayon::prelude::*;

use crate::groesse::{teil, verkleinert};
use crate::laden::Foto;
use crate::licht::{self, Tonwerte};
use crate::rand::hintergrund;

/// Fertiges Bild in der Größe `ziel`, noch ohne Text. Die Größe der Datei kommt aus
/// `kern::rahmen::ausgabe`, eine kleinere Vorschau aus demselben Seitenverhältnis.
pub fn rechnen(
    foto: &Foto,
    bearbeitung: &Bearbeitung,
    rahmen: &Rahmen,
    ziel: (u32, u32),
) -> RgbImage {
    rechnen_aus(&foto.bild, foto.groesse, bearbeitung, rahmen, ziel)
}

/// Wie [`rechnen`], aus einem schon verkleinerten Bild. `groesse` ist die des Fotos in der Datei.
pub fn rechnen_aus(
    foto: &RgbImage,
    groesse: (u32, u32),
    bearbeitung: &Bearbeitung,
    rahmen: &Rahmen,
    ziel: (u32, u32),
) -> RgbImage {
    let ziel = (ziel.0.max(1), ziel.1.max(1));
    let zuschnitt = lage(groesse, bearbeitung, rahmen);
    let [x, y, breite, hoehe] = zuschnitt.foto_im_bild();
    let innen = if zuschnitt.ganz {
        let gross = |anteil: f32, ganz: u32| ((anteil * ganz as f32).round() as u32).max(1);
        (gross(breite, ziel.0), gross(hoehe, ziel.1))
    } else {
        ziel
    };
    let mut bild = ausschneiden(foto, &zuschnitt, innen);
    let tonwerte = Tonwerte::aus(foto);
    licht::anwenden(&mut bild, &bearbeitung.licht, tonwerte);
    if innen == ziel {
        return bild;
    }
    let mut flaeche = hintergrund(&bild, ziel, bearbeitung.rand);
    let ort = |anteil: f32, ganz: u32| i64::from((anteil * ganz as f32).round() as u32);
    imageops::replace(&mut flaeche, &bild, ort(x, ziel.0), ort(y, ziel.1));
    flaeche
}

/// Wie lang die längere Seite des Fotos sein muss, damit das Bild in `ziel` nichts verliert.
pub fn noetige_seite(zuschnitt: &Zuschnitt, ziel: (u32, u32)) -> u32 {
    let [_, _, breite, _] = zuschnitt.foto_im_bild();
    let quer = ziel.0 as f32 * breite * zuschnitt.vergroesserung;
    quer.max(quer / zuschnitt.foto).ceil() as u32
}

pub(crate) fn ausschneiden(foto: &RgbImage, z: &Zuschnitt, ziel: (u32, u32)) -> RgbImage {
    if z.begradigen != 0.0 {
        return schraeg(foto, z, ziel);
    }
    // Vierteldrehungen: im aufrechten Foto ausschneiden, dann erst drehen
    let ecken = z.ecken();
    let von = |achse: usize| ecken.iter().map(|e| e[achse]).fold(1.0, f32::min).max(0.0);
    let bis = |achse: usize| ecken.iter().map(|e| e[achse]).fold(0.0, f32::max).min(1.0);
    let (b, h) = (f64::from(foto.width()), f64::from(foto.height()));
    let (x, y) = (f64::from(von(0)) * b, f64::from(von(1)) * h);
    let (breite, hoehe) = (f64::from(bis(0)) * b - x, f64::from(bis(1)) * h - y);
    let hier = if z.drehung % 2 == 1 {
        (ziel.1, ziel.0)
    } else {
        ziel
    };
    let bild = teil(foto, [x, y, breite, hoehe], hier);
    match z.drehung % 4 {
        1 => imageops::rotate90(&bild),
        2 => imageops::rotate180(&bild),
        3 => imageops::rotate270(&bild),
        _ => bild,
    }
}

/// Begradigt: Jeder Punkt des Ziels holt sich seine Farbe aus dem Foto.
fn schraeg(foto: &RgbImage, z: &Zuschnitt, ziel: (u32, u32)) -> RgbImage {
    // Erst auf etwa die Zielgröße bringen, sonst flimmern feine Muster
    let seite = noetige_seite(z, ziel);
    let klein;
    let foto = if seite < foto.width().max(foto.height()) {
        klein = verkleinert(foto, crate::laden::passend(foto.dimensions(), seite));
        &klein
    } else {
        foto
    };
    let (b, h) = (foto.width() as f32, foto.height() as f32);
    let ort = |u: f32, v: f32| {
        let [x, y] = z.ins_foto([u, v]);
        [x * b - 0.5, y * h - 0.5]
    };
    // Die Abbildung ist gerade, also reichen Anfang und Schrittweite
    let null = ort(0.5 / ziel.0 as f32, 0.5 / ziel.1 as f32);
    let schritt = |[x, y]: [f32; 2], anzahl: u32| {
        let [x0, y0] = ort(0.0, 0.0);
        [(x - x0) / anzahl as f32, (y - y0) / anzahl as f32]
    };
    let quer = schritt(ort(1.0, 0.0), ziel.0);
    let hoch = schritt(ort(0.0, 1.0), ziel.1);
    let mut neu = RgbImage::new(ziel.0, ziel.1);
    let reihe = ziel.0 as usize * 3;
    neu.par_chunks_mut(reihe)
        .enumerate()
        .for_each(|(j, reihe)| {
            for (i, punkt) in reihe.as_chunks_mut::<3>().0.iter_mut().enumerate() {
                let (i, j) = (i as f32, j as f32);
                *punkt = abgetastet(
                    foto,
                    null[0] + i * quer[0] + j * hoch[0],
                    null[1] + i * quer[1] + j * hoch[1],
                );
            }
        });
    neu
}

/// Farbe zwischen den Punkten, aus den 16 Nachbarn (Catmull-Rom). Am Rand zählt der äußerste Punkt.
fn abgetastet(foto: &RgbImage, x: f32, y: f32) -> [u8; 3] {
    let gewichte = |t: f32| {
        [
            ((-0.5 * t + 1.0) * t - 0.5) * t,
            (1.5 * t - 2.5) * t * t + 1.0,
            ((-1.5 * t + 2.0) * t + 0.5) * t,
            (0.5 * t - 0.5) * t * t,
        ]
    };
    let (links, oben) = (x.floor(), y.floor());
    let (quer, hoch) = (gewichte(x - links), gewichte(y - oben));
    let (b, h) = (foto.width() as i32, foto.height() as i32);
    let spalten: [usize; 4] =
        std::array::from_fn(|i| (links as i32 + i as i32 - 1).clamp(0, b - 1) as usize * 3);
    let daten = foto.as_raw();
    let mut summe = [0.5_f32; 3];
    for (j, gewicht) in hoch.iter().enumerate() {
        let zeile = (oben as i32 + j as i32 - 1).clamp(0, h - 1) as usize * b as usize * 3;
        for (spalte, breite) in spalten.iter().zip(quer) {
            let ab = zeile + spalte;
            let anteil = gewicht * breite;
            for (s, wert) in summe.iter_mut().zip(&daten[ab..ab + 3]) {
                *s += anteil * f32::from(*wert);
            }
        }
    }
    summe.map(|s| s as u8)
}
