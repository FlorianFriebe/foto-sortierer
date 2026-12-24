//! Im Zielordner liegt ein anderer Stand als erwartet (Gegenprüfung zu #100). Nichts, was jemand
//! entschieden hat, geht dabei verloren.

use kern::befehl::Hinweis;

use super::*;

fn orte(t: &Test) -> Orte {
    Orte::in_ordner(t.ordner.path().join("programm"))
}

fn json(pfad: &Path) -> serde_json::Value {
    serde_json::from_slice(&fs::read(pfad).unwrap()).unwrap()
}

/// Startet das Programm neu, während der Zielordner nicht da ist, und liest die Fotos ein.
fn ohne_ziel(t: Test) -> Test {
    let (ziel, weg) = (t.ziel(), t.ordner.path().join("abgezogen"));
    fs::rename(ziel, weg).unwrap();
    let mut t = Test::in_ordner(t.ordner);
    einlesen(&mut t);
    t
}

/// Mit den Maßen, erst dann entsteht aus einem Ja ein Bild.
fn einlesen(t: &mut Test) {
    t.arbeiter().start_ordner_lesen(&t.z);
    t.bis("Maße", |t| {
        let mut fotos = t.z.bestand.values().flatten();
        !t.z.bestand.is_empty() && fotos.all(|f| f.breite > 0)
    });
}

fn ziel_wieder_da(t: &Test) {
    fs::rename(t.ordner.path().join("abgezogen"), t.ziel()).unwrap();
}

fn ende(mut t: Test) -> Test {
    t.beenden(Duration::from_secs(20));
    t.post.warte_ende();
    t
}

fn entscheiden(t: &mut Test, nr: usize, entscheidung: Entscheidung) {
    let foto = nummer(t, nr);
    t.los(Befehl::FotoZeigen(foto.clone()));
    assert_eq!(t.aktuell(), foto);
    t.los(Befehl::Entscheiden(entscheidung));
}

fn nummer(t: &Test, nr: usize) -> FotoId {
    let name = format!("bild{nr:04}");
    let mut fotos = t.z.bestand.values().flatten();
    fotos.find(|f| f.name == name).unwrap().id.clone()
}

fn ja(a: &Auswahl) -> usize {
    let ja = |f: &&kern::auswahl::FotoStand| f.entscheidung == Some(Entscheidung::Ja);
    a.fotos.values().filter(ja).count()
}

/// Fünf Fotos, die ersten `ja` mit Ja, alles gesichert und abgelegt.
fn begonnen(ja: usize) -> Test {
    let mut t = Test::neu(&namen(5));
    t.auswahl_starten();
    t.bis("Maße", |t| {
        t.z.bestand.values().flatten().all(|f| f.breite > 0)
    });
    for nr in 0..ja {
        entscheiden(&mut t, nr, Entscheidung::Ja);
    }
    t.los(Befehl::Startseite);
    let t = ende(t);
    assert_eq!(t.fertige().len(), ja);
    t
}

fn sicherungen(t: &Test) -> Vec<Auswahl> {
    let eintraege = fs::read_dir(orte(t).auswahlen()).unwrap();
    let pfade = eintraege.map(|e| e.unwrap().path());
    let mut pfade: Vec<_> = pfade
        .filter(|p| p.to_string_lossy().contains(".sicherung-"))
        .collect();
    pfade.sort();
    let lesen = |p: &PathBuf| serde_json::from_value(json(p)).unwrap();
    pfade.iter().map(lesen).collect()
}

fn hinweis(t: &Test, text: &str) -> usize {
    let passt =
        |a: &&Auftrag| matches!(a, Auftrag::Hinweis(Hinweis::Fehler(h)) if h.contains(text));
    t.rest.iter().filter(passt).count()
}

/// Kein fertiges Bild kam in den Papierkorb.
fn papierkorb_leer(t: &Test) -> bool {
    fs::read_dir(t.ziel().join(".papierkorb")).map_or(true, |mut e| e.next().is_none())
}

