//! Der Abgleich gegen einen echten Ordner, auch mit Abbruch an jeder Stelle.
#![allow(clippy::unwrap_used)]

use std::cell::Cell;
use std::fs;
use std::time::{Duration, SystemTime};

use chrono::{NaiveDate, NaiveDateTime};
use kern::auswahl::{AuswahlId, FotoStand};

use super::*;
use crate::stand::Ablage;

mod geaendert;

const TAG: i64 = 24 * 3600;

fn uhr() -> NaiveDateTime {
    let tag = NaiveDate::from_ymd_opt(2026, 7, 1).unwrap();
    tag.and_hms_opt(12, 0, 0).unwrap()
}

/// So sieht das „Bild“ aus: Text aus allem, was es bestimmt, damit Verwechslungen auffallen.
fn inhalt(auswahl: &Auswahl, bild: &Bild) -> Vec<u8> {
    let r = rezept(auswahl, bild);
    let laenge = usize::from_str_radix(&r[..2], 16).unwrap();
    format!("{}|{r}|{}", bild.info.name, "x".repeat(laenge)).into_bytes()
}

struct Test {
    ordner: tempfile::TempDir,
    a: Auswahl,
    bilder: Vec<Bild>,
    raus: BTreeSet<FotoId>,
    jetzt: i64,
}

impl Test {
    /// Acht Fotos, je zwei heißen gleich.
    fn neu() -> Self {
        let ordner = tempfile::tempdir().unwrap();
        let mut a = Auswahl::neu(AuswahlId("a1".into()), uhr());
        a.ablage.ort = ordner.path().join("Ziel").to_string_lossy().into_owned();
        a.ablage.name.teile = vec![Baustein::Originalname];
        let bilder = (0..8u32)
            .map(|n| Bild {
                info: FotoInfo {
                    id: FotoId::neu(&format!("/fotos/{n}/bild{}.jpg", n / 2), 1, 1),
                    pfad: PathBuf::from(format!("/fotos/{n}/bild{}.jpg", n / 2)),
                    name: format!("bild{}", n / 2),
                    breite: 300,
                    hoehe: 200,
                    // die Zeit läuft den Namen entgegen
                    zeit: uhr() - chrono::Duration::hours(n.into()),
                    aufnahme_bekannt: true,
                    geaendert: 0,
                    aehnlich: None,
                    verwackelt: false,
                    vorschlag: None,
                },
                bearbeitung: Bearbeitung::default(),
                ordner: format!("Ordner {n}"),
                ort: String::new(),
                stil: None,
            })
            .collect();
        Self {
            ordner,
            a,
            bilder,
            raus: BTreeSet::new(),
            jetzt: 1_800_000_000,
        }
    }

    fn ziel(&self) -> PathBuf {
        self.ordner.path().join("Ziel")
    }

    fn stand(&mut self, nr: usize) -> &mut FotoStand {
        let id = self.bilder[nr].info.id.clone();
        self.a.fotos.entry(id).or_default()
    }

    fn setzen(&mut self, nr: usize, e: Option<Entscheidung>) {
        self.stand(nr).entscheidung = e;
    }

    fn ja(&mut self, nr: usize) {
        self.setzen(nr, Some(Entscheidung::Ja));
    }

    fn nein(&mut self, nr: usize) {
        self.setzen(nr, Some(Entscheidung::Nein));
    }

    /// Bricht nach `schritte` ab, wenn angegeben.
    fn roh(&self, neu_zaehlen: bool, schritte: Option<usize>) -> Ergebnis {
        let umgebung = Umgebung {
            rechnen: &|bild| Ok(inhalt(&self.a, bild)),
            frei: &|_| None,
            weiter: &|| true,
            jetzt: self.jetzt,
            gleichzeitig: 2,
        };
        let noch = Cell::new(schritte.unwrap_or(usize::MAX));
        let halt = &mut || {
            if noch.get() == 0 {
                return Err(io::Error::other("Strom weg"));
            }
            noch.set(noch.get() - 1);
            Ok(())
        };
        mit_halt(
            &self.a,
            &self.bilder,
            &self.raus,
            neu_zaehlen,
            &umgebung,
            halt,
        )
    }

