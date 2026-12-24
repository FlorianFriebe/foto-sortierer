//! Der letzte Stand ist beim Schließen sicher (H1, Befunde 2, 3, 4 und 9).

use kern::befehl::Hinweis;

use super::*;

fn orte(t: &Test) -> Orte {
    Orte::in_ordner(t.ordner.path().join("programm"))
}

/// Was von einer Auswahl wirklich auf der Platte liegt.
fn auf_der_platte(t: &Test, id: &AuswahlId) -> Auswahl {
    serde_json::from_slice(&fs::read(orte(t).auswahl(id)).unwrap()).unwrap()
}

fn fehler(t: &Test) -> Vec<&str> {
    let texte = t.rest.iter().filter_map(|a| match a {
        Auftrag::Hinweis(Hinweis::Fehler(text)) => Some(text.as_str()),
        _ => None,
    });
    texte.collect()
}

/// Unter diesem Namen entsteht die neue Fassung. Ein Ordner dort hält das Schreiben sicher auf.
fn sperre(t: &Test, id: &AuswahlId) -> PathBuf {
    orte(t).auswahlen().join(format!("{}.neu.json", id.0))
}

fn stand_sichern(t: &mut Test, frist: Duration) -> Result<(), String> {
    let beginn = t.beginn;
    let uhr = || Zeit {
        ms: beginn.elapsed().as_millis() as u64,
        uhr: uhr(),
    };
    let arbeiter = t.arbeiter.as_mut().unwrap();
    let (rest, ergebnis) = arbeiter.stand_sichern(&mut t.z, uhr, frist);
    t.rest.extend(rest);
    ergebnis
}

/// Eine Auswahl mit einem Ja, fertig gesichert, samt Kopie im Zielordner. Die Startseite ist offen.
fn gesicherte_auswahl() -> (Test, AuswahlId) {
    let mut t = Test::neu(&namen(3));
    t.auswahl_starten();
    let id = t.a().id.clone();
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.los(Befehl::Startseite);
    t.beenden(Duration::from_secs(20));
    t.post.warte_ende();
    assert!(Orte::kopie(&t.ziel()).is_file());
    (Test::in_ordner(t.ordner), id)
}

/// Befund 2: Die Bildausgabe steht, trotzdem liegt jede Entscheidung auf der Platte.
#[test]
fn stand_wartet_nie_auf_die_bildausgabe() {
    let mut t = Test::neu(&namen(3));
    t.auswahl_starten();
    let id = t.a().id.clone();
    t.probe.ausgabe_haengt.store(true, Ordering::SeqCst);
    let (erstes, zweites) = (t.aktuell(), {
        t.los(Befehl::Entscheiden(Entscheidung::Ja));
        t.aktuell()
    });
    t.bis("Ausgabe steht", |t| {
        t.probe.ausgaben.load(Ordering::SeqCst) > 0
    });
    t.los(Befehl::Entscheiden(Entscheidung::Nein));
    t.los(Befehl::Startseite);
    t.los(Befehl::Umbenennen(id.clone(), "Flur".into()));
    t.los(Befehl::Schriftgroesse(1));
    let groesse = t.z.einstellungen.aussehen.schriftgroesse;

    assert_eq!(stand_sichern(&mut t, Duration::from_secs(20)), Ok(()));
    let vorher = auf_der_platte(&t, &id);
    assert_eq!(vorher.name, "Flur");
    assert_eq!(vorher.entscheidung(&zweites), Some(Entscheidung::Nein));

    // Auch was erst im letzten Augenblick kommt, ist da, wenn das Programm endet.
    t.los(Befehl::Umbenennen(id.clone(), "Küche".into()));
    t.beenden(Duration::from_secs(2));
    let danach = auf_der_platte(&t, &id);
    assert_eq!(danach.name, "Küche");
    t.probe.ausgabe_haengt.store(false, Ordering::SeqCst);
    t.post.warte_ende();

    let wieder = Test::in_ordner(t.ordner);
    let a = &wieder.z.auswahlen[0];
    assert_eq!(a.name, "Küche");
    assert_eq!(a.entscheidung(&erstes), Some(Entscheidung::Ja));
    assert_eq!(a.entscheidung(&zweites), Some(Entscheidung::Nein));
    assert_eq!(wieder.z.einstellungen.aussehen.schriftgroesse, groesse);
}

