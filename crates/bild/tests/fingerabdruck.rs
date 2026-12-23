//! Der Fingerabdruck erkennt dasselbe Motiv wieder und hält verschiedene auseinander.
#![allow(clippy::disallowed_methods, clippy::unwrap_used)]

use bild::fingerabdruck::fingerabdruck;
use image::{Rgb, RgbImage, imageops};
use kern::gruppen::abstand;

/// Sechs verschiedene Motive. Die gezeichneten Testfotos zeigen alle dasselbe Muster,
/// deshalb kommen die übrigen aus Teilen und Drehungen des Porträts.
fn motive() -> Vec<(&'static str, RgbImage)> {
    let lesen = |name: &str| {
        let pfad = format!("{}/../../tests/fotos/{name}", env!("CARGO_MANIFEST_DIR"));
        image::open(pfad).unwrap().to_rgb8()
    };
    let gesicht = lesen("gesicht.jpg");
    let (b, h) = (gesicht.width() / 2, gesicht.height() / 2);
    vec![
        ("Muster", lesen("24-megapixel.jpg")),
        ("Kopfstand", imageops::rotate180(&gesicht)),
        ("Liegend", imageops::rotate90(&gesicht)),
        (
            "Oben",
            imageops::crop_imm(&gesicht, b / 2, 0, b, h).to_image(),
        ),
        ("Unten", imageops::crop_imm(&gesicht, 0, h, b, h).to_image()),
        ("Gesicht", gesicht),
    ]
}

/// Dasselbe Motiv, wie es beim zweiten Auslösen oder als Kopie aussieht.
fn varianten(bild: &RgbImage) -> Vec<(&'static str, RgbImage)> {
    let (b, h) = bild.dimensions();
    let kleiner = |b: u32, h: u32| imageops::resize(bild, b, h, imageops::FilterType::Triangle);
    let mut heller = bild.clone();
    heller.iter_mut().for_each(|w| *w = w.saturating_add(10));
    let ausschnitt = imageops::crop_imm(bild, b / 50, h / 50, b - b / 25, h - h / 25).to_image();
    vec![
        ("kleiner", kleiner(b / 2, h / 2)),
        ("heller", heller),
        ("verschoben", ausschnitt),
    ]
}

#[test]
fn paare_werden_richtig_eingeordnet() {
    let fotos = motive();
    let mut paare = 0;
    for (name, bild) in &fotos {
        let abdruck = fingerabdruck(bild);
        for (art, variante) in varianten(bild) {
            let ab = abstand(abdruck, fingerabdruck(&variante));
            println!("{name} {art}: {ab}");
            assert!(ab <= 10, "{name} {art}: {ab}");
            paare += 1;
        }
    }
    for (i, (a, bild_a)) in fotos.iter().enumerate() {
        for (b, bild_b) in &fotos[i + 1..] {
            let ab = abstand(fingerabdruck(bild_a), fingerabdruck(bild_b));
            println!("{a} und {b}: {ab}");
            assert!(ab > 10, "{a} und {b}: {ab}");
            paare += 1;
        }
    }
    assert!(paare >= 30, "nur {paare} Paare");
}

/// Aus dem Vorgänger übernommen.
#[test]
fn aehnliche_bilder_passen_zusammen() {
    let a = RgbImage::from_fn(200, 150, |x, y| Rgb([x as u8, (y * 2 % 256) as u8, 90]));
    let mut b = imageops::resize(&a, 120, 90, imageops::FilterType::Lanczos3);
    b.iter_mut()
        .for_each(|wert| *wert = wert.saturating_add(10));
    let c = RgbImage::from_fn(200, 150, |x, y| Rgb([y as u8, 255 - x as u8, 30]));
    assert!(abstand(fingerabdruck(&a), fingerabdruck(&b)) <= 4);
    assert!(abstand(fingerabdruck(&a), fingerabdruck(&c)) > 10);
}