    /// So wie `kern` die Meldungen verarbeitet.
    fn melden(&mut self, e: &Ergebnis) {
        for (foto, datei) in &e.abgelegt {
            let stand = self.a.fotos.entry(foto.clone()).or_default();
            stand.datei.clone_from(datei);
        }
        for foto in &e.geloescht {
            let stand = self.a.fotos.get_mut(foto).unwrap();
            stand.datei = None;
            stand.bleibt = false;
            if stand.entscheidung == Some(Entscheidung::Ja) {
                stand.entscheidung = Some(Entscheidung::Nein);
            }
        }
    }

    fn los(&mut self, neu_zaehlen: bool) -> Ergebnis {
        let e = self.roh(neu_zaehlen, None);
        assert!(e.fehler.is_none(), "{:?}", e.fehler);
        self.melden(&e);
        e
    }

    /// Sichtbare Dateien im Zielordner, ohne Papierkorb und Liste.
    fn dateien(&self) -> BTreeMap<String, Vec<u8>> {
        let mut dateien = BTreeMap::new();
        for ordner in ["", "Quer/", "Hochkant/"] {
            let Ok(eintraege) = fs::read_dir(self.ziel().join(ordner)) else {
                continue;
            };
            for eintrag in eintraege.map(Result::unwrap) {
                let name = eintrag.file_name().into_string().unwrap();
                if eintrag.path().is_file() && !name.starts_with(".foto-sortierer.") {
                    let inhalt = fs::read(eintrag.path()).unwrap();
                    dateien.insert(format!("{ordner}{name}"), inhalt);
                }
            }
        }
        dateien
    }

    fn namen(&self) -> Vec<String> {
        self.dateien().into_keys().collect()
    }

    fn papierkorb(&self) -> usize {
        fs::read_dir(self.ziel().join(".papierkorb")).map_or(0, Iterator::count)
    }

    /// Ordner und Stand stimmen überein, Fremdes ist unberührt.
    fn pruefen(&self, fremd: &BTreeMap<String, Vec<u8>>) {
        let mut dateien = self.dateien();
        for (name, inhalt) in fremd {
            assert_eq!(dateien.remove(name).as_ref(), Some(inhalt), "{name}");
        }
        for bild in &self.bilder {
            let Some(stand) = self.a.fotos.get(&bild.info.id) else {
                continue;
            };
            if stand.entscheidung == Some(Entscheidung::Ja) {
                let pfad = stand.datei.as_ref().unwrap();
                let hoch = bild.bearbeitung.lage == Lage::Hochkant;
                assert_eq!(pfad.starts_with("Hochkant/"), hoch);
                assert_eq!(dateien.remove(pfad), Some(inhalt(&self.a, bild)), "{pfad}");
            } else {
                assert_eq!(stand.datei, None);
            }
        }
        assert!(dateien.is_empty(), "überzählig: {:?}", dateien.keys());
    }
}

/// Kleiner Zufall ohne weiteres Paket, je Startwert immer gleich.
struct Zufall(u64);

impl Zufall {
    fn bis(&mut self, grenze: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % grenze
    }
}

fn aendern(t: &mut Test, z: &mut Zufall) {
    let nr = z.bis(8);
    match z.bis(12) {
        0..=4 => t.ja(nr),
        5 | 6 => t.nein(nr),
        7 => t.setzen(nr, None),
        8 => {
            t.bilder[nr].bearbeitung.lage = [Lage::Quer, Lage::Hochkant, Lage::Ganz][z.bis(3)];
        }
        9 => t.bilder[nr].bearbeitung.zoom = 1.0 + z.bis(5) as f32,
        10 => t.a.ablage.qualitaet = 90 + z.bis(3) as u8,
        _ => {
            t.a.ablage.name.teile = match z.bis(3) {
                0 => vec![Baustein::Originalname],
                1 => vec![Baustein::Nummer],
                _ => vec![Baustein::EigenerName],
            };
        }
    }
}

