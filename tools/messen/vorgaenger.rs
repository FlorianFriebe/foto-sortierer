//! Misst den Bilderrahmen-Swiper 3.21.0. Die Datei wird im Ablauf „Messen“ als `src/messwerte.rs`
//! in dessen Quelltext gelegt und läuft dort als Test. Gezählt wird die mittlere von fünf Messungen.

use crate::folders;
use crate::imaging::{self, Edit, OutputSettings};
use std::path::Path;
use std::time::Instant;

fn messen(name: &str, mut was: impl FnMut()) {
    was(); // einmal vorher, damit Dateien im Zwischenspeicher von Windows liegen
    let mut zeiten: Vec<f64> = (0..5)
        .map(|_| {
            let uhr = Instant::now();
            was();
            uhr.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    zeiten.sort_by(f64::total_cmp);
    println!("MESSWERT {name}: {:.0} ms", zeiten[2]);
}

/// 24 Megapixel mit Körnung, damit die Datei so groß ist wie ein echtes Foto.
fn foto(ziel: &Path) {
    let mut zufall = 1u32;
    let bild = image::RgbImage::from_fn(6000, 4000, |x, y| {
        zufall = zufall.wrapping_mul(1664525).wrapping_add(1013904223);
        let korn = (zufall >> 28) as u8;
        image::Rgb([(x / 30) as u8 + korn, (y / 20) as u8 + korn, ((x + y) / 50) as u8 + korn])
    });
    let mut daten = Vec::new();
    jpeg_encoder::Encoder::new(&mut daten, 92)
        .encode(bild.as_raw(), 6000, 4000, jpeg_encoder::ColorType::Rgb)
        .unwrap();
    println!("MESSWERT Testfoto: {:.1} MB", daten.len() as f64 / 1e6);
    std::fs::write(ziel, daten).unwrap();
}

#[test]
fn messwerte() {
    let ordner = std::env::temp_dir().join("messwerte");
    let _ = std::fs::remove_dir_all(&ordner);
    let viele = ordner.join("viele");
    std::fs::create_dir_all(&viele).unwrap();
    let gross = ordner.join("24mp.jpg");
    foto(&gross);
    messen("24 Megapixel lesen, Vorschau 2048", || {
        imaging::load_preview(&gross, 2048).map(|_| ()).unwrap();
    });
    messen("Vorschaubild 360", || {
        imaging::load_thumb(&gross, 360).map(|_| ()).unwrap();
    });
    let einst = OutputSettings {
        ratio_quer: 16.0 / 9.0,
        ratio_hoch: 9.0 / 16.0,
        max_res: Some((1920, 1080)),
        max_mb: 0.0,
        quality: 92,
        fill_bg: Default::default(),
    };
    messen("24 Megapixel zuschneiden und in Full HD speichern", || {
        imaging::save(&gross, &Edit::default(), &einst, None, &ordner.join("aus"), None).unwrap();
    });
    for i in 0..5000 {
        std::fs::write(viele.join(format!("IMG_{i}.jpg")), b"x").unwrap();
    }
    messen("Ordner mit 5000 Fotos auflisten", || {
        assert_eq!(folders::scan(&viele, true).unwrap().total, 5000);
        assert_eq!(folders::images_in(&viele).len(), 5000);
    });
    std::fs::remove_dir_all(&ordner).unwrap();
}