/// Ein Rechner: Die letzte Entscheidung steht nur in der Kopie, und beim nächsten Start steckt der
/// Datenträger noch nicht. Öffnen, Blättern und Schließen machen den alten Stand nicht neuer.
#[test]
fn abgezogener_datentraeger_bringt_die_letzte_entscheidung_zurueck() {
    let mut t = Test::in_ordner(begonnen(3).ordner);
    let id = t.z.auswahlen[0].id.clone();
    let sperre = orte(&t).auswahlen().join(format!("{}.neu.json", id.0));
    fs::create_dir(&sperre).unwrap();
    t.arbeiter().start_ordner_lesen(&t.z);
    t.bis("Ordner lesen", |t| !t.z.bestand.is_empty());
    t.los(Befehl::Weitermachen(id.clone()));
    entscheiden(&mut t, 3, Entscheidung::Ja);
    t.los(Befehl::Startseite);
    t.bis("Bild", |t| t.fertige().len() == 4);
    t.beenden(Duration::from_secs(2));
    t.post.warte_ende();
    fs::remove_dir(&sperre).unwrap();

    let mut t = ohne_ziel(t);
    assert_eq!(ja(&t.z.auswahlen[0]), 3);
    t.los(Befehl::Weitermachen(id));
    let letztes = nummer(&t, 4);
    t.los(Befehl::FotoZeigen(letztes));
    t.los(Befehl::Startseite);
    ziel_wieder_da(&t);
    t.arbeiter().start_ordner_lesen(&t.z);
    t.bis("neuerer Stand", |t| ja(&t.z.auswahlen[0]) == 4);
    assert_eq!(hinweis(&t, "neuerer Stand"), 1);
    let t = ende(t);
    assert_eq!(t.fertige().len(), 4);
    assert!(papierkorb_leer(&t));
    assert_eq!(sicherungen(&t).iter().map(ja).collect::<Vec<_>>(), [3]);
    let wieder = Test::in_ordner(t.ordner);
    assert_eq!(ja(&wieder.z.auswahlen[0]), 4);
}

/// Stände früherer Fassungen kennen keinen Zähler, nur die Uhrzeit.
#[test]
fn alter_stand_ohne_zaehler_ersetzt_keinen_neueren() {
    let mut t = begonnen(4);
    let id = t.z.auswahlen[0].id.clone();
    let lokal = orte(&t).auswahl(&id);
    let kopie = Orte::kopie(&t.ziel());
    let alt = |a: &mut serde_json::Value, zeit: &str| {
        let felder = a.as_object_mut().unwrap();
        felder.remove("folge");
        felder.remove("herkunft");
        felder.insert("geaendert".into(), zeit.into());
    };
    let mut a = json(&lokal);
    alt(&mut a, "2026-06-01T10:01:00");
    let fotos = a["fotos"].as_object_mut().unwrap();
    let eins = nummer(&t, 0).als_text().to_owned();
    fotos.retain(|foto, _| *foto == eins);
    assert_eq!(fotos.len(), 1);
    fs::write(&lokal, a.to_string()).unwrap();
    let mut stand = json(&kopie);
    alt(&mut stand["auswahlen"][&id.0], "2026-06-01T10:10:00");
    fs::write(&kopie, stand.to_string()).unwrap();

    t = ohne_ziel(t);
    assert_eq!(ja(&t.z.auswahlen[0]), 1);
    t.los(Befehl::Weitermachen(id));
    t.los(Befehl::Startseite);
    ziel_wieder_da(&t);
    let t = ende(t);
    assert_eq!(ja(&t.z.auswahlen[0]), 4);
    assert_eq!(hinweis(&t, "neuerer Stand"), 1);
    assert_eq!(t.fertige().len(), 4);
    assert!(papierkorb_leer(&t));
    assert_eq!(ja(&Test::in_ordner(t.ordner).z.auswahlen[0]), 4);
}