fn fremdes(t: &Test) -> BTreeMap<String, Vec<u8>> {
    fs::create_dir_all(t.ziel().join("Quer")).unwrap();
    let fremd = ["Quer/BILD0.JPG", "Quer/001.jpg", "urlaub.jpg"];
    for name in fremd {
        fs::write(t.ziel().join(name), format!("fremd {name}")).unwrap();
    }
    t.dateien()
}

#[test]
fn tausend_zufaellige_folgen() {
    for saat in 1..=1000 {
        let mut z = Zufall(saat * 0x9e37_79b9);
        let mut t = Test::neu();
        let fremd = fremdes(&t);
        for _ in 0..6 {
            for _ in 0..=z.bis(4) {
                aendern(&mut t, &mut z);
            }
            t.los(z.bis(3) == 0);
            t.pruefen(&fremd);
            let e = t.los(false);
            assert!(e.abgelegt.is_empty(), "ein zweiter Lauf ändert nichts");
        }
    }
}

#[test]
fn abbruch_an_jeder_stelle_fuehrt_zum_selben_ergebnis() {
    let mut stellen = 0;
    for saat in 1..=40 {
        let mut schritte = 0;
        loop {
            let mut z = Zufall(saat * 0x9e37_79b9);
            let mut t = Test::neu();
            let fremd = fremdes(&t);
            for _ in 0..12 {
                aendern(&mut t, &mut z);
            }
            t.los(false);
            for _ in 0..6 {
                aendern(&mut t, &mut z);
            }
            let e = t.roh(saat % 2 == 0, Some(schritte));
            let fertig = e.fehler.is_none();
            // mal erfährt der Stand noch, was geschah, mal nicht
            if schritte % 2 == 0 {
                t.melden(&e);
            }
            // danach wird erst noch etwas anderes entschieden
            if schritte % 3 == 0 {
                aendern(&mut t, &mut z);
            }
            let e = t.los(false);
            assert_eq!(e.geloescht, [], "Saat {saat}, Schritt {schritte}");
            t.pruefen(&fremd);
            if fertig {
                break;
            }
            schritte += 1;
        }
        stellen += schritte;
    }
    assert!(stellen > 200, "nur {stellen} Stellen geprüft");
}

#[test]
fn nummern_folgen_erst_nach_dem_aussuchen_der_zeit() {
    let mut t = Test::neu();
    t.a.ablage.name.teile = vec![Baustein::Nummer];
    let datei = |t: &mut Test, nr| t.stand(nr).datei.clone().unwrap();
    for nr in [0, 1, 2] {
        t.ja(nr);
        t.los(false);
    }
    assert_eq!(datei(&mut t, 0), "Quer/001.jpg");
    assert_eq!(datei(&mut t, 2), "Quer/003.jpg");
    t.nein(1);
    t.ja(3);
    t.los(false);
    assert_eq!(t.namen(), ["Quer/001.jpg", "Quer/003.jpg", "Quer/004.jpg"]);
    // später aufgenommen heißt hier: kleinere Nummer im Test
    t.los(true);
    assert_eq!(datei(&mut t, 3), "Quer/001.jpg");
    assert_eq!(datei(&mut t, 2), "Quer/002.jpg");
    assert_eq!(datei(&mut t, 0), "Quer/003.jpg");
    t.pruefen(&BTreeMap::new());
}

#[test]
fn rueckgaengig_holt_aus_dem_papierkorb() {
    let mut t = Test::neu();
    t.ja(0);
    t.los(false);
    t.nein(0);
    t.los(false);
    assert_eq!((t.namen().len(), t.papierkorb()), (0, 1));
    t.ja(0);
    let umgebung = Umgebung {
        rechnen: &|_| panic!("das Bild ist noch da"),
        frei: &|_| None,
        weiter: &|| true,
        jetzt: t.jetzt,
        gleichzeitig: 1,
    };
    let e = abgleichen(&t.a, &t.bilder, &t.raus, false, &umgebung);
    t.melden(&e);
    t.pruefen(&BTreeMap::new());
    assert_eq!(t.papierkorb(), 0);
}

