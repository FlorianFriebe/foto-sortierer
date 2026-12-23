//! Vergleichsbild: Vorlage, Nachbau und Unterschied nebeneinander.

use std::path::Path;

use egui::Rect;
use image::{GrayImage, Luma, Rgba, RgbaImage, imageops};

use crate::vorlage::{self, TITELLEISTE};

/// Ab dieser Abweichung je Farbwert ist ein Bildpunkt im Unterschied zu sehen. Darunter liegt das
/// Rauschen der JPEG-Bilder.
const RAUSCHEN: u8 = 24;

/// Die Vorlage ohne Titelleiste.
fn vorlage(zustand: &str, art: &str) -> Option<RgbaImage> {
    let bild = image::open(vorlage::ordner().join(format!("{zustand}-{art}.jpg"))).ok()?;
    let bild = bild.into_rgba8();
    let oben = TITELLEISTE as u32;
    let (breite, hoehe) = bild.dimensions();
    Some(imageops::crop_imm(&bild, 0, oben, breite, hoehe - oben).to_image())
}

/// Heller Grund, Abweichungen rot.
fn unterschied(a: &RgbaImage, b: &RgbaImage) -> RgbaImage {
    assert_eq!(
        a.dimensions(),
        b.dimensions(),
        "Vorlage und Nachbau sind verschieden groß"
    );
    let mut punkte = vec![255; a.as_raw().len()];
    let paare = a
        .as_raw()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(b.as_raw().as_chunks::<4>().0);
    for (ziel, (soll, ist)) in punkte.as_chunks_mut::<4>().0.iter_mut().zip(paare) {
        let weit = |i: usize| soll[i].abs_diff(ist[i]);
        let weit = weit(0).max(weit(1)).max(weit(2));
        let farbe = if weit > RAUSCHEN {
            [200, 255 - weit, 255 - weit]
        } else {
            [225 + soll[1] / 9; 3]
        };
        ziel[..3].copy_from_slice(&farbe);
    }
    RgbaImage::from_raw(a.width(), a.height(), punkte).unwrap()
}

/// Legt das Vergleichsbild unter `target/referenz/<ordner>` ab. `felder` geht von unten nach oben:
/// Was dort noch offen ist, wird in Vorlage und Nachbau gleich grau, alles andere bleibt zu sehen.
pub fn ablegen(
    ordner: &str,
    zustand: &str,
    art: &str,
    nachbau: &RgbaImage,
    felder: &[(Rect, bool)],
) {
    let mut soll = vorlage(zustand, art).unwrap();
    let mut nachbau = nachbau.clone();
    let (breite, hoehe) = soll.dimensions();
    let mut grau = GrayImage::new(breite, hoehe);
    for (lage, offen) in felder {
        let x = lage.min.x.max(0.0) as u32..(lage.max.x.ceil().max(0.0) as u32).min(breite);
        let y = lage.min.y.max(0.0) as u32..(lage.max.y.ceil().max(0.0) as u32).min(hoehe);
        for y in y {
            for x in x.clone() {
                grau.put_pixel(x, y, Luma([u8::from(*offen)]));
            }
        }
    }
    for bild in [&mut soll, &mut nachbau] {
        for (punkt, offen) in bild.pixels_mut().zip(grau.pixels()) {
            if offen.0[0] == 1 {
                *punkt = Rgba([170, 170, 170, 255]);
            }
        }
    }
    nebeneinander(ordner, &format!("{zustand}-{art}"), &soll, &nachbau);
}

/// Vorlage, Nachbau und Unterschied als ein Bild. Gibt den Anteil der Punkte zurück, die abweichen.
pub fn nebeneinander(ordner: &str, name: &str, soll: &RgbaImage, nachbau: &RgbaImage) -> f32 {
    let rot = unterschied(soll, nachbau);
    let (breite, hoehe) = soll.dimensions();
    let zeile = breite as usize * 4;
    let steg = [120_u8; 16 * 4];
    let mut punkte = Vec::with_capacity((zeile * 3 + steg.len() * 2) * hoehe as usize);
    for y in 0..hoehe as usize {
        let reihe = |bild: &'_ RgbaImage| bild.as_raw()[y * zeile..(y + 1) * zeile].to_vec();
        punkte.extend(reihe(soll));
        punkte.extend(steg);
        punkte.extend(reihe(nachbau));
        punkte.extend(steg);
        punkte.extend(reihe(&rot));
    }
    let blatt = RgbaImage::from_raw(breite * 3 + 32, hoehe, punkte).unwrap();
    let ziel = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/referenz")
        .join(ordner);
    std::fs::create_dir_all(&ziel).unwrap();
    blatt.save(ziel.join(format!("{name}.png"))).unwrap();
    let anders = rot.pixels().filter(|p| p.0[0] != p.0[1]).count();
    anders as f32 / (breite * hoehe) as f32
}