/// Zwei Rechner am selben Zielordner entscheiden getrennt weiter.
#[test]
fn zwei_rechner_verlieren_keine_entscheidung() {
    let t = begonnen(1);
    let id = t.z.auswahlen[0].id.clone();
    let programm = t.ordner.path().join("programm");
    let (links, rechts) = (
        t.ordner.path().join("links"),
        t.ordner.path().join("rechts"),
    );
    // Rechts beginnt mit demselben Stand wie links.
    fs::create_dir_all(rechts.join("auswahlen")).unwrap();
    let datei = format!("auswahlen/{}.json", id.0);
    let lokal = Orte::in_ordner(&programm).auswahl(&id);
    let dort = Orte::in_ordner(&rechts).auswahl(&id);
    assert!(lokal.ends_with(&datei));
    fs::copy(&lokal, &dort).unwrap();

    let mut t = Test::in_ordner(t.ordner);
    einlesen(&mut t);
    t.los(Befehl::Weitermachen(id.clone()));
    entscheiden(&mut t, 1, Entscheidung::Ja);
    entscheiden(&mut t, 2, Entscheidung::Ja);
    t.los(Befehl::Startseite);
    let t = ende(t);
    assert_eq!(t.fertige().len(), 3);
    fs::rename(&programm, &links).unwrap();
    fs::rename(&rechts, &programm).unwrap();

    // Rechts war der Zielordner beim Start nicht da, und hier fällt eine andere Entscheidung.
    let mut t = ohne_ziel(t);
    t.los(Befehl::Weitermachen(id));
    entscheiden(&mut t, 2, Entscheidung::Nein);
    entscheiden(&mut t, 3, Entscheidung::Ja);
    ziel_wieder_da(&t);
    t.los(Befehl::Startseite);
    let t = ende(t);
    assert_eq!(hinweis(&t, "anderer Stand"), 1);
    let a = &t.z.auswahlen[0];
    let entschieden = |a: &Auswahl, nr| a.entscheidung(&nummer(&t, nr));
    assert_eq!(entschieden(a, 0), Some(Entscheidung::Ja));
    assert_eq!(entschieden(a, 1), None);
    assert_eq!(entschieden(a, 2), Some(Entscheidung::Nein));
    assert_eq!(entschieden(a, 3), Some(Entscheidung::Ja));
    // Was links entschieden wurde, liegt daneben.
    let andere = sicherungen(&t);
    assert_eq!(andere.len(), 1);
    assert_eq!(entschieden(&andere[0], 1), Some(Entscheidung::Ja));
    assert_eq!(entschieden(&andere[0], 2), Some(Entscheidung::Ja));
    // Bild 1 kennt nur links, es bleibt. Bild 2 ist hier ein Nein.
    let fertige = t.fertige();
    let namen: Vec<_> = fertige.iter().map(|(_, inhalt)| &inhalt[..8]).collect();
    assert_eq!(namen, ["bild0000", "bild0001", "bild0003"]);
    assert_eq!(sicherungen(&Test::in_ordner(t.ordner)).len(), 1);
}