#[test]
fn papierkorb_haelt_vierzehn_tage() {
    let mut t = Test::neu();
    t.ja(0);
    t.los(false);
    t.nein(0);
    t.los(false);
    fs::write(t.ziel().join(".papierkorb/fremd.jpg"), "fremd").unwrap();
    t.jetzt += 14 * TAG;
    t.los(false);
    assert_eq!(t.papierkorb(), 2);
    t.jetzt += TAG;
    t.los(false);
    assert_eq!(t.papierkorb(), 1, "Fremdes bleibt auch dort");
}

#[test]
fn im_ziel_geloescht_heisst_nein() {
    let mut t = Test::neu();
    for nr in 0..3 {
        t.ja(nr);
    }
    t.los(false);
    fs::remove_file(t.ziel().join(t.stand(1).datei.clone().unwrap())).unwrap();
    // endet das Programm vor der Meldung, kommt sie beim nächsten Mal wieder
    let foto = t.bilder[1].info.id.clone();
    assert_eq!(t.roh(false, None).geloescht, vec![foto.clone()]);
    assert_eq!(t.los(false).geloescht, [foto]);
    assert_eq!(t.namen().len(), 2);
    // ein neues Ja legt es wieder an
    t.los(false);
    t.ja(1);
    t.los(false);
    t.pruefen(&BTreeMap::new());
}

#[test]
fn fehlt_die_liste_gilt_nichts_als_geloescht() {
    let mut t = Test::neu();
    for nr in 0..4 {
        t.ja(nr);
    }
    t.los(false);
    for name in [".foto-sortierer.json", ".foto-sortierer.vorher.json"] {
        fs::remove_file(t.ziel().join(name)).unwrap();
    }
    fs::remove_file(t.ziel().join(t.stand(1).datei.clone().unwrap())).unwrap();
    let ohne_beleg = t.dateien();
    assert_eq!(t.los(false).geloescht, []);
    t.pruefen(&ohne_beleg);
    assert_eq!(t.papierkorb(), 0);
    assert!(t.los(false).abgelegt.is_empty());
}

#[test]
fn andere_karte_mit_gleichem_pfad_bleibt_unberuehrt() {
    for behalten in [true, false] {
        let mut t = Test::neu();
        t.ja(0);
        t.los(false);
        let pfad = t.stand(0).datei.clone().unwrap();
        fs::rename(t.ziel(), t.ordner.path().join("erste Karte")).unwrap();
        fs::create_dir_all(t.ziel().join("Quer")).unwrap();
        let fremd = include_bytes!("../../../../tests/fotos/ausrichtung-2.jpg");
        fs::write(t.ziel().join(&pfad), fremd).unwrap();
        if !behalten {
            t.nein(0);
        }
        t.los(false);
        let original = BTreeMap::from([(pfad, fremd.to_vec())]);
        t.pruefen(&original);
        t.jetzt += 15 * TAG;
        t.los(false);
        t.pruefen(&original);
        assert_eq!(t.papierkorb(), 0);
    }
}

#[test]
fn fremde_zwischendateien_bleiben_auch_bei_namenskollision() {
    let mut t = Test::neu();
    fs::create_dir_all(t.ziel()).unwrap();
    let teil = format!(".foto-sortierer-{}.teil", kennzahl("Quer/bild0.jpg"));
    let arbeit = t.ziel().join(".foto-sortierer-arbeit");
    fs::create_dir(&arbeit).unwrap();
    let belegt = arbeit.join(format!("{}-0.teil", kennzahl("Quer/bild0.jpg")));
    fs::write(&belegt, "gleichnamig").unwrap();
    let fremd = BTreeMap::from([
        (".foto-sortierer-privat.teil".to_owned(), b"privat".to_vec()),
        (teil, b"belegt".to_vec()),
        (
            ziel::zwischenname(&t.a.id, &t.bilder[0].info.id),
            b"fremd".to_vec(),
        ),
    ]);
    for (name, inhalt) in &fremd {
        fs::write(t.ziel().join(name), inhalt).unwrap();
    }
    t.ja(0);
    t.ja(2);
    t.los(false);
    t.pruefen(&fremd);
    t.a.ablage.name.teile = vec![Baustein::Ordner];
    t.bilder[0].ordner = "bild1".into();
    t.bilder[2].ordner = "bild0".into();
    t.los(false);
    t.pruefen(&fremd);
    assert_eq!(t.stand(0).datei.as_deref(), Some("Quer/bild1.jpg"));
    assert_eq!(fs::read(belegt).unwrap(), b"gleichnamig");
}

