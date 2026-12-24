//! Seitenverhältnis benennen und die Größe des fertigen Bildes bestimmen.

use crate::auswahl::{Bearbeitung, Rahmen};
use crate::zuschnitt::{Zuschnitt, lage};

/// „16:9“, bei krummen Werten „1,85:1“.
pub fn verhaeltnis_text(breite: u32, hoehe: u32) -> String {
    let (breite, hoehe) = (breite.max(1) as f32, hoehe.max(1) as f32);
    let v = breite.max(hoehe) / breite.min(hoehe);
    let bekannt = [(16, 9), (16, 10), (3, 2), (4, 3), (5, 4), (1, 1)]
        .into_iter()
        .find(|(b, h)| (v - *b as f32 / *h as f32).abs() < 0.012);
    match bekannt {
        Some((b, h)) => format!("{b}:{h}"),
        None => format!("{v:.2}:1").replace('.', ","),
    }
}

/// Pixel, die das Foto für das fertige Bild hergibt, ohne zu vergrößern.
pub fn vorhanden(z: &Zuschnitt, foto: (u32, u32)) -> (f32, f32) {
    let (mut breite, mut hoehe) = (foto.0.max(1) as f32, foto.1.max(1) as f32);
    if z.drehung % 2 == 1 {
        (breite, hoehe) = (hoehe, breite);
    }
    if z.ganz {
        // das ganze Bild samt Rand
        let [_, _, b, h] = z.foto_im_bild();
        (breite / b, hoehe / h)
    } else {
        // begradigt wird vergrößert, also bleiben weniger echte Pixel
        let s = z.vergroesserung;
        (breite * z.breite / s, hoehe * z.hoehe / s)
    }
}

/// Wie viel vom Rahmen das Foto füllt, 1 heißt: genug Pixel. Unter ¾ ist es zu klein (S24).
pub fn deckung(z: &Zuschnitt, foto: (u32, u32), rahmen: &Rahmen) -> f32 {
    let (breite, hoehe) = vorhanden(z, foto);
    let (platz_b, platz_h) = platz(z, rahmen);
    (breite / platz_b).max(hoehe / platz_h)
}

fn platz(z: &Zuschnitt, rahmen: &Rahmen) -> (f32, f32) {
    let lang = rahmen.breite.max(rahmen.hoehe).max(1) as f32;
    let kurz = rahmen.breite.min(rahmen.hoehe).max(1) as f32;
    if z.verhaeltnis < 1.0 {
        (kurz, lang)
    } else {
        (lang, kurz)
    }
}

/// Breite durch Höhe des fertigen Bildes, auf ganze Pixel gerundet wie in der Datei. Der Text
/// bricht nur dann überall gleich um, wenn alle damit rechnen.
pub fn form(foto: (u32, u32), b: &Bearbeitung, rahmen: &Rahmen, voll: bool) -> f32 {
    let (breite, hoehe) = ausgabe(&lage(foto, b, rahmen), foto, rahmen, voll);
    breite as f32 / hoehe as f32
}

/// Größe der Datei in Pixeln: verkleinert auf den Rahmen, nie vergrößert.
/// `voll` behält alle Pixel des Fotos.
pub fn ausgabe(z: &Zuschnitt, foto: (u32, u32), rahmen: &Rahmen, voll: bool) -> (u32, u32) {
    let (breite, hoehe) = vorhanden(z, foto);
    let mut kleiner = 1.0f32;
    if !voll {
        let (platz_b, platz_h) = platz(z, rahmen);
        kleiner = kleiner.min(platz_b / breite).min(platz_h / hoehe);
    }
    let pixel = |v: f32| (v * kleiner).round().max(1.0) as u32;
    (pixel(breite), pixel(hoehe))
}
