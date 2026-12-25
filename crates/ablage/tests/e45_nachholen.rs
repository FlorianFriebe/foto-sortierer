//! Paket E45: noch einmal übernehmen, nachdem beim ersten Mal etwas fehlte, und was den Vorgänger
//! dabei stören könnte.
#![allow(clippy::unwrap_used)]
#![allow(clippy::disallowed_methods)] // legt Testdateien an

mod vorgaenger;

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use ablage::ausgabe::{Fehler, probe::pruefen};
use ablage::uebernahme::{Uebernahme, finden, uebernehmen, zielordner_schuetzen};
use chrono::{NaiveDate, NaiveDateTime};
use kern::anwenden::anwenden;
use kern::auswahl::{Auswahl, Entscheidung, FotoStand};
use kern::befehl::{Auftrag, Befehl, Meldung};
use kern::einstellungen::Einstellungen;
use kern::zuschnitt::lage;
use kern::zustand::{Zeit, Zustand};

use vorgaenger::{FORTSCHRITT, FOTOS, abbild, anlegen, einstellungen, quelle, sicherung};

/// Der Foto-Sortierer neben einem Vorgänger, beide in einem Ordner, der danach verschwindet.
struct Test {
    ordner: tempfile::TempDir,
    z: Zustand,
}

impl Test {
    fn neu() -> Self {
        let ordner = tempfile::tempdir().unwrap();
        anlegen(ordner.path(), &|ordner, name, _| {
            fs::create_dir_all(ordner).unwrap();
            fs::write(ordner.join(name), name).unwrap();
        });
        let zeit = Zeit {
            ms: 0,
            uhr: jetzt(),
        };
        let z = Zustand::neu(Einstellungen::default(), vec![], zeit);
        Self { ordner, z }
    }

    fn pfad(&self, darin: &str) -> PathBuf {
        self.ordner.path().join(darin)
    }

    fn los(&mut self, befehl: Befehl) -> Vec<Auftrag> {
        let jetzt = self.z.jetzt;
        anwenden(&mut self.z, befehl, jetzt)
    }

    /// Einmal „Übernehmen“. Beim Vorgänger bleibt dabei alles beim Alten.
    fn holen(&mut self) -> Vec<Auftrag> {
        let quelle = quelle(self.ordner.path());
        let gefunden = Meldung::VorgaengerGefunden(finden(&quelle));
        self.los(Befehl::Gemeldet(gefunden));
        self.los(Befehl::VorgaengerUebernehmen);
        self.los(Befehl::Gemeldet(match self.lesen() {
            Ok(alles) => Meldung::VorgaengerGelesen(Box::new(alles)),
            Err(grund) => Meldung::VorgaengerUnlesbar(grund),
        }))
    }

    fn lesen(&self) -> Result<Uebernahme, String> {
        let vorher = abbild(self.ordner.path());
        let alles = uebernehmen(&quelle(self.ordner.path()), &masse, jetzt());
        assert!(vorher == abbild(self.ordner.path()), "nur gelesen");
        alles
    }

    /// Was auf der Karte steht. Ohne Karte nichts.
    fn karte(&self) -> &[String] {
        match self.z.vorgaenger {
            Some(_) => &self.z.einstellungen.vorgaenger.rest,
            None => &[],
        }
    }

    fn auswahl(&self, name: &str) -> &Auswahl {
        self.z.auswahlen.iter().find(|a| a.name == name).unwrap()
    }

    /// Jede Entscheidung steht nur in einer Auswahl.
    fn nichts_doppelt(&self) {
        let mut wo: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for a in &self.z.auswahlen {
            for foto in a.fotos.keys() {
                wo.entry(foto.als_text()).or_default().push(&a.name);
            }
        }
        wo.retain(|_, namen| namen.len() > 1);
        assert_eq!(wo, BTreeMap::new());
    }

    fn stick(&self) {
        fotos(&self.pfad("Stick/Alt"));
    }