fn austauschen(pfad: &Path) -> Vec<u8> {
    let daten = fs::metadata(pfad).unwrap();
    let fremd = vec![b'X'; daten.len() as usize];
    let mut datei = fs::File::create(pfad).unwrap();
    std::io::Write::write_all(&mut datei, &fremd).unwrap();
    datei.set_modified(daten.modified().unwrap()).unwrap();
    fremd
}

#[test]
fn gleiche_groesse_und_zeit_sind_kein_beleg() {
    for fall in [
        "nein",
        "bearbeiten",
        "umbenennen",
        "papierkorb",
        "zurueckholen",
    ] {
        let mut t = Test::neu();
        t.ja(0);
        t.los(false);
        let mut pfad = t.stand(0).datei.clone().unwrap();
        if matches!(fall, "papierkorb" | "zurueckholen") {
            t.nein(0);
            t.los(false);
            pfad = ".papierkorb/bild0.jpg".into();
        }
        let ort = t.ziel().join(&pfad);
        let fremd = austauschen(&ort);
        match fall {
            "nein" => t.nein(0),
            "bearbeiten" => t.bilder[0].bearbeitung.zoom = 2.0,
            "umbenennen" => t.a.ablage.getrennt = false,
            "papierkorb" => t.jetzt += 15 * TAG,
            _ => t.ja(0),
        }
        t.los(false);
        assert_eq!(fs::read(&ort).ok().as_ref(), Some(&fremd), "{fall}");
        if pfad.starts_with(".papierkorb/") {
            t.pruefen(&BTreeMap::new());
        } else if fall == "umbenennen" {
            // Gilt als von Hand geändert: kein Umzug, aber auch kein zweites Bild.
            assert_eq!(t.namen(), [pfad.clone()]);
            assert_eq!(t.stand(0).datei.as_ref(), Some(&pfad));
        } else {
            t.pruefen(&BTreeMap::from([(pfad, fremd)]));
        }
    }
}

#[test]
fn unbekannte_fotos_und_ganz_von_vorn_lassen_bilder_liegen() {
    let mut t = Test::neu();
    t.ja(0);
    t.ja(1);
    t.los(false);
    let vorher = t.dateien();
    t.setzen(0, None);
    t.stand(0).bleibt = true;
    let bild = t.bilder.remove(1);
    assert!(t.los(false).abgelegt.is_empty());
    assert_eq!(t.dateien(), vorher);
    t.bilder.insert(1, bild);
    t.stand(0).bleibt = false;
    t.los(false);
    assert_eq!(t.namen().len(), 1);
}

/// Zeitraum eingegrenzt oder Ordner abgewählt: Das Bild geht, die Entscheidung bleibt.
#[test]
fn nicht_mehr_dabei_kommt_in_den_papierkorb_und_zurueck() {
    let mut t = Test::neu();
    let fremd = fremdes(&t);
    for nr in 0..4 {
        t.ja(nr);
    }
    t.los(false);
    let vorher = t.dateien();
    let datei = |t: &Test, nr: usize| t.a.fotos[&t.bilder[nr].info.id].datei.clone().unwrap();
    let (raus, von_hand) = (datei(&t, 0), datei(&t, 1));
    fs::write(t.ziel().join(&von_hand), "von Hand").unwrap();

    // Zwei gehören nicht mehr dazu, der Ordner des dritten fehlt nur gerade.
    let alle = t.bilder.clone();
    t.raus = alle[..2].iter().map(|b| b.info.id.clone()).collect();
    t.bilder.drain(..3);
    t.los(false);
    let mut soll = vorher.clone();
    soll.remove(&raus);
    soll.insert(von_hand, b"von Hand".to_vec());
    assert_eq!(t.dateien(), soll);
    assert_eq!(t.papierkorb(), 1);
    assert!(
        alle[..4]
            .iter()
            .all(|b| t.a.entscheidung(&b.info.id) == Some(Entscheidung::Ja))
    );

    t.raus.clear();
    t.bilder = alle;
    t.los(false);
    soll.insert(raus.clone(), vorher[&raus].clone());
    assert_eq!(t.dateien(), soll);
    assert_eq!(t.papierkorb(), 0);
    assert!(
        fremd
            .iter()
            .all(|(name, inhalt)| soll.get(name) == Some(inhalt))
    );
}