/// Befund 3: Lässt sich der Stand nicht sichern, sagt es das Schließen, und danach geht es weiter.
#[test]
fn schliessen_sagt_wenn_der_stand_nicht_sicher_ist() {
    let (mut t, id) = gesicherte_auswahl();
    let sperre = sperre(&t, &id);
    fs::create_dir(&sperre).unwrap();
    t.los(Befehl::Umbenennen(id.clone(), "Flur".into()));
    let grund = stand_sichern(&mut t, Duration::from_secs(1)).unwrap_err();
    assert!(grund.contains("nicht sichern"), "{grund}");
    assert_ne!(auf_der_platte(&t, &id).name, "Flur");

    // Das Programm läuft weiter. „Noch einmal“ klappt, sobald nichts mehr im Weg ist.
    t.los(Befehl::Umbenennen(id.clone(), "Küche".into()));
    fs::remove_dir(&sperre).unwrap();
    assert_eq!(stand_sichern(&mut t, Duration::from_secs(20)), Ok(()));
    assert_eq!(auf_der_platte(&t, &id).name, "Küche");
}

/// Hält ein Fehler nur kurz an, merkt niemand etwas davon.
#[test]
fn schliessen_wiederholt_bis_es_klappt() {
    let (mut t, id) = gesicherte_auswahl();
    let sperre = sperre(&t, &id);
    fs::create_dir(&sperre).unwrap();
    t.los(Befehl::Umbenennen(id.clone(), "Flur".into()));
    let frei = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        fs::remove_dir(sperre).unwrap();
    });
    assert_eq!(stand_sichern(&mut t, Duration::from_secs(20)), Ok(()));
    frei.join().unwrap();
    assert_eq!(auf_der_platte(&t, &id).name, "Flur");
    assert_eq!(fehler(&t), [""; 0]);
}

/// Befund 3: „Trotzdem schließen“. Der neue Name steht nur in der Kopie und gilt beim nächsten
/// Start, der ältere Stand bleibt liegen.
#[test]
fn nach_trotzdem_schliessen_gilt_die_neuere_kopie() {
    let (mut t, id) = gesicherte_auswahl();
    let alt = auf_der_platte(&t, &id);
    let sperre = sperre(&t, &id);
    fs::create_dir(&sperre).unwrap();
    t.arbeiter().start_ordner_lesen(&t.z);
    t.bis("Ordner lesen", |t| !t.z.bestand.is_empty());
    t.los(Befehl::Weitermachen(id.clone()));
    let foto = t.aktuell();
    t.los(Befehl::Entscheiden(Entscheidung::Nein));
    t.los(Befehl::Startseite);
    t.los(Befehl::Umbenennen(id.clone(), "Flur".into()));
    stand_sichern(&mut t, Duration::from_millis(100)).unwrap_err();
    t.beenden(Duration::from_secs(2));
    t.post.warte_ende();
    fs::remove_dir(&sperre).unwrap();
    assert_eq!(auf_der_platte(&t, &id), alt);

    let (wieder, meldungen) = Test::mit_meldungen(t.ordner);
    let neu = &wieder.z.auswahlen[0];
    assert_eq!(neu.name, "Flur");
    assert_eq!(neu.entscheidung(&foto), Some(Entscheidung::Nein));
    assert_eq!(meldungen.len(), 1);
    assert!(meldungen[0].contains("neuerer Stand"), "{meldungen:?}");
    let sicherung = orte(&wieder)
        .auswahlen()
        .join(format!("{}.sicherung-1.json", id.0));
    let sicherung: Auswahl = serde_json::from_slice(&fs::read(sicherung).unwrap()).unwrap();
    assert_eq!(sicherung.name, alt.name);
    assert_eq!(auf_der_platte(&wieder, &id).name, "Flur");
    let wieder = Test::in_ordner(wieder.ordner);
    assert_eq!(wieder.z.auswahlen[0].name, "Flur");
}

