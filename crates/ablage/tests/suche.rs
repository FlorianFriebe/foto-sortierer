//! Ordner durchsuchen, auch große und verschachtelte.
#![allow(clippy::unwrap_used)]
#![allow(clippy::disallowed_methods)] // legt Testdateien an

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use ablage::suche::{Fund, ordner_lesen};

fn anlegen(wurzel: &Path, dateien: &[&str]) {
    for datei in dateien {
        let pfad = wurzel.join(datei);
        fs::create_dir_all(pfad.parent().unwrap()).unwrap();
        fs::write(pfad, "x").unwrap();
    }
}

fn namen(fund: &Fund) -> Vec<&str> {
    fund.fotos.iter().map(|f| f.name.as_str()).collect()
}

fn lesen(pfad: &Path) -> Fund {
    ordner_lesen(pfad, &[], &mut || true).unwrap()
}

#[test]
fn unterordner_in_natuerlicher_reihenfolge() {
    let o = tempfile::tempdir().unwrap();
    anlegen(
        o.path(),
        &[
            "IMG_10.JPG",
            "img_2.jpg",
            "notiz.txt",
            "film.mp4",
            "._img_2.jpg",
            "Tag 10/c.heic",
            "Tag 2/b.png",
            "Tag 2/Abend/d.webp",
            ".versteckt/x.jpg",
            "$RECYCLE.BIN/x.jpg",
            "System Volume Information/x.jpg",
        ],
    );
    let fund = lesen(o.path());
    assert_eq!(namen(&fund), ["img_2", "IMG_10", "b", "d", "c"]);
    assert_eq!(fund.fotos[0].pfad, o.path().join("img_2.jpg"));
    assert!(fund.fotos[0].id.als_text().contains("|1|"));

    // ein Foto zählt als sein Ordner
    let fund = lesen(&o.path().join("Tag 10/c.heic"));
    assert_eq!(fund.ordner, o.path().join("Tag 10"));
    assert_eq!(namen(&fund), ["c"]);
    assert!(ordner_lesen(&o.path().join("fehlt"), &[], &mut || true).is_err());
}

#[test]
fn zielordner_zaehlt_nicht_mit() {
    let o = tempfile::tempdir().unwrap();
    let dateien = &[
        "a.jpg",
        "Rahmen/Quer/1.jpg",
        "Rahmen/2.jpg",
        "Alt/.foto-sortierer.json",
        "Alt/3.jpg",
        "Quer/bleibt.jpg",
    ];
    anlegen(o.path(), dateien);
    let ziel = o.path().join("rahmen/");
    let fund = ordner_lesen(o.path(), &[ziel], &mut || true).unwrap();
    assert_eq!(namen(&fund), ["a", "bleibt"]);

    // der Ordner ist selbst das Ziel: nur die fertigen Bilder zählen nicht
    let fund = ordner_lesen(o.path(), &[o.path().into()], &mut || true).unwrap();
    assert_eq!(namen(&fund), ["a", "2", "1"]);
}

#[cfg(unix)]
#[test]
fn verknuepfungen_fuehren_nicht_im_kreis() {
    use std::os::unix::fs::symlink;
    let o = tempfile::tempdir().unwrap();
    anlegen(o.path(), &["Fotos/a.jpg", "Fotos/U/b.jpg", "Fern/c.jpg"]);
    let fotos = o.path().join("Fotos");
    symlink(&fotos, fotos.join("U/kreis")).unwrap();
    symlink(o.path(), fotos.join("hoch")).unwrap();
    symlink(o.path().join("Fern"), fotos.join("fern")).unwrap();
    symlink(o.path().join("Fern"), fotos.join("fern2")).unwrap();
    symlink(&fotos, o.path().join("Fern/zurueck")).unwrap();
    symlink(o.path().join("weg"), fotos.join("tot.jpg")).unwrap();
    let mut gefunden = lesen(&fotos).fotos;
    gefunden.sort_by(|a, b| a.name.cmp(&b.name));
    let namen: Vec<_> = gefunden.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(namen, ["a", "b", "c"]);
}

#[test]
fn fuenftausend_dateien_in_unter_einer_sekunde() {
    let o = tempfile::tempdir().unwrap();
    for nr in 0..5000 {
        fs::write(o.path().join(format!("IMG_{nr}.jpg")), "x").unwrap();
    }
    let uhr = Instant::now();
    let fund = lesen(o.path());
    let dauer = uhr.elapsed();
    assert_eq!(fund.fotos.len(), 5000);
    assert_eq!(fund.fotos[4999].name, "IMG_4999");
    assert!(dauer < Duration::from_secs(1), "{dauer:?}");
}

#[test]
fn langsames_laufwerk_blockiert_nicht_und_laesst_sich_abbrechen() {
    let o = tempfile::tempdir().unwrap();
    for nr in 0..500 {
        fs::write(o.path().join(format!("{nr}.jpg")), "x").unwrap();
    }
    let (gelesen, abbruch) = (AtomicUsize::new(0), AtomicBool::new(false));
    std::thread::scope(|s| {
        let suche = s.spawn(|| {
            ordner_lesen(o.path(), &[], &mut || {
                std::thread::sleep(Duration::from_millis(5));
                gelesen.fetch_add(1, Ordering::Relaxed);
                !abbruch.load(Ordering::Relaxed)
            })
        });
        // hier geht es sofort weiter, die Suche kommt voran
        while gelesen.load(Ordering::Relaxed) < 5 {
            std::thread::yield_now();
        }
        assert!(!suche.is_finished());
        abbruch.store(true, Ordering::Relaxed);
        let fehler = suche.join().unwrap().unwrap_err();
        assert_eq!(fehler.kind(), std::io::ErrorKind::Interrupted);
    });
    assert!(gelesen.load(Ordering::Relaxed) < 500);
}
