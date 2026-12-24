//! Was mit eigenen Bildern geschieht, die jemand kopiert, geändert oder ausgetauscht hat.

use super::*;

fn zeit_verschieben(pfad: &Path, um: Duration) {
    let datei = fs::File::options().write(true).open(pfad).unwrap();
    let alt = datei.metadata().unwrap().modified().unwrap();
    datei.set_modified(alt + um).unwrap();
}

/// Alle Dateien im Zielordner, auch versteckte, ohne die Liste.
fn alles(ordner: &Path) -> Vec<PathBuf> {
    let mut dateien = Vec::new();
    for eintrag in fs::read_dir(ordner).unwrap().map(Result::unwrap) {
        if eintrag.path().is_dir() {
            dateien.extend(alles(&eintrag.path()));
        } else if !eintrag
            .file_name()
            .to_string_lossy()
            .starts_with(".foto-sortierer.")
        {
            dateien.push(eintrag.path());
        }
    }
    dateien.sort();
    dateien
}

fn teile(t: &Test) -> usize {
    let teil = |p: &PathBuf| p.extension().is_some_and(|e| e == "teil");
    alles(&t.ziel()).iter().filter(|p| teil(p)).count()
}

/// So sah die Liste aus, bevor sie sich den Inhalt merkte.
fn liste_veralten(t: &Test) {
    let liste = t.ziel().join(".foto-sortierer.json");
    let mut stand: crate::stand::Zielstand =
        serde_json::from_slice(&fs::read(&liste).unwrap()).unwrap();
    for d in stand.dateien.values_mut() {
        d.mehr.clear();
    }
    fs::write(liste, serde_json::to_vec(&stand).unwrap()).unwrap();
}

#[test]
fn andere_dateizeit_ergibt_kein_doppel() {
    for stunden in [1, 2, 24] {
        let mut t = Test::neu();
        for nr in 0..8 {
            t.ja(nr);
        }
        t.los(false);
        let vorher = t.dateien();
        for name in t.namen() {
            zeit_verschieben(&t.ziel().join(name), Duration::from_hours(stunden));
        }
        assert!(t.los(false).abgelegt.is_empty());
        assert_eq!(t.dateien(), vorher);
        // Danach geht alles weiter wie gewohnt, auch das Aufräumen.
        t.nein(0);
        t.bilder[1].bearbeitung.zoom = 2.0;
        t.a.ablage.getrennt = false;
        t.los(true);
        assert_eq!((t.namen().len(), t.papierkorb()), (7, 2));
        t.jetzt += 15 * TAG;
        t.los(false);
        assert_eq!(t.papierkorb(), 0);
    }
}

#[test]
fn neue_zeit_wird_nur_einmal_nachgelesen() {
    let mut t = Test::neu();
    t.ja(0);
    t.los(false);
    let ort = t.ziel().join(t.stand(0).datei.clone().unwrap());
    zeit_verschieben(&ort, Duration::from_hours(5));
    t.los(false);
    let liste = || fs::read(t.ziel().join(".foto-sortierer.json")).unwrap();
    let gemerkt = liste();
    assert!(t.roh(false, None).fehler.is_none());
    assert_eq!(liste(), gemerkt);
    let stand: serde_json::Value = serde_json::from_slice(&gemerkt).unwrap();
    let zeit = fs::metadata(&ort).unwrap().modified().unwrap();
    let zeit = zeit.duration_since(SystemTime::UNIX_EPOCH).unwrap();
    assert_eq!(
        stand["dateien"]["Quer/bild0.jpg"]["abdruck"]["geaendert"],
        zeit.as_secs()
    );
}