/// Beim ersten Mal entsteht der Zielordner erst mit dem Abgleich. Die Kopie des Stands kommt
/// trotzdem hinein, im laufenden Programm und beim Beenden.
#[test]
fn kopie_kommt_auch_in_einen_neuen_zielordner() {
    for beenden in [true, false] {
        let mut t = Test::neu(&namen(1));
        t.auswahl_starten();
        let foto = t.aktuell();
        t.los(Befehl::Entscheiden(Entscheidung::Ja));
        t.los(Befehl::Startseite);
        let id = t.z.auswahlen[0].id.clone();
        let entschieden = |t: &Test| {
            // Die Liste der fertigen Bilder steht in derselben Datei.
            let inhalt = fs::read(Orte::kopie(&t.ziel())).unwrap_or_default();
            let stand: serde_json::Value = serde_json::from_slice(&inhalt).unwrap_or_default();
            let a = serde_json::from_value::<Auswahl>(stand["auswahlen"][&id.0].clone());
            a.is_ok_and(|a| a.entscheidung(&foto) == Some(Entscheidung::Ja))
        };
        if beenden {
            t.beenden(Duration::from_secs(20));
            t.post.warte_ende();
            assert!(entschieden(&t));
        } else {
            t.bis("Kopie", entschieden);
        }
    }
}

/// #98, #99 und #100 zusammen: Mit dem Stand aus der Kopie geht es weiter, ohne dass ein fertiges
/// Bild doppelt kommt, und was danach entschieden wird, ist wieder das Neueste.
#[test]
fn nach_der_kopie_geht_es_mit_denselben_bildern_weiter() {
    let (mut t, id) = gesicherte_auswahl();
    t.arbeiter().start_ordner_lesen(&t.z);
    t.bis("Ordner lesen", |t| !t.z.bestand.is_empty());
    t.los(Befehl::Weitermachen(id.clone()));
    t.bis("Bild", |t| {
        t.z.auswahlen[0].fotos.values().any(|f| f.datei.is_some())
    });
    t.los(Befehl::Startseite);
    assert_eq!(stand_sichern(&mut t, Duration::from_secs(20)), Ok(()));
    let vorher = t.fertige();
    assert_eq!(vorher.len(), 1);
    let sperre = sperre(&t, &id);
    fs::create_dir(&sperre).unwrap();
    t.los(Befehl::Umbenennen(id.clone(), "Flur".into()));
    t.beenden(Duration::from_secs(2));
    t.post.warte_ende();
    fs::remove_dir(&sperre).unwrap();

    let (mut t, meldungen) = Test::mit_meldungen(t.ordner);
    assert!(meldungen[0].contains("neuerer Stand"), "{meldungen:?}");
    let kopie = t.z.auswahlen[0].clone();
    assert_eq!((&kopie.id, kopie.name.as_str()), (&id, "Flur"));
    t.arbeiter().start_ordner_lesen(&t.z);
    t.bis("Ordner lesen", |t| !t.z.bestand.is_empty());
    t.los(Befehl::Weitermachen(id.clone()));
    // Ist es beim Beenden noch nicht geladen, holt erst der nächste Start das Bild nach.
    t.bis("Foto", |t| t.arbeiter().foto(&t.aktuell()).is_some());
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.los(Befehl::Startseite);
    t.beenden(Duration::from_secs(20));
    t.post.warte_ende();
    let danach = t.fertige();
    assert_eq!(danach.len(), 2, "{danach:?}");
    assert!(danach.contains(&vorher[0]), "{danach:?}");

    let wieder = Test::in_ordner(t.ordner);
    let a = &wieder.z.auswahlen[0];
    assert!(a.neuer_als(&kopie));
    let ja = a.fotos.values().filter(|f| f.entscheidung.is_some());
    assert_eq!(ja.count(), 2);
}

