//! Läuft nur unter Windows, dort aus einem normalen Programm ohne Paket.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use system::{gesichter, wic};

#[test]
fn findet_das_gesicht_im_portraet() {
    let ordner = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fotos");
    let daten = std::fs::read(ordner.join("gesicht.jpg")).unwrap();
    let bild = wic::lesen(&daten, 1 << 24).unwrap();
    let punkte = bild.rgb.as_chunks::<3>().0;
    let grau: Vec<u8> = punkte
        .iter()
        .map(|[r, g, b]| ((u32::from(*r) * 3 + u32::from(*g) * 6 + u32::from(*b)) / 10) as u8)
        .collect();
    let uhr = std::time::Instant::now();
    let gefunden = gesichter::finden(&grau, bild.breite, bild.hoehe).unwrap();
    println!(
        "MESSWERT Gesichter suchen: {} ms, {gefunden:?}",
        uhr.elapsed().as_millis()
    );
    assert_eq!(gefunden.len(), 1);
    let g = gefunden[0];
    // Die Nase liegt bei 225, 120
    assert!((g.x..g.x + g.breite).contains(&225) && (g.y..g.y + g.hoehe).contains(&120));
    assert!((60..260).contains(&g.breite));

    let leer = gesichter::finden(&[128; 320 * 240], 320, 240).unwrap();
    assert!(leer.is_empty(), "{leer:?}");
    assert!(gesichter::finden(&[0; 10], 320, 240).is_err());
}