    fn einstellungen_aendern(&self, aendern: impl FnOnce(&str) -> String) {
        let pfad = einstellungen(self.ordner.path());
        let vorher = fs::read_to_string(&pfad).unwrap();
        let nachher = aendern(&vorher);
        assert_ne!(vorher, nachher);
        fs::write(pfad, nachher).unwrap();
    }
}

/// Die beiden Fotos vom Stick, überall gleich groß und gleich alt.
fn fotos(ordner: &Path) {
    fs::create_dir_all(ordner).unwrap();
    for name in ["IMG_31.jpg", "IMG_32.jpg"] {
        fs::write(ordner.join(name), name).unwrap();
        let datei = File::options().write(true).open(ordner.join(name)).unwrap();
        let zeit = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        datei.set_modified(zeit).unwrap();
    }
}

fn masse(foto: &Path) -> Option<(u32, u32)> {
    let name = foto.file_name()?;
    let bekannt = FOTOS.iter().find(|(_, n, _)| name == *n);
    Some(bekannt.map_or((600, 400), |(_, _, groesse)| *groesse))
}

fn jetzt() -> NaiveDateTime {
    let tag = NaiveDate::from_ymd_opt(2100, 1, 1).unwrap();
    tag.and_hms_opt(12, 0, 0).unwrap()
}

fn namen(a: &Auswahl) -> Vec<String> {
    let namen = a.fotos.keys().map(|f| f.als_text().rsplit('\\').next());
    namen.map(|n| n.unwrap()[..6].to_owned()).collect()
}

// ---- Nachholen ----

#[test]
fn ein_fehlendes_foto_kommt_beim_naechsten_mal() {
    let mut t = Test::neu();
    t.stick();
    let (foto, weg) = (t.pfad("Fotos/Berge/IMG_11.jpg"), t.pfad("weg.jpg"));
    fs::rename(&foto, &weg).unwrap();
    t.holen();
    assert_eq!(t.auswahl("Sommer 2025").fotos.len(), 6);
    assert_eq!(t.karte().len(), 1, "{:?}", t.karte());
    assert!(t.karte()[0].contains("fehlt 1 entschiedenes Foto"));

    // Solange es fehlt, bleibt die Karte.
    t.holen();
    assert_eq!(t.karte().len(), 1, "{:?}", t.karte());

    // Inzwischen ist eines hier anders entschieden.
    let nr = t.z.auswahlen.iter().position(|a| a.name == "Sommer 2025");
    let mut fotos = t.z.auswahlen[nr.unwrap()].fotos.iter_mut();
    let (anders, stand) = fotos
        .find(|(f, _)| f.als_text().contains("img_01"))
        .unwrap();
    stand.entscheidung = Some(Entscheidung::Nein);
    let anders = anders.clone();

    fs::rename(&weg, &foto).unwrap();
    t.holen();
    let a = t.auswahl("Sommer 2025");
    assert_eq!(a.fotos.len(), 7);
    assert!(namen(a).contains(&"img_11".into()));
    assert_eq!(a.entscheidung(&anders), Some(Entscheidung::Nein));
    assert!(t.z.vorgaenger.is_none(), "jetzt ist alles da");
    t.nichts_doppelt();
}

#[test]
fn unlesbare_entscheidungen_kommen_beim_naechsten_mal() {
    let mut t = Test::neu();
    t.stick();
    let ziel = t.pfad("Rahmen Oma");
    let orte = [ziel.join(FORTSCHRITT), sicherung(t.ordner.path(), &ziel)];
    let gut = fs::read(&orte[0]).unwrap();
    for ort in &orte {
        fs::write(ort, "{").unwrap();
    }
    t.holen();
    assert!(t.auswahl("Oma").fotos.is_empty());
    assert!(t.karte()[0].contains("auch nicht aus der Sicherung"));
    for ort in &orte {
        fs::write(ort, &gut).unwrap();
    }
    t.holen();
    assert_eq!(namen(t.auswahl("Oma")), ["img_21", "img_22"]);
    assert!(t.z.vorgaenger.is_none());
    t.nichts_doppelt();
}