#[test]
fn von_hand_geaendertes_bleibt_ohne_doppel() {
    let mut t = Test::neu();
    for nr in [0, 2] {
        t.ja(nr);
    }
    t.los(false);
    let name = t.stand(0).datei.clone().unwrap();
    let ort = t.ziel().join(&name);
    fs::write(&ort, "von Hand bearbeitet").unwrap();
    for neu_zaehlen in [false, true] {
        assert!(t.los(neu_zaehlen).abgelegt.is_empty());
        assert_eq!(t.namen(), ["Quer/bild0.jpg", "Quer/bild1.jpg"]);
    }
    // Andere Namen gelten nur für das Bild, das noch uns gehört.
    t.a.ablage.name.teile = vec![Baustein::Nummer];
    t.los(true);
    assert_eq!(t.stand(0).datei.as_ref(), Some(&name));
    assert_eq!(t.namen(), ["Quer/001.jpg", "Quer/bild0.jpg"]);

    // Bei Nein bleibt es liegen, Rückgängig nimmt es wieder statt eines zweiten.
    t.nein(0);
    t.los(false);
    assert_eq!(t.stand(0).datei, None);
    t.jetzt += 15 * TAG;
    t.los(false);
    assert_eq!(fs::read(&ort).unwrap(), b"von Hand bearbeitet");
    t.ja(0);
    t.los(false);
    assert_eq!(t.stand(0).datei.as_ref(), Some(&name));
    assert_eq!(t.namen().len(), 2);
    assert_eq!(t.papierkorb(), 0);
}

#[test]
fn neue_bearbeitung_legt_neben_von_hand_geaendertes() {
    let mut t = Test::neu();
    t.ja(0);
    t.los(false);
    let name = t.stand(0).datei.clone().unwrap();
    fs::write(t.ziel().join(&name), "von Hand bearbeitet").unwrap();
    t.los(false);
    t.bilder[0].bearbeitung.zoom = 2.0;
    t.los(false);
    let fremd = BTreeMap::from([(name.clone(), b"von Hand bearbeitet".to_vec())]);
    t.pruefen(&fremd);
    assert_eq!(t.stand(0).datei.as_deref(), Some("Quer/bild0 (2).jpg"));
    t.nein(0);
    t.los(false);
    t.jetzt += 15 * TAG;
    t.los(false);
    t.pruefen(&fremd);
    assert_eq!(t.papierkorb(), 0);
    // Löscht der Nutzer seine Fassung, ist der Name wieder frei.
    fs::remove_file(t.ziel().join(&name)).unwrap();
    t.bilder[0].bearbeitung.zoom = 1.0;
    t.ja(0);
    t.los(false);
    t.pruefen(&BTreeMap::new());
    assert_eq!(t.stand(0).datei, Some(name));
}

#[test]
fn von_hand_geaendertes_loeschen_heisst_nein() {
    let mut t = Test::neu();
    t.ja(0);
    t.los(false);
    let ort = t.ziel().join(t.stand(0).datei.clone().unwrap());
    fs::write(&ort, "von Hand bearbeitet").unwrap();
    t.los(false);
    fs::remove_file(ort).unwrap();
    assert_eq!(t.los(false).geloescht, [t.bilder[0].info.id.clone()]);
    t.pruefen(&BTreeMap::new());
}

/// Listen ohne gemerkten Inhalt: Es entsteht kein Doppel und nichts wird nachgerechnet.
#[test]
fn alte_liste_ergibt_kein_doppel() {
    for fall in ["gleich", "qualitaet", "misslingt", "name", "nein"] {
        let mut t = Test::neu();
        for nr in 0..8 {
            t.ja(nr);
        }
        t.los(false);
        liste_veralten(&t);
        match fall {
            "qualitaet" | "misslingt" => t.a.ablage.qualitaet = 50,
            "name" => t.a.ablage.name.teile = vec![Baustein::Nummer],
            "nein" => (0..8).for_each(|nr| t.nein(nr)),
            _ => {}
        }
        if fall != "qualitaet" {
            let umgebung = Umgebung {
                rechnen: &|_| {
                    assert_eq!(fall, "misslingt", "hier ist nichts zu rechnen");
                    Err("Original nicht lesbar".into())
                },
                frei: &|_| None,
                weiter: &|| true,
                jetzt: t.jetzt,
                gleichzeitig: 2,
            };
            let e = abgleichen(&t.a, &t.bilder, &t.raus, false, &umgebung);
            assert!(e.fehler.is_none());
            assert_eq!(e.misslungen.len(), if fall == "misslingt" { 8 } else { 0 });
            t.melden(&e);
            assert_eq!(t.namen().len(), if fall == "nein" { 0 } else { 8 });
        }
        t.los(false);
        t.pruefen(&BTreeMap::new());
    }
}