/// Befund 3: Eine Kopie, die misslingt, wird genau einmal gemeldet.
#[test]
fn misslungene_kopie_wird_gemeldet() {
    let (mut t, id) = gesicherte_auswahl();
    let kopie = Orte::kopie(&t.ziel());
    let beiseite = kopie.with_extension("beiseite");
    fs::rename(&kopie, &beiseite).unwrap();
    fs::create_dir(&kopie).unwrap();
    t.los(Befehl::Umbenennen(id.clone(), "Flur".into()));
    t.bis("Meldung", |t| !fehler(t).is_empty());
    let texte = fehler(&t);
    assert_eq!(texte.len(), 1, "{texte:?}");
    assert!(texte[0].contains(".foto-sortierer.json"), "{texte:?}");
    // Der eigene Stand ist davon nicht betroffen.
    assert_eq!(stand_sichern(&mut t, Duration::from_secs(20)), Ok(()));
    assert_eq!(auf_der_platte(&t, &id).name, "Flur");
}

/// Befund 4: Lässt sich Gerettetes beim Start nicht gleich sichern, holt das laufende Programm es
/// nach.
#[test]
fn gerettetes_wird_nachgesichert() {
    let (mut t, id) = gesicherte_auswahl();
    t.beenden(Duration::from_secs(20));
    t.post.warte_ende();
    let orte = orte(&t);
    let ordner = orte.auswahlen();
    let (ablage, mut geladen) = Ablage::laden(orte.clone());
    geladen.einstellungen.zielordner = t.ziel().to_string_lossy().into_owned();
    ablage
        .einstellungen_sichern(&geladen.einstellungen)
        .unwrap();
    // Nur noch eine unlesbare Datei liegt da, wie nach einem Start ohne den Zielordner.
    fs::rename(
        orte.auswahl(&id),
        ordner.join(format!("{}.unlesbar-1.json", id.0)),
    )
    .unwrap();
    let vorher = ordner.join(format!("{}.vorher.json", id.0));
    if vorher.exists() {
        fs::remove_file(vorher).unwrap();
    }

    // Der Rest eines abgebrochenen Schreibens lässt sich lesen, aber nicht ersetzen.
    let sperre = sperre(&t, &id);
    fs::write(&sperre, "halb").unwrap();
    let schreibschutz = |an| {
        let mut rechte = fs::metadata(&sperre).unwrap().permissions();
        rechte.set_readonly(an);
        fs::set_permissions(&sperre, rechte).unwrap();
    };
    schreibschutz(true);
    let (mut t, meldungen) = Test::mit_meldungen(t.ordner);
    assert_eq!(t.z.auswahlen.len(), 1, "{meldungen:?}");
    assert_eq!(meldungen.len(), 1);
    assert!(!orte.auswahl(&id).exists());
    schreibschutz(false);
    t.bis("nachgesichert", |_| orte.auswahl(&id).is_file());
}

/// Befund 9: Der Zwischenspeicher hängt, das Programm endet trotzdem zur Frist.
#[test]
fn merkmale_halten_das_beenden_nicht_auf() {
    let mut t = Test::neu(&namen(1));
    t.auswahl_starten();
    let sicherung = t.arbeiter().aehnlich.sicherung.clone();
    let (gesperrt, warte_sperre) = channel();
    let (freigeben, warte_frei) = channel::<()>();
    let haengt = std::thread::spawn(move || {
        let _schreibt = sicherung.schreibt.lock().unwrap();
        gesperrt.send(()).unwrap();
        // Ohne die Frist hinge das Beenden bis hierhin.
        warte_frei.recv_timeout(Duration::from_secs(20)).is_ok()
    });
    warte_sperre.recv().unwrap();
    let schaerfe = Ergebnis::Schaerfe(t.aktuell(), Some(50.0));
    t.arbeiter().bote.senden(schaerfe);
    t.beenden(Duration::from_millis(500));
    let _ = freigeben.send(());
    assert!(
        haengt.join().unwrap(),
        "Beenden hat auf die Merkmale gewartet"
    );
}

/// Drei Fotos mit bekannten Maßen, aber noch ohne Ausschnitt, weil das Laden hängt.
///
/// Die Angaben kommen vor dem Start. Danach belegen die drei Fotos bei vier Kernen alle Fäden, und
/// bis das Laden weitergeht, käme nichts anderes mehr dran.
fn ohne_ausschnitt() -> Test {
    let mut t = Test::neu(&namen(3));
    t.probe.laden_haengt.store(true, Ordering::SeqCst);
    t.auswahl_vorbereiten();
    t.bis("Angaben", |t| !t.arbeiter().ausgewertet.is_empty());
    t.los(Befehl::Starten);
    t.bis("Laden hängt", |t| {
        !t.probe.geladen.lock().unwrap().is_empty()
    });
    let rahmen = &t.a().rahmen;
    let fotos = t.z.fotos(t.a());
    let offen = |f: &&FotoInfo| f.breite > 0 && f.mitte(rahmen).is_none();
    assert_eq!(fotos.into_iter().filter(offen).count(), 3);
    t
}