/// Ein einzelner kaputter Eintrag, auch wenn er der einzige in seinem Ordner ist.
#[test]
fn beschaedigte_eintraege_kommen_beim_naechsten_mal() {
    let mut t = Test::neu();
    let datei = t.pfad("Rahmen Wohnzimmer").join(FORTSCHRITT);
    let gut = fs::read_to_string(&datei).unwrap();
    let mut stand: serde_json::Value = serde_json::from_str(&gut).unwrap();
    for (pfad, eintrag) in stand["bilder"].as_object_mut().unwrap() {
        if pfad.contains("IMG_3") {
            *eintrag = 5.into();
        } else if pfad.contains("IMG_13") {
            eintrag["d"] = "vielleicht".into();
        }
    }
    t.stick();
    fs::write(&datei, stand.to_string()).unwrap();
    t.holen();
    assert_eq!(t.auswahl("Sommer 2025").fotos.len(), 6);
    assert!(t.auswahl("Wohnzimmer").fotos.is_empty());
    assert_eq!(t.karte().len(), 2, "{:?}", t.karte());
    fs::write(&datei, gut).unwrap();
    t.holen();
    assert_eq!(t.auswahl("Sommer 2025").fotos.len(), 7);
    assert_eq!(namen(t.auswahl("Wohnzimmer")), ["img_31", "img_32"]);
    assert!(t.z.vorgaenger.is_none());
    t.nichts_doppelt();
}

/// Fertige Auswahlen nimmt der Vorgänger aus seiner Liste. Ihre Fotos stehen dann nur noch beim
/// Zielordner.
#[test]
fn dort_inzwischen_fertig_wird_nicht_doppelt() {
    let mut t = Test::neu();
    t.holen();
    let vorher = t.z.auswahlen.clone();
    assert_eq!(vorher.len(), 3);
    t.einstellungen_aendern(|text| {
        let von = text.find(",(id:1,").unwrap();
        let ende = text[von..].find("],date_filter:None,copy_order");
        format!("{}{}", &text[..von], &text[von + ende.unwrap()..])
    });
    t.holen();
    assert_eq!(t.z.auswahlen, vorher);

    // Auch die mit dem fehlenden Stick: Er kommt dorthin, wo er schon steht.
    t.stick();
    t.holen();
    assert_eq!(t.z.auswahlen.len(), 3);
    assert_eq!(namen(t.auswahl("Wohnzimmer")), ["img_31", "img_32"]);
    t.nichts_doppelt();
}

#[test]
fn neue_ordner_kommen_dazu_entfernte_nicht_wieder() {
    let mut t = Test::neu();
    t.holen();
    let sommer = t.auswahl("Sommer 2025").id.clone();
    t.los(Befehl::AuswahlEntfernen(sommer));
    // Dort kommt noch ein Ordner in dieselbe Auswahl.
    let neu = t.pfad("Fotos/Neu");
    fotos(&neu);
    let datei = t.pfad("Rahmen Wohnzimmer").join(FORTSCHRITT);
    let mut stand: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&datei).unwrap()).unwrap();
    let foto = neu.join("IMG_31.jpg").to_string_lossy().into_owned();
    stand["bilder"][foto] = serde_json::json!({ "d": "skip" });
    fs::write(&datei, stand.to_string()).unwrap();
    t.holen();
    assert_eq!(
        t.z.auswahlen.len(),
        2,
        "der Ordner gehört zu keiner Auswahl"
    );
    let a = t.auswahl("Wohnzimmer");
    assert_eq!((a.ordner.len(), namen(a)), (2, vec!["img_31".to_owned()]));

    // „Rückgängig“ bringt die entfernte zurück, und immer noch ist nichts doppelt.
    t.los(Befehl::Rueckgaengig);
    assert_eq!(t.z.auswahlen.len(), 3);
    t.nichts_doppelt();
}