/// Größe und Zeit allein reichen nie, um etwas endgültig zu löschen.
#[test]
fn alte_liste_loescht_nichts_endgueltig() {
    let mut t = Test::neu();
    t.ja(0);
    t.ja(2);
    t.los(false);
    liste_veralten(&t);
    let fremd = austauschen(&t.ziel().join("Quer/bild0.jpg"));
    fs::write(t.ziel().join("Quer/bild1.jpg"), "von Hand bearbeitet").unwrap();
    t.nein(0);
    t.nein(2);
    t.los(false);
    t.jetzt += 100 * TAG;
    t.los(false);
    let inhalte: Vec<_> = alles(&t.ziel())
        .iter()
        .map(|p| fs::read(p).unwrap())
        .collect();
    assert!(inhalte.contains(&fremd));
    assert_eq!(
        t.dateien(),
        BTreeMap::from([("Quer/bild1.jpg".into(), b"von Hand bearbeitet".to_vec())])
    );
}

#[test]
fn fehlschlag_beim_schreiben_hinterlaesst_kein_halbes_bild() {
    let mut t = Test::neu();
    fs::create_dir_all(t.ziel().join(".foto-sortierer-arbeit")).unwrap();
    let belegt = format!(
        ".foto-sortierer-arbeit/{}-0.teil",
        kennzahl("Quer/bild0.jpg")
    );
    fs::write(t.ziel().join(&belegt), "gleichnamig").unwrap();
    t.ja(0);
    for _ in 0..5 {
        // Die Datei ist angelegt, das Schreiben misslingt.
        assert!(t.roh(false, Some(1)).fehler.is_some());
        assert_eq!(alles(&t.ziel()), [t.ziel().join(&belegt)]);
    }
    t.los(false);
    t.pruefen(&BTreeMap::new());
    assert_eq!(teile(&t), 1);
    assert_eq!(fs::read(t.ziel().join(belegt)).unwrap(), b"gleichnamig");
}

/// Mitten in einem abgebrochenen Lauf tauscht jemand Dateien aus. Danach darf keine davon
/// bewegt, überschrieben oder gelöscht werden.
#[test]
fn ausgetauschtes_bleibt_nach_abbruch_an_jeder_stelle() {
    for saat in 1..=6_u64 {
        for schritte in 0.. {
            let mut z = Zufall(saat * 0x9e37_79b9);
            let mut t = Test::neu();
            for anzahl in [12, 4] {
                for _ in 0..anzahl {
                    aendern(&mut t, &mut z);
                }
                t.los(false);
            }
            for _ in 0..6 {
                aendern(&mut t, &mut z);
            }
            let e = t.roh(saat % 2 == 0, Some(schritte));
            let fertig = e.fehler.is_none();
            if schritte % 2 == 0 {
                t.melden(&e);
            }
            let dateien = alles(&t.ziel());
            let mut fremd = BTreeMap::new();
            for _ in 0..2 {
                if !dateien.is_empty() {
                    let pfad = &dateien[z.bis(dateien.len())];
                    fremd.insert(pfad, austauschen(pfad));
                }
            }
            for runde in 0..4 {
                t.los(runde % 2 == 1);
                aendern(&mut t, &mut z);
                t.jetzt += 8 * TAG;
            }
            t.los(false);
            for (pfad, inhalt) in fremd {
                let jetzt = fs::read(pfad).ok();
                assert_eq!(jetzt, Some(inhalt), "Saat {saat}, Schritt {schritte}");
            }
            if fertig {
                break;
            }
        }
    }
}

#[test]
fn zwei_auswahlen_stoeren_sich_auch_nach_abbruch_nicht() {
    for schritte in 0..30 {
        let mut t = Test::neu();
        let mut u = Test::neu();
        u.a.id = AuswahlId("a2".into());
        u.a.ablage.ort = t.a.ablage.ort.clone();
        for nr in 0..4 {
            t.ja(nr);
            u.ja(nr);
        }
        t.los(false);
        u.los(false);
        let von_u: Vec<_> = (0..4)
            .map(|nr| t.ziel().join(u.stand(nr).datei.clone().unwrap()))
            .map(|p| (fs::read(&p).unwrap(), p))
            .collect();
        t.a.ablage.name.teile = vec![Baustein::Nummer];
        t.nein(1);
        let _ = t.roh(true, Some(schritte));
        assert!(u.roh(false, None).fehler.is_none());
        t.los(true);
        for (inhalt, pfad) in &von_u {
            assert_eq!(&fs::read(pfad).unwrap(), inhalt);
        }
        assert_eq!((t.namen().len(), t.papierkorb()), (7, 1), "{schritte}");
    }
}
