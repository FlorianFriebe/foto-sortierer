//! Vorschaubilder und gemerkte Angaben.
#![allow(clippy::unwrap_used)]
#![allow(clippy::disallowed_methods)] // legt Testdateien an

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use ablage::orte::Orte;
use ablage::suche::ordner_lesen;
use ablage::zwischen::{GRENZE, Gemerkt, SEITE, Zwischen};
use bild::aufnahme::kopf;
use bild::laden::{Bedarf, Fremdbild, Fremdfehler, laden};
use kern::zustand::FotoInfo;

fn fremd(_: &[u8], _: u64) -> Result<Fremdbild, Fremdfehler> {
    Err(Fremdfehler::KeinLeser)
}

fn testfoto(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fotos")
        .join(name)
}

fn info(pfad: &Path) -> FotoInfo {
    let ordner = pfad.parent().unwrap();
    let fund = ordner_lesen(ordner, &[], &mut || true).unwrap();
    fund.fotos.into_iter().find(|f| f.pfad == pfad).unwrap()
}

fn dateien(orte: &Orte) -> Vec<PathBuf> {
    let liste = fs::read_dir(orte.zwischen()).unwrap();
    liste.map(|e| e.unwrap().path()).collect()
}

#[test]
fn geaendertes_foto_bekommt_ein_neues_vorschaubild() {
    let o = tempfile::tempdir().unwrap();
    let orte = Orte::in_ordner(o.path().join("eigen"));
    let foto = o.path().join("a.jpg");
    fs::copy(testfoto("24-megapixel.jpg"), &foto).unwrap();
    let zwischen = Zwischen::neu(&orte, GRENZE);

    let (neu, kopf) = zwischen.vorschau(&info(&foto), &fremd).unwrap();
    assert_eq!(neu.breite.max(neu.hoehe), SEITE);
    assert_eq!(kopf.unwrap().groesse, Some((6000, 4000)));
    let (alt, kopf) = zwischen.vorschau(&info(&foto), &fremd).unwrap();
    assert!(kopf.is_none(), "kommt aus dem Zwischenspeicher");
    assert_eq!((alt.breite, alt.hoehe), (neu.breite, neu.hoehe));
    assert_eq!(dateien(&orte).len(), 1);

    fs::copy(testfoto("ausrichtung-6.jpg"), &foto).unwrap();
    let (anders, kopf) = zwischen.vorschau(&info(&foto), &fremd).unwrap();
    assert!(kopf.is_some());
    assert_ne!(anders, alt);

    // ein beschädigtes Vorschaubild wird ersetzt
    for datei in dateien(&orte) {
        fs::write(datei, "kaputt").unwrap();
    }
    let (wieder, kopf) = zwischen.vorschau(&info(&foto), &fremd).unwrap();
    assert!(kopf.is_some());
    assert_eq!(wieder, anders);
}

#[test]
fn aeltestes_weicht_zuerst() {
    let o = tempfile::tempdir().unwrap();
    let orte = Orte::in_ordner(o.path());
    fs::create_dir_all(orte.zwischen()).unwrap();
    let ablegen = |nr: u64| {
        let pfad = orte.zwischen().join(format!("{nr}.vorschau"));
        fs::write(&pfad, vec![0; 1000]).unwrap();
        let zeit = SystemTime::UNIX_EPOCH + Duration::from_secs(1000 * nr);
        fs::File::options()
            .write(true)
            .open(&pfad)
            .unwrap()
            .set_modified(zeit)
            .unwrap();
    };
    (1..=20).for_each(ablegen);
    // Fremdes fasst das Programm auch hier nicht an
    fs::write(orte.zwischen().join("notiz.txt"), "x").unwrap();
    let zwischen = Zwischen::neu(&orte, 10_000);
    let mut da = dateien(&orte);
    da.sort();
    assert_eq!(da.len(), 9);
    assert!(orte.zwischen().join("20.vorschau").exists());
    assert!(!orte.zwischen().join("12.vorschau").exists());
    assert!(orte.zwischen().join("notiz.txt").exists());

    // auch im Betrieb bleibt es unter der Grenze
    let foto = info(&testfoto("ausrichtung-1.jpg"));
    for nr in 0..20 {
        let mut foto = foto.clone();
        foto.id = kern::auswahl::FotoId::neu(&format!("{nr}"), 1, 1);
        zwischen.vorschau(&foto, &fremd).unwrap();
        let belegt: u64 = dateien(&orte)
            .iter()
            .map(|d| d.metadata().unwrap().len())
            .sum();
        assert!(belegt <= 10_000, "{belegt}");
    }
}

#[test]
fn angaben_ueberstehen_den_neustart() {
    let o = tempfile::tempdir().unwrap();
    let orte = Orte::in_ordner(o.path());
    let zwischen = Zwischen::neu(&orte, GRENZE);
    let ordner = testfoto("");
    assert!(zwischen.angaben(&ordner).is_empty());
    let fotos = ordner_lesen(&ordner, &[], &mut || true).unwrap().fotos;
    let angaben: ablage::zwischen::Angaben = fotos
        .iter()
        .filter_map(|f| Some((f.id.clone(), Gemerkt::from(kopf(&f.pfad).ok()?))))
        .collect();
    zwischen.angaben_sichern(&ordner, &angaben).unwrap();
    assert_eq!(Zwischen::neu(&orte, GRENZE).angaben(&ordner), angaben);
}

/// Der schnelle Blick in den Kopf der Datei sagt dasselbe wie das ganze Laden.
#[test]
fn kopf_stimmt_mit_dem_geladenen_foto_ueberein() {
    let mut mit_massen = 0;
    for foto in ordner_lesen(&testfoto(""), &[], &mut || true)
        .unwrap()
        .fotos
    {
        let kopf = kopf(&foto.pfad).unwrap();
        if let Ok(ganz) = laden(&foto.pfad, Bedarf::Hoechstens(100), &fremd) {
            assert_eq!(kopf.aufnahme, ganz.aufnahme, "{}", foto.name);
            assert_eq!(kopf.groesse, Some(ganz.groesse), "{}", foto.name);
            mit_massen += 1;
        }
    }
    assert!(mit_massen >= 10, "{mit_massen}");
}

#[test]
fn merkmale_bleiben_unter_der_grenze() {
    let o = tempfile::tempdir().unwrap();
    let orte = Orte::in_ordner(o.path());
    let zwischen = Zwischen::neu(&orte, 1024);
    let merkmale = (0..8)
        .map(|nr| {
            (
                kern::auswahl::FotoId::neu(&format!("{nr}.jpg"), 1, 2),
                ablage::zwischen::Merkmal {
                    abdruck: Some(nr),
                    schaerfe: None,
                },
            )
        })
        .collect();
    for nr in 0..5 {
        let ort = o.path().join(nr.to_string());
        zwischen.merkmale_sichern(&ort, &merkmale).unwrap();
        let belegt: u64 = dateien(&orte)
            .iter()
            .map(|p| p.metadata().unwrap().len())
            .sum();
        assert!(belegt <= 1024, "{belegt} Bytes");
    }
}