#[test]
fn ein_selbst_gewaehlter_ordner_bleibt() {
    let mut t = Test::neu();
    t.holen();
    let kopie = t.pfad("Kopie");
    fotos(&kopie);
    let id = t.auswahl("Wohnzimmer").id.clone();
    let nr = t.z.auswahlen.iter().position(|a| a.id == id).unwrap();
    let alt = t.z.auswahlen[nr].ordner[0].pfad.clone();
    let fund = ablage::suche::ordner_lesen(&kopie, &[], &mut || true).unwrap();
    let ids: Vec<_> = fund.fotos.iter().map(|f| f.id.clone()).collect();
    let neu = kopie.to_string_lossy().into_owned();
    t.los(Befehl::Gemeldet(Meldung::ErsatzGelesen {
        auswahl: id.clone(),
        alt,
        ordner: neu.clone(),
        fotos: fund.fotos,
    }));
    assert_eq!(t.z.auswahlen[nr].ordner[0].pfad, neu);
    // Eines ist dort schon entschieden, sein fertiges Bild liegt im neuen Zielordner.
    let eigen = FotoStand {
        entscheidung: Some(Entscheidung::Nein),
        datei: Some("Quer/001.jpg".into()),
        ..Default::default()
    };
    t.z.auswahlen[nr]
        .fotos
        .insert(ids[0].clone(), eigen.clone());
    t.z.auswahlen[nr].ablage.ort = t.pfad("Neues Ziel").to_string_lossy().into_owned();

    // Ohne den Stick bleibt der Satz stehen, mit ihm kommt nur das andere Foto dazu.
    t.holen();
    assert!(t.karte()[0].contains("Kopie fehlen noch die Entscheidungen aus"));
    t.stick();
    let auftraege = t.holen();
    let a = &t.z.auswahlen[nr];
    let pfade: Vec<_> = a.ordner.iter().map(|o| &o.pfad).collect();
    assert_eq!(pfade, [&neu], "der selbst gewählte Ordner");
    assert_eq!(
        a.fotos.len(),
        2,
        "nichts hängt an einem Ordner, den es hier nicht gibt"
    );
    assert_eq!(a.fotos[&ids[0]], eigen, "samt fertigem Bild");
    assert_eq!(a.entscheidung(&ids[1]), Some(Entscheidung::Nein));
    assert!(auftraege.contains(&Auftrag::Abgleichen(id)));
    assert!(t.z.vorgaenger.is_none());
}

/// In dem selbst gewählten Ordner fehlt eines der Fotos. Dann ist nicht „alles da“.
#[test]
fn was_im_gewaehlten_ordner_fehlt_steht_auf_der_karte() {
    let mut t = Test::neu();
    t.holen();
    let kopie = t.pfad("Kopie");
    fotos(&kopie);
    fs::remove_file(kopie.join("IMG_32.jpg")).unwrap();
    let fund = ablage::suche::ordner_lesen(&kopie, &[], &mut || true).unwrap();
    let a = t.auswahl("Wohnzimmer");
    let ersatz = Meldung::ErsatzGelesen {
        auswahl: a.id.clone(),
        alt: a.ordner[0].pfad.clone(),
        ordner: kopie.to_string_lossy().into_owned(),
        fotos: fund.fotos,
    };
    t.los(Befehl::Gemeldet(ersatz));
    t.stick();
    t.holen();
    assert_eq!(namen(t.auswahl("Wohnzimmer")), ["img_31"]);
    assert_eq!(t.karte().len(), 1);
    assert!(t.karte()[0].contains("Kopie fehlt 1 entschiedenes Foto"));
}

