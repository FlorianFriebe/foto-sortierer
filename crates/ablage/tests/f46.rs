//! Weitergabe an das laufende Programm (F46).
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen
#![allow(clippy::disallowed_methods)] // schreibt nur in einen Ordner, der danach verschwindet

use std::fs::{self, File};
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use ablage::orte::Orte;
use ablage::post;

fn datei(nr: usize) -> PathBuf {
    std::env::temp_dir().join(format!("Übergabe \"für\" Oma {nr}.json"))
}

#[test]
fn kein_zettel_geht_verloren_und_keiner_kommt_doppelt() {
    let ordner = tempfile::tempdir().unwrap();
    let orte = Orte::in_ordner(ordner.path().join("Programm"));
    assert!(!post::wartet(&orte));
    let mut da = Vec::new();
    std::thread::scope(|s| {
        for faden in 0..4 {
            let orte = &orte;
            s.spawn(move || {
                for nr in 0..25 {
                    post::einwerfen(orte, &datei(faden * 25 + nr)).unwrap();
                }
            });
        }
        while da.len() < 100 {
            da.extend(post::abholen(&orte).unwrap());
        }
    });
    da.sort();
    let mut alle: Vec<_> = (0..100).map(datei).collect();
    alle.sort();
    assert_eq!(da, alle);
    assert!(!post::wartet(&orte));
}

#[test]
fn unsinn_wird_uebergangen_und_eine_volle_post_lehnt_ab() {
    let ordner = tempfile::tempdir().unwrap();
    let orte = Orte::in_ordner(ordner.path());
    fs::write(ordner.path().join("post"), b"\xff\0\n\"kurz.json\"\n{}\n[1").unwrap();
    assert!(post::wartet(&orte));
    assert_eq!(post::abholen(&orte).unwrap(), Vec::<PathBuf>::new());
    assert!(!post::wartet(&orte));

    fs::write(ordner.path().join("post"), vec![b'x'; 200_000]).unwrap();
    assert!(post::einwerfen(&orte, &datei(1)).is_err());
    assert_eq!(post::abholen(&orte).unwrap(), Vec::<PathBuf>::new());
    post::einwerfen(&orte, &datei(1)).unwrap();
    assert_eq!(post::abholen(&orte).unwrap(), [datei(1)]);
}

#[test]
fn liegengebliebenes_gilt_beim_naechsten_start_nicht_mehr() {
    let ordner = tempfile::tempdir().unwrap();
    let orte = Orte::in_ordner(ordner.path());
    assert_eq!(post::beim_start(&orte).unwrap(), Vec::<PathBuf>::new());
    post::einwerfen(&orte, &datei(1)).unwrap();
    assert_eq!(post::beim_start(&orte).unwrap(), [datei(1)]);

    post::einwerfen(&orte, &datei(2)).unwrap();
    let gestern = SystemTime::now() - Duration::from_secs(24 * 3600);
    let post_datei = File::options().write(true).open(ordner.path().join("post"));
    post_datei.unwrap().set_modified(gestern).unwrap();
    assert_eq!(post::beim_start(&orte).unwrap(), Vec::<PathBuf>::new());
    assert!(!post::wartet(&orte));
}
