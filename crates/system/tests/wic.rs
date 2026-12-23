//! Läuft nur unter Windows. HEIC und AVIF gehen dort nur mit den Erweiterungen aus dem Store.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use system::wic::{Bild, Fehler, lesen};

const GRENZE: u64 = 512 * 1024 * 1024;

fn datei(name: &str) -> Vec<u8> {
    let ordner = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fotos");
    std::fs::read(ordner.join(name)).unwrap()
}

fn pruefe_motiv(name: &str, bild: &Bild) {
    assert_eq!((bild.breite, bild.hoehe), (480, 320), "{name}");
    assert_eq!(bild.rgb.len(), 480 * 320 * 3, "{name}");
    let punkt = |x: usize, y: usize| &bild.rgb[(y * 480 + x) * 3..][..3];
    for (ist, soll) in [
        (punkt(20, 20), [255, 0, 0]),
        (punkt(460, 20), [0, 255, 0]),
        (punkt(20, 300), [0, 0, 255]),
        (punkt(460, 300), [255, 255, 255]),
    ] {
        let passt = ist
            .iter()
            .zip(soll)
            .all(|(a, b): (&u8, u8)| a.abs_diff(b) <= 8);
        assert!(passt, "{name}: {ist:?} statt {soll:?}");
    }
}

#[test]
fn liest_rot_gruen_blau_und_das_farbprofil() {
    let bild = lesen(&datei("ohne-datum.jpg"), GRENZE).unwrap();
    pruefe_motiv("ohne-datum.jpg", &bild);
    let profil = lesen(&datei("farbprofil-p3.jpg"), GRENZE)
        .unwrap()
        .farbprofil;
    assert_eq!(&profil.unwrap()[36..40], b"acsp");
}

#[test]
fn heic_und_avif_gelingen_oder_nennen_die_erweiterung() {
    for name in ["bild.heic", "bild.avif"] {
        match lesen(&datei(name), GRENZE) {
            Ok(bild) => {
                pruefe_motiv(name, &bild);
                println!("{name}: gelesen");
            }
            Err(f) => {
                assert!(
                    matches!(f, Fehler::KeinLeser | Fehler::KeineEntschluesselung),
                    "{name}: {f}"
                );
                println!("{name}: {f}");
            }
        }
    }
}

#[test]
fn unlesbares_und_zu_grosses_ist_ein_fehler() {
    assert_eq!(
        lesen(&datei("kein-bild.jpg"), GRENZE).unwrap_err(),
        Fehler::KeinLeser
    );
    assert!(lesen(&[], GRENZE).is_err());
    assert_eq!(
        lesen(&datei("ohne-datum.jpg"), 1000).unwrap_err(),
        Fehler::ZuGross
    );
}