/// Beim zweiten Mal kommen keine Stile und Vorlagen wieder, die hier jemand gelöscht hat.
#[test]
fn geloeschte_stile_und_vorlagen_bleiben_weg() {
    let mut t = Test::neu();
    t.holen();
    assert_eq!(t.z.einstellungen.stile.len(), 1);
    t.z.einstellungen.stile.clear();
    t.z.einstellungen.vorlagen.remove(0);
    let vorher = t.z.einstellungen.clone();
    t.holen();
    assert_eq!(t.z.einstellungen.stile, vorher.stile);
    assert_eq!(t.z.einstellungen.vorlagen, vorher.vorlagen);
}

// ---- Der Vorgänger läuft noch ----

/// Er leert die Einstellungen beim Speichern erst und schreibt sie dann.
#[test]
fn waehrend_er_speichert_wird_gewartet() {
    let mut t = Test::neu();
    let pfad = einstellungen(t.ordner.path());
    let gut = fs::read(&pfad).unwrap();
    for halb in [&gut[..0], &gut[..gut.len() / 2]] {
        fs::write(&pfad, halb).unwrap();
        let (ort, ganz) = (pfad.clone(), gut.clone());
        let speichert = thread::spawn(move || {
            thread::sleep(Duration::from_millis(300));
            fs::write(ort, ganz).unwrap();
        });
        let fund = finden(&quelle(t.ordner.path()));
        speichert.join().unwrap();
        assert_eq!((fund.auswahlen, fund.unlesbar.len()), (3, 0));
    }

    // Bleibt sie unlesbar, kommt nichts herüber, auch nicht ersatzweise aus der Sicherung.
    fs::write(&pfad, "").unwrap();
    t.holen();
    assert!(t.z.auswahlen.is_empty());
    let karte = t.z.vorgaenger.as_ref().unwrap();
    assert!(!karte.laeuft && !t.z.einstellungen.vorgaenger.uebernommen);
    assert!(karte.fund.unlesbar[0].contains("Schließ ihn"));
    fs::write(&pfad, gut).unwrap();
    t.holen();
    assert_eq!(t.z.auswahlen.len(), 3);
    t.nichts_doppelt();
}

#[cfg(windows)]
#[test]
fn gesperrte_dateien_werden_abgewartet_oder_genannt() {
    use std::os::windows::fs::OpenOptionsExt;
    let sperren = |pfad: &Path| {
        let mut offen = File::options();
        offen.read(true).share_mode(0).open(pfad).unwrap()
    };
    let t = Test::neu();
    let pfad = einstellungen(t.ordner.path());
    let quelle = quelle(t.ordner.path());
    let gesperrt = sperren(&pfad);
    let laeuft = thread::spawn(move || {
        thread::sleep(Duration::from_millis(300));
        drop(gesperrt);
    });
    assert_eq!(finden(&quelle).auswahlen, 3);
    laeuft.join().unwrap();

    let gesperrt = sperren(&pfad);
    assert!(uebernehmen(&quelle, &masse, jetzt()).is_err());
    drop(gesperrt);

    // Ist nur der Fortschritt gesperrt, gilt die Sicherung.
    let gesperrt = sperren(&t.pfad("Rahmen Oma").join(FORTSCHRITT));
    let alles = uebernehmen(&quelle, &masse, jetzt()).unwrap();
    drop(gesperrt);
    let oma = alles.auswahlen.iter().find(|a| a.name == "Oma").unwrap();
    assert_eq!(oma.fotos.len(), 2);
}

#[test]
fn schreibgeschuetztes_wird_gelesen_und_bleibt_es() {
    let mut t = Test::neu();
    t.stick();
    let dateien: Vec<_> = abbild(t.ordner.path()).into_keys().collect();
    let setzen = |an: bool| {
        for datei in &dateien {
            let mut rechte = fs::metadata(datei).unwrap().permissions();
            rechte.set_readonly(an);
            fs::set_permissions(datei, rechte).unwrap();
        }
    };
    setzen(true);
    t.holen();
    let geschuetzt = |d: &PathBuf| fs::metadata(d).unwrap().permissions().readonly();
    let noch = dateien.iter().all(geschuetzt);
    setzen(false); // sonst ließe sich der Ordner nicht aufräumen
    assert!(noch, "der Schreibschutz ist noch da");
    assert_eq!(t.z.auswahlen.len(), 3);
    assert!(t.z.vorgaenger.is_none(), "{:?}", t.karte());
}