/// Ein Ja, dessen Ausschnitt beim Schließen noch fehlt, wird fertig, solange die Zeit reicht.
#[test]
fn schnelles_ja_wird_beim_schliessen_noch_fertig() {
    let mut t = ohne_ausschnitt();
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    let (probe, schlange) = (t.probe.clone(), t.arbeiter().schlange.clone());
    let frei = std::thread::spawn(move || {
        while schlange.weiter() {
            std::thread::sleep(Duration::from_millis(2));
        }
        // So lange hätte ein Schließen ohne Warten längst gedauert
        std::thread::sleep(Duration::from_millis(300));
        probe.laden_haengt.store(false, Ordering::SeqCst);
    });
    t.beenden(Duration::from_secs(20));
    frei.join().unwrap();
    t.post.warte_ende();
    assert_eq!(t.fertige().len(), 2);
}

/// Reicht die Zeit nicht, sagt der Stand die Wahrheit, und der nächste Start holt das Bild nach.
#[test]
fn was_beim_schliessen_fehlt_kommt_beim_naechsten_start() {
    let mut t = ohne_ausschnitt();
    let id = t.a().id.clone();
    let foto = t.aktuell();
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.beenden(Duration::from_millis(500));
    t.probe.laden_haengt.store(false, Ordering::SeqCst);
    t.post.warte_ende();
    assert_eq!(t.fertige().len(), 0);
    let stand = auf_der_platte(&t, &id);
    assert_eq!(stand.entscheidung(&foto), Some(Entscheidung::Ja));
    assert_eq!(stand.fotos[&foto].datei, None);

    let mut t = Test::in_ordner(t.ordner);
    t.arbeiter().start_ordner_lesen(&t.z);
    t.bis("nachgeholt", |t| {
        t.z.auswahlen[0].fotos[&foto].datei.is_some()
    });
    assert_eq!(t.fertige().len(), 1);
}

/// Auch die Nummern stimmen nach dem Nachholen: Das fehlende Bild kommt nicht einfach ans Ende.
#[test]
fn nachgeholtes_bild_bekommt_seine_nummer_nach_der_aufnahmezeit() {
    let mut t = mit_nummern();
    let erstes = t.z.fotos(t.a())[0].id.clone();
    t.los(Befehl::FotoZeigen(erstes));
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.beenden(Duration::from_millis(500));
    t.probe.laden_haengt.store(false, Ordering::SeqCst);
    t.post.warte_ende();
    assert_eq!(t.fertige().len(), 2);

    let mut t = Test::in_ordner(t.ordner);
    t.arbeiter().start_ordner_lesen(&t.z);
    t.bis("nachgeholt", |t| t.fertige().len() == 3);
    t.beenden(Duration::from_secs(20));
    assert_eq!(reihenfolge(&t), ["bild0000", "bild0001", "bild0002"]);
}

/// Beim Verlassen fehlt noch der Ausschnitt des letzten Ja. Gezählt wird erst mit seinem Bild.
#[test]
fn verlassen_zaehlt_das_letzte_ja_mit() {
    let mut t = mit_nummern();
    let erstes = t.z.fotos(t.a())[0].id.clone();
    t.los(Befehl::FotoZeigen(erstes));
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.los(Befehl::Startseite);
    let id = t.z.auswahlen[0].id.clone();
    t.bis("Abgleich ohne das letzte", |t| !t.post.gleicht_ab(&id));
    t.probe.laden_haengt.store(false, Ordering::SeqCst);
    t.bis("alle", |t| t.fertige().len() == 3);
    t.beenden(Duration::from_secs(20));
    assert_eq!(reihenfolge(&t), ["bild0000", "bild0001", "bild0002"]);
}