#[test]
fn zwei_auswahlen_im_selben_ordner() {
    let mut t = Test::neu();
    t.ja(0);
    t.los(false);
    let mut b = t.a.clone();
    b.id = AuswahlId("b2".into());
    b.fotos.values_mut().for_each(|f| f.datei = None);
    let a = std::mem::replace(&mut t.a, b);
    t.los(false);
    assert_eq!(t.namen(), ["Quer/bild0 (2).jpg", "Quer/bild0.jpg"]);
    // die Kopie des Stands lässt die Liste stehen
    let (ablage, _) = Ablage::laden(crate::orte::Orte::in_ordner(t.ordner.path().join("p")));
    ablage.kopie_sichern(&a).unwrap();
    t.nein(0);
    t.los(false);
    assert_eq!(t.namen(), ["Quer/bild0.jpg"]);
}

#[test]
fn liste_mit_fremden_pfaden_richtet_nichts_an() {
    let mut t = Test::neu();
    t.ja(0);
    t.los(false);
    let original = t.ordner.path().join("original.jpg");
    fs::write(&original, "original").unwrap();
    let liste = t.ziel().join(".foto-sortierer.json");
    let text = fs::read_to_string(&liste).unwrap();
    for boese in [
        "../original.jpg",
        "Quer/../../original.jpg",
        "Quer/..\\original.jpg",
    ] {
        let boese = serde_json::to_string(boese).unwrap();
        fs::write(&liste, text.replace("\"Quer/bild0.jpg\"", &boese)).unwrap();
        t.nein(0);
        t.roh(false, None);
        assert_eq!(fs::read(&original).unwrap(), b"original");
    }
}

#[test]
fn stoerungen_werden_verstaendlich_gemeldet() {
    let mut t = Test::neu();
    t.ja(0);
    t.ja(1);
    let mut umgebung = Umgebung {
        rechnen: &|bild| {
            if bild.ordner == "Ordner 0" {
                return Err("Das Foto ist beschädigt.".into());
            }
            Ok(vec![1; 100])
        },
        frei: &|_| Some(RESERVE),
        weiter: &|| true,
        jetzt: t.jetzt,
        gleichzeitig: 4,
    };
    let e = abgleichen(&t.a, &t.bilder, &t.raus, false, &umgebung);
    assert!(matches!(e.fehler, Some(Fehler::Voll)));
    assert_eq!(t.namen().len(), 0);
    umgebung.frei = &|_| Some(RESERVE + 100);
    let e = abgleichen(&t.a, &t.bilder, &t.raus, false, &umgebung);
    assert!(e.fehler.is_none());
    assert_eq!(e.misslungen.len(), 1);
    t.melden(&e);
    assert_eq!(t.namen().len(), 1);

    fs::rename(t.ziel(), t.ordner.path().join("weg")).unwrap();
    let e = abgleichen(&t.a, &t.bilder, &t.raus, false, &umgebung);
    assert!(matches!(e.fehler, Some(Fehler::Fehlt(_))));
    assert!(e.geloescht.is_empty() && e.abgelegt.is_empty());
    assert!(!t.ziel().exists());
}