#[test]
fn sehr_grosse_dateien() {
    // 30.000 Entscheidungen, deren Fotos alle weg sind
    let mut t = Test::neu();
    t.stick();
    let ordner = t.pfad("Fotos/Meer").to_string_lossy().into_owned();
    let datei = t.pfad("Rahmen Oma").join(FORTSCHRITT);
    let mut stand: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&datei).unwrap()).unwrap();
    for nr in 0..30_000 {
        stand["bilder"][format!("{ordner}\\Foto {nr:05}.jpg")] = serde_json::json!({"d": "skip"});
    }
    fs::write(&datei, stand.to_string()).unwrap();
    let anfang = Instant::now();
    t.holen();
    t.holen();
    assert!(anfang.elapsed() < Duration::from_secs(60));
    assert_eq!(t.karte().len(), 1);
    assert!(t.karte()[0].contains("fehlen 30000 entschiedene Fotos"));

    // So groß wird keine echte. Sie wird gar nicht erst ganz gelesen.
    let t = Test::neu();
    let riesig = |pfad: &Path| {
        let datei = File::options().write(true).open(pfad).unwrap();
        datei.set_len(65 * 1024 * 1024).unwrap();
    };
    let ziel = t.pfad("Rahmen Oma");
    riesig(&ziel.join(FORTSCHRITT));
    riesig(&sicherung(t.ordner.path(), &ziel));
    let quelle = quelle(t.ordner.path());
    let fund = finden(&quelle);
    assert!(fund.unlesbar[0].contains("größer als 64 MB"), "{fund:?}");
    assert_eq!(fund.auswahlen, 3, "das Übrige geht");
    riesig(&einstellungen(t.ordner.path()));
    let grund = uebernehmen(&quelle, &masse, jetzt()).unwrap_err();
    assert!(grund.contains("größer als 64 MB"), "{grund}");
}

// ---- Zielordner ----

#[test]
fn der_alte_zielordner_ist_auf_jedem_weg_geschuetzt() {
    let t = Test::neu();
    let ziel = t.pfad("Rahmen Wohnzimmer");
    let abgelehnt = |ort: &Path| {
        let vorher = abbild(t.ordner.path());
        let ergebnis = pruefen(ort, &|_| None);
        assert!(vorher == abbild(t.ordner.path()), "auch keine Zeit");
        matches!(ergebnis, Err(Fehler::Vorgaenger(_)))
    };
    assert!(abgelehnt(&ziel.join("Neu")) && abgelehnt(&ziel.join("Quer/Neu")));
    #[cfg(windows)]
    {
        let link = t.pfad("Bilder am Rahmen");
        let mut cmd = std::process::Command::new("cmd");
        cmd.args(["/c", "mklink", "/J"]).arg(&link);
        assert!(
            cmd.arg(ziel.join("Quer"))
                .output()
                .unwrap()
                .status
                .success()
        );
        assert!(abgelehnt(&link) && abgelehnt(&link.join("Neu")));
    }

    // Ohne die Datei darin kennt ihn das Programm vom Start.
    zielordner_schuetzen(&quelle(t.ordner.path()));
    fs::remove_file(ziel.join(FORTSCHRITT)).unwrap();
    assert!(abgelehnt(&ziel) && abgelehnt(&ziel.join("Neu")));
    let gross = ziel.to_string_lossy().to_uppercase();
    assert!(abgelehnt(Path::new(&gross)));
    let daneben = t.pfad("Rahmen Wohnzimmer 2");
    assert!(pruefen(&daneben, &|_| None).is_ok(), "nur der gleiche Name");
}

// ---- Übersetzen ----