fn reihenfolge(t: &Test) -> Vec<String> {
    let fertige = t.fertige();
    fertige.iter().map(|(_, i)| i[..8].to_owned()).collect()
}

/// Bild 1 und 2 sind fertig und heißen nach ihrer Nummer. Für Bild 0 fehlt noch der Ausschnitt, und
/// das Laden hängt.
fn mit_nummern() -> Test {
    let mut t = Test::neu(&namen(3));
    t.auswahl_starten();
    let mut ablage = t.a().ablage.clone();
    ablage.name.teile = vec![Baustein::Nummer];
    t.los(Befehl::AblageSetzen(ablage));
    t.bis("alle geladen", |t| {
        let rahmen = &t.a().rahmen;
        let mut fotos = t.z.fotos(t.a()).into_iter();
        !t.arbeiter().ausgewertet.is_empty() && fotos.all(|f| f.mitte(rahmen).is_some())
    });
    t.los(Befehl::Entscheiden(Entscheidung::Nein));
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.bis("zwei Bilder", |t| t.fertige().len() == 2);
    t.probe.laden_haengt.store(true, Ordering::SeqCst);
    for info in t.z.bestand.values_mut().flatten() {
        info.vorschlag = None;
    }
    t
}

/// Das Fenster geht zu, während exportiert wird und ein frühes Ja noch auf seinen Ausschnitt wartet.
/// Der Export bringt sein Bild zu Ende, erst danach kommt das neue in den Zielordner.
#[test]
fn export_und_schnelles_ja_halten_sich_beim_schliessen_nicht_auf() {
    let mut t = ohne_ausschnitt();
    let id = t.a().id.clone();
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.bis("Zielordner frei", |t| !t.arbeiter().gleicht_ab(&id));
    let lauf = t.arbeiter().export_beginnen(&id).unwrap();
    let (probe, quer) = (t.probe.clone(), t.ziel().join("Quer"));
    let export = std::thread::spawn(move || {
        while lauf.weiter() {
            std::thread::sleep(Duration::from_millis(2));
        }
        // Der Ausschnitt ist da, bevor das Bild in Arbeit kopiert ist.
        probe.laden_haengt.store(false, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(500));
        let schon_da = quer.is_dir() && fs::read_dir(quer).unwrap().next().is_some();
        drop(lauf);
        schon_da
    });
    let beginn = Instant::now();
    t.beenden(Duration::from_secs(20));
    assert!(beginn.elapsed() < Duration::from_secs(10), "blockiert");
    assert!(
        !export.join().unwrap(),
        "Zielordner während des Exports geändert"
    );
    t.post.warte_ende();
    assert_eq!(t.fertige().len(), 1);
}

/// Wird der Export nicht rechtzeitig fertig, endet das Programm trotzdem zur Frist. Das Bild fehlt
/// dann noch, der Stand sagt es, und der nächste Start holt es nach.
#[test]
fn haengender_export_haelt_das_schliessen_nur_bis_zur_frist_auf() {
    let mut t = ohne_ausschnitt();
    let id = t.a().id.clone();
    let foto = t.aktuell();
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.bis("Zielordner frei", |t| !t.arbeiter().gleicht_ab(&id));
    let lauf = t.arbeiter().export_beginnen(&id).unwrap();
    t.probe.laden_haengt.store(false, Ordering::SeqCst);
    let beginn = Instant::now();
    t.beenden(Duration::from_secs(1));
    assert!(beginn.elapsed() < Duration::from_secs(5), "zu lange");
    assert!(!lauf.weiter());
    drop(lauf);
    t.post.warte_ende();
    assert_eq!(t.fertige().len(), 0);
    let stand = auf_der_platte(&t, &id);
    assert_eq!(stand.entscheidung(&foto), Some(Entscheidung::Ja));
    assert_eq!(stand.fotos[&foto].datei, None);

    let mut t = Test::in_ordner(t.ordner);
    t.arbeiter().start_ordner_lesen(&t.z);
    t.bis("nachgeholt", |t| {
        t.z.auswahlen[0].fotos[&foto].datei.is_some()
    });
    assert_eq!(t.fertige().len(), 1);
}