/// Der Bilderrahmen-Swiper bleibt benutzbar: Wo er ablegt, entsteht und verschwindet nichts.
#[test]
fn zielordner_des_vorgaengers_bleibt_unberuehrt() {
    let mut t = Test::neu();
    for ordner in ["Quer", "Hochkant"] {
        fs::create_dir_all(t.ziel().join(ordner)).unwrap();
        fs::write(t.ziel().join(ordner).join("0001_bild0.jpg"), "alt").unwrap();
    }
    fs::write(t.ziel().join(".bilderrahmen_status.json"), "{}").unwrap();
    let vorher = t.dateien();
    let eintraege = |t: &Test| fs::read_dir(t.ziel()).unwrap().count();
    t.ja(0);
    let ablage = Ablage::laden(crate::orte::Orte::in_ordner(t.ordner.path())).0;
    for ort in [t.ziel(), t.ziel().join("Quer")] {
        t.a.ablage.ort = ort.to_string_lossy().into_owned();
        let ergebnis = t.roh(true, None);
        assert!(matches!(ergebnis.fehler, Some(Fehler::Vorgaenger(_))));
        assert!(ablage.kopie_sichern(&t.a).unwrap().is_none());
    }
    assert_eq!(t.dateien(), vorher);
    assert_eq!(eintraege(&t), 3);
}

#[test]
fn originale_im_zielordner_bleiben_unberuehrt() {
    let mut t = Test::neu();
    fs::create_dir_all(t.ziel()).unwrap();
    let alt = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    for nr in 0..4 {
        let pfad = t.ziel().join(format!("bild{nr}.jpg"));
        fs::write(&pfad, format!("original {nr}")).unwrap();
        let datei = fs::File::options().write(true).open(&pfad).unwrap();
        datei.set_modified(alt).unwrap();
        let mut rechte = datei.metadata().unwrap().permissions();
        rechte.set_readonly(true);
        fs::set_permissions(&pfad, rechte).unwrap();
    }
    t.a.ablage.getrennt = false;
    let mut z = Zufall(7);
    for _ in 0..60 {
        aendern(&mut t, &mut z);
        t.bilder
            .iter_mut()
            .for_each(|b| b.bearbeitung.lage = Lage::Quer);
        t.los(false);
    }
    for nr in 0..4 {
        let pfad = t.ziel().join(format!("bild{nr}.jpg"));
        assert_eq!(fs::read_to_string(&pfad).unwrap(), format!("original {nr}"));
        assert_eq!(fs::metadata(&pfad).unwrap().modified().unwrap(), alt);
    }
}

#[test]
fn fertige_bilder_zaehlen_beim_suchen_nicht_als_fotos() {
    let mut t = Test::neu();
    t.a.ablage.getrennt = false;
    fs::create_dir_all(t.ziel()).unwrap();
    fs::write(t.ziel().join("urlaub.jpg"), "x").unwrap();
    t.ja(0);
    t.los(false);
    let fund = crate::suche::ordner_lesen(&t.ziel(), &[], &mut || true).unwrap();
    let namen: Vec<_> = fund.fotos.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(namen, ["urlaub"]);
}

#[test]
fn angefangener_umzug_nimmt_keinen_fremden_inhalt_mit() {
    let mut t = Test::neu();
    t.ja(0);
    t.los(false);
    let ort = t.stand(0).datei.clone().unwrap();
    t.nein(0);
    // Die Liste ist geschrieben, die Bewegung in den Papierkorb steht noch aus.
    assert!(t.roh(false, Some(1)).fehler.is_some());
    let fremd = austauschen(&t.ziel().join(&ort));
    t.los(false);
    t.jetzt += 15 * TAG;
    t.los(false);
    t.pruefen(&BTreeMap::from([(ort, fremd)]));
}

#[test]
fn ersetzte_fassung_bleibt_nach_abbruch_im_papierkorb_bekannt() {
    let mut t = Test::neu();
    t.ja(0);
    t.los(false);
    t.bilder[0].bearbeitung.zoom = 2.0;
    // Beide Dateien sind angekommen, nur die Bestätigung in der Liste fehlt.
    assert!(t.roh(false, Some(5)).fehler.is_some());
    t.pruefen(&BTreeMap::new());
    assert_eq!(t.papierkorb(), 1);
    t.jetzt += 15 * TAG;
    t.los(false);
    t.pruefen(&BTreeMap::new());
    assert_eq!(t.papierkorb(), 0);
}