/// Eine Wand der Collage steht mit Aufzählungen als bloßen Wörtern in den Einstellungen.
#[test]
fn eine_collage_stoert_nicht() {
    let mut t = Test::neu();
    t.einstellungen_aendern(|text| {
        let wand = r#"[(name:"Flur",w:200.0,pieces:[(photo:Some("Q:\\a.jpg"),size:"10x15",x:1.5,pinned:false)],hero:None,arrange:Lueckenlos,fill:(shares:[("10x15",70.0)]),export:(cut:WeissLinie,reserve_mm:3.0))]"#;
        let wand = wand.replace('\\', r"\\").replace('"', "\\\"");
        text.replace("walls:[]", &format!("walls:{wand}"))
    });
    t.holen();
    assert_eq!(t.auswahl("Sommer 2025").fotos.len(), 7);
}

#[test]
fn lange_pfade_und_umlaute() {
    let mut t = Test::neu();
    let mut lang = t.pfad("Föhn & Übermut");
    for nr in 0..8 {
        lang.push(format!("{nr}-ein ziemlich langer Ordnername mit ß und é"));
    }
    fs::create_dir_all(&lang).unwrap();
    let foto = lang.join("Ä 😀.jpg");
    fs::write(&foto, "x").unwrap();
    assert!(foto.as_os_str().len() > 300);
    let datei = t.pfad("Rahmen Oma").join(FORTSCHRITT);
    let mut stand: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&datei).unwrap()).unwrap();
    stand["bilder"][foto.to_str().unwrap()] = serde_json::json!({ "d": "skip" });
    fs::write(&datei, stand.to_string()).unwrap();
    t.stick();
    t.holen();
    assert!(t.z.vorgaenger.is_none(), "{:?}", t.karte());
    let da = |a: &Auswahl| a.fotos.keys().any(|f| f.als_text().contains("ä 😀.jpg"));
    assert!(t.z.auswahlen.iter().any(da));
}

/// `crop_rect` aus dem Vorgänger, wortgleich in der Rechnung.
fn alter_ausschnitt(w: f32, h: f32, ratio: f32, mitte: [f32; 2], zoom: f32) -> [f32; 4] {
    let (mut cw, mut ch) = if w / h > ratio {
        (h * ratio, h)
    } else {
        (w, w / ratio)
    };
    let zoom = zoom.clamp(1.0, 8.0);
    cw /= zoom;
    ch /= zoom;
    let x = (mitte[0] * w - cw / 2.0).clamp(0.0, (w - cw).max(0.0));
    let y = (mitte[1] * h - ch / 2.0).clamp(0.0, (h - ch).max(0.0));
    [x / w, y / h, cw / w, ch / h]
}

/// Auflösung und Formate, wie man sie dort eintippt, dazu das Verhältnis quer und hochkant.
const RAHMEN: [(&str, &str, &str, f32, f32); 10] = [
    ("1280x800", "16:9", "9:16", 1.6, 0.625),
    ("800 x 1280", "", "", 1.6, 0.625),
    ("", "3:2", "4:5", 1.5, 0.8),
    ("", "15,2:10,2", "10,2:15,2", 15.2 / 10.2, 10.2 / 15.2),
    ("", "1:1", "1:1", 1.0, 1.0),
    ("", "5:4", "2:3", 1.25, 2.0 / 3.0),
    ("", "9:16", "16:9", 0.5625, 16.0 / 9.0),
    ("", "Quatsch", "", 16.0 / 9.0, 0.5625),
    ("1366x768", "", "", 1366.0 / 768.0, 768.0 / 1366.0),
    ("", "2.35", "0.5", 2.35, 0.5),
];