/// Rechts findet den neueren Stand von links schon beim Öffnen und hebt den eigenen auf. Bevor die
/// Oberfläche das erfährt, fällt eine Entscheidung. Dann bleibt nur die Sicherung von links.
#[test]
fn entscheidung_waehrend_der_nachfrage_laesst_nur_eine_sicherung() {
    let mut t = Test::in_ordner(begonnen(1).ordner);
    let id = t.z.auswahlen[0].id.clone();
    einlesen(&mut t);
    let mut links = t.z.auswahlen[0].clone();
    links.folge += 1;
    links.herkunft.insert("links".into(), links.folge);
    let kopie = Orte::kopie(&t.ziel());
    let mut stand = json(&kopie);
    stand["auswahlen"][&id.0] = serde_json::to_value(&links).unwrap();
    fs::write(&kopie, stand.to_string()).unwrap();

    t.post.auswahl(t.z.auswahlen[0].clone());
    let beginn = Instant::now();
    // Die Post ist leer, wenn auch die Sicherung ganz geschrieben ist
    while !t.post.leer() {
        assert!(beginn.elapsed() < Duration::from_secs(20), "Sicherung");
        std::thread::sleep(Duration::from_millis(2));
    }
    t.los(Befehl::Weitermachen(id));
    entscheiden(&mut t, 2, Entscheidung::Nein);
    t.los(Befehl::Startseite);
    let t = ende(t);
    assert_eq!(hinweis(&t, "neuerer Stand"), 0);
    assert_eq!(hinweis(&t, "anderer Stand"), 1);
    let foto = nummer(&t, 2);
    assert_eq!(
        t.z.auswahlen[0].entscheidung(&foto),
        Some(Entscheidung::Nein)
    );
    let andere = sicherungen(&t);
    assert_eq!(andere.len(), 1);
    assert_eq!(andere[0].herkunft, links.herkunft);
}

/// Umbenennen stößt keinen Abgleich an. Die Kopie kommt dann vor dem wartenden Abgleich in den
/// Zielordner und ist trotzdem kein fremder Stand.
#[test]
fn eigene_kopie_vor_dem_abgleich_gilt_nicht_als_fremd() {
    let t = Test::in_ordner(begonnen(1).ordner);
    let alt = t.z.auswahlen[0].clone();
    let mut neu = alt.clone();
    neu.folge += 1;
    neu.herkunft.insert("dieser Lauf".into(), neu.folge);
    t.post.abgleichen(schreiber::Abgleich {
        auswahl: alt,
        bilder: Vec::new(),
        raus: BTreeSet::new(),
        neu_zaehlen: false,
        spaeter_zaehlen: true,
    });
    t.post.auswahl(neu);
    let t = ende(t);
    assert_eq!(hinweis(&t, "Stand"), 0);
    assert_eq!(sicherungen(&t).len(), 0);
}

/// Der Unterordner ist schon ausgewertet, der Ordner darüber gerade neu gelesen. Der Name wartet
/// dann auf die Aufnahmezeit.
#[test]
fn foto_in_zwei_ordnern_bekommt_keinen_namen_ohne_datum() {
    let mut t = Test::neu(&namen(1));
    fs::create_dir(t.ordner.path().join("fotos/Bucht")).unwrap();
    fs::write(t.ordner.path().join("fotos/Bucht/x.jpg"), "x").unwrap();
    t.auswahl_starten();
    let bucht = t.ordner.path().join("fotos").join("Bucht");
    t.los(Befehl::OrdnerHinzufuegen(vec![bucht]));
    t.bis("Maße", |t| {
        let ordner =
            t.z.bestand
                .keys()
                .all(|o| t.arbeiter().ausgewertet.contains_key(o));
        t.z.bestand.len() == 2 && ordner
    });
    let x =
        t.z.bestand
            .values()
            .flatten()
            .find(|f| f.name == "x")
            .unwrap()
            .id
            .clone();
    t.los(Befehl::FotoZeigen(x.clone()));
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    let oben = t.a().ordner[0].pfad.clone();
    let info =
        t.z.bestand
            .get_mut(&oben)
            .unwrap()
            .iter_mut()
            .find(|f| f.id == x)
            .unwrap();
    (info.breite, info.hoehe) = (0, 0);
    let arbeiter = t.arbeiter.as_mut().unwrap();
    arbeiter.ausgewertet.remove(&oben);
    let id = t.z.auswahlen[0].id.clone();
    arbeiter.abgleichen(&t.z, &id, false);
    assert!(arbeiter.unvollstaendig.contains(&id));
}