/// 960 Ausschnitte: jeder Rahmen mit jeder Drehung, Lage und Stelle, nachgerechnet wie dort.
#[test]
fn jeder_ausschnitt_wie_im_vorgaenger() {
    let stellen = [
        ([0.5, 0.5], 1.0, 0.0),
        ([0.3, 0.7], 1.7, -4.0),
        ([0.9, 0.1], 3.0, 12.5),
        ([0.45, 0.62], 1.2, 0.0),
    ];
    let mut faelle = Vec::new();
    for hoch in [false, true] {
        for rot in 0..4_u8 {
            for orient in [None, Some("Quer"), Some("Hochkant")] {
                faelle.extend(
                    stellen.map(|(mitte, zoom, winkel)| (hoch, rot, orient, mitte, zoom, winkel)),
                );
            }
        }
    }
    for (frame, quer, hochkant, vq, vh) in RAHMEN {
        // Alle Fälle eines Rahmens in einem Stand, ein Foto je Fall
        let ordner = tempfile::tempdir().unwrap();
        let ziel = ordner.path().join("Rahmen");
        let fotos = ordner.path().join("Größe");
        for neu in [&ziel, &fotos] {
            fs::create_dir_all(neu).unwrap();
        }
        let foto = |nr: usize, hoch: bool| {
            let art = if hoch { "hoch" } else { "quer" };
            fotos.join(format!("{nr:03} {art}.jpg"))
        };
        let mut bilder = serde_json::Map::new();
        for (nr, (hoch, rot, orient, [cx, cy], zoom, winkel)) in faelle.iter().enumerate() {
            let pfad = foto(nr, *hoch);
            fs::write(&pfad, "x").unwrap();
            let edit = serde_json::json!({
                "rot": rot, "orient": orient, "cx": cx, "cy": cy, "zoom": zoom, "angle": winkel,
                "fill": false, "bg": null, "tone": {"auto": false, "bright": 0, "contrast": 0}
            });
            let eintrag = serde_json::json!({ "d": "keep", "edit": edit });
            bilder.insert(pfad.to_str().unwrap().into(), eintrag);
        }
        let stand = serde_json::json!({ "version": 1, "bilder": bilder, "verlauf": [] });
        fs::write(ziel.join(FORTSCHRITT), stand.to_string()).unwrap();
        let app = einstellungen(ordner.path());
        fs::create_dir_all(app.parent().unwrap()).unwrap();
        let ort = ziel.to_str().unwrap();
        let innen =
            format!("(target:{ort:?},frame:{frame:?},ratio_quer:{quer:?},ratio_hoch:{hochkant:?})");
        fs::write(app, format!("{{\"app\":{innen:?}}}")).unwrap();

        let groesse = |pfad: &Path| match pfad.to_string_lossy().contains(" hoch") {
            true => Some((400, 600)),
            false => Some((600, 400)),
        };
        let alles = uebernehmen(&quelle(ordner.path()), &groesse, jetzt()).unwrap();
        let a = &alles.auswahlen[0];
        assert_eq!(a.fotos.len(), faelle.len());
        // Die Kennungen sortieren wie die Namen der Fotos.
        for (stand, fall) in a.fotos.values().zip(&faelle) {
            let (hoch, rot, orient, mitte, zoom, winkel) = *fall;
            let b = stand.bearbeitung.clone().unwrap();
            let (w, h) = if hoch { (400, 600) } else { (600, 400) };
            let z = lage((w, h), &b, &a.rahmen);
            let (w, h) = if rot % 2 == 1 { (h, w) } else { (w, h) };
            let steht = orient.map_or(h > w, |o| o == "Hochkant");
            let verhaeltnis = if steht { vh } else { vq };
            let soll = alter_ausschnitt(w as f32, h as f32, verhaeltnis, mitte, zoom);
            let ist = [z.x, z.y, z.breite, z.hoehe];
            let nah = ist.iter().zip(soll).all(|(a, b)| (a - b).abs() <= 0.004);
            let gerade = (z.begradigen - winkel).abs() <= 0.01 && z.drehung == rot;
            assert!(
                nah && gerade,
                "{frame} {quer} {hochkant} {fall:?}: {ist:?} statt {soll:?}"
            );
        }
    }
}
