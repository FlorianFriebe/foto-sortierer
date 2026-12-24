//! Einlesen mit echten Dateien: Nichts geht verloren, und kein Ordner wird unnötig gelesen.

use kern::auswahl::Sammeln;
use kern::befehl::Hinweis;

use super::*;

impl Test {
    fn fotos_waehlen(&mut self) {
        let fotos = self.ordner.path().join("fotos");
        self.los(Befehl::OrdnerHinzufuegen(vec![fotos]));
    }

    /// So viele Fotos haben Maße, und so viele gibt es.
    fn vermessen(&self) -> (usize, usize) {
        let alle: Vec<_> = self.z.bestand.values().flatten().collect();
        (alle.iter().filter(|f| f.breite > 0).count(), alle.len())
    }

    fn lesevorgaenge(&self) -> usize {
        self.probe.gelesene_ordner.load(Ordering::SeqCst)
    }

    /// Zwei Bündel: Das erste ist da, beim zweiten hängt die Auswertung.
    fn halb_ausgewertet() -> Self {
        let mut t = Self::neu(&namen(252));
        *t.probe.haengt_bei.lock().unwrap() = Some("bild0250".into());
        t.los(Befehl::NeueAuswahl);
        t.fotos_waehlen();
        t.bis("erstes Bündel", |t| t.vermessen() == (250, 252));
        t
    }

    fn weiterlaufen(&self) {
        *self.probe.haengt_bei.lock().unwrap() = None;
    }

    /// Fertig ist ein Ordner erst, wenn alle jetzigen Fotos darin ausgewertet sind.
    fn ganz_ausgewertet(&self) -> bool {
        self.z.bestand.iter().all(|(ordner, fotos)| {
            let fertig = self.arbeiter().ausgewertet.get(ordner);
            fertig.is_some_and(|da| fotos.iter().all(|f| da.contains(&f.id)))
        })
    }
}

#[test]
fn derselbe_ordner_noch_einmal_verliert_keine_masse() {
    let mut t = Test::halb_ausgewertet();
    t.fotos_waehlen();
    let schon_da = Auftrag::Hinweis(Hinweis::OrdnerSchonDa("fotos".into()));
    t.bis("zweiter Fund", |t| t.rest.contains(&schon_da));
    assert_eq!(t.vermessen(), (250, 252));
    t.weiterlaufen();
    t.bis("alle Maße", |t| t.vermessen() == (252, 252));
    t.bis("Ordner fertig", Test::ganz_ausgewertet);
}

#[test]
fn geaenderte_und_neue_fotos_werden_nachgeholt() {
    let mut t = Test::halb_ausgewertet();
    let fotos = t.ordner.path().join("fotos");
    fs::write(fotos.join("bild0003.jpg"), "jetzt ein anderes Foto").unwrap();
    fs::write(fotos.join("neu.jpg"), "neu").unwrap();
    fs::remove_file(fotos.join("bild0004.jpg")).unwrap();
    t.fotos_waehlen();
    t.bis("zweiter Fund", |t| t.vermessen() == (248, 252));
    // Eine Auswertung der alten Liste sagt über die neue nichts.
    assert!(!t.ganz_ausgewertet());
    t.weiterlaufen();
    t.bis("alle Maße", |t| t.vermessen() == (252, 252));
    t.bis("Ordner fertig", Test::ganz_ausgewertet);
}

#[test]
fn viele_gezogene_fotos_lesen_den_ordner_einmal() {
    let endungen = ablage::suche::ENDUNGEN;
    let namen: Vec<_> = (0..65)
        .map(|n| format!("bild{n:02}.{}", endungen[n % endungen.len()]))
        .collect();
    let mut t = Test::neu(&namen);
    t.los(Befehl::NeueAuswahl);
    let fotos = t.ordner.path().join("fotos");
    let gezogen = namen.iter().map(|n| fotos.join(n)).collect();
    t.los(Befehl::OrdnerHinzufuegen(gezogen));
    t.bis("Ordner lesen", |t| !t.a().ordner.is_empty());
    t.bis("Ordner fertig", Test::ganz_ausgewertet);
    assert_eq!(t.lesevorgaenge(), 1);
    assert_eq!(t.vermessen().1, 65);
}

/// Alle Fotos der Attrappe sind quer. Das zeigt sich erst, wenn das erste geladen ist.
#[test]
fn nur_hochkant_laesst_kein_querformat_entscheiden() {
    let mut t = Test::neu(&namen(3));
    t.probe.laufwerk_haengt.store(true, Ordering::SeqCst);
    t.los(Befehl::NeueAuswahl);
    t.ziel_waehlen();
    t.los(Befehl::SammelnSetzen(Sammeln::Hochkant));
    t.fotos_waehlen();
    t.bis("Ordner lesen", |t| !t.a().ordner.is_empty());
    t.los(Befehl::Starten);
    assert!(t.z.aktuell().is_some());
    t.bis("kein Foto passt", |t| t.z.aktuell().is_none());
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    assert_eq!(t.z.zahlen(t.a()).gesamt, 0);
    assert!(t.a().fotos.is_empty());
    t.probe.laufwerk_haengt.store(false, Ordering::SeqCst);
}

/// Ein Ordner darf heißen wie ein Foto. Nachgesehen wird am Datenträger, egal wie schnell jemand
/// wieder geht. Bei einem Foto zählt sein Ordner.
#[test]
fn nach_dem_haus_steht_der_richtige_ordner_in_der_liste() {
    for klaeren_haengt in [true, false] {
        let mut t = Test::neu(&["daneben.jpg".into()]);
        let fotos = t.ordner.path().join("fotos");
        for ordner in ["A.gif", "B.gif"] {
            fs::create_dir(fotos.join(ordner)).unwrap();
            fs::write(fotos.join(ordner).join("innen.jpg"), ordner).unwrap();
        }
        let anderer = t.ordner.path().join("anderer");
        fs::create_dir(&anderer).unwrap();
        fs::write(anderer.join("1.jpg"), "1").unwrap();
        fs::write(anderer.join("2.jpg"), "2").unwrap();
        t.probe
            .klaeren_haengt
            .store(klaeren_haengt, Ordering::SeqCst);
        t.probe
            .lesen_haengt
            .store(!klaeren_haengt, Ordering::SeqCst);
        t.los(Befehl::NeueAuswahl);
        t.ziel_waehlen();
        t.los(Befehl::OrdnerHinzufuegen(vec![
            fotos.join("A.gif"),
            anderer.join("1.jpg"),
            anderer.join("2.jpg"),
            fotos.join("B.gif"),
        ]));
        if !klaeren_haengt {
            t.bis("geklärt", |t| t.z.angefordert.iter().all(|x| x.geklaert));
        }
        t.los(Befehl::Startseite);
        t.probe.klaeren_haengt.store(false, Ordering::SeqCst);
        t.probe.lesen_haengt.store(false, Ordering::SeqCst);
        t.bis("alles gelesen", |t| t.z.bestand.len() == 3);
        let soll = [fotos.join("A.gif"), anderer, fotos.join("B.gif")];
        let soll = soll.map(|p| p.to_string_lossy().into_owned());
        let liste = |t: &Test| {
            let ordner = t.z.auswahlen[0].ordner.iter();
            ordner.map(|o| o.pfad.clone()).collect::<Vec<_>>()
        };
        assert_eq!(liste(&t), soll, "{klaeren_haengt}");
        t.beenden(Duration::from_secs(20));
        t.post.warte_ende();

        let mut t = Test::in_ordner(t.ordner);
        assert_eq!(liste(&t), soll, "{klaeren_haengt}");
        let id = t.z.auswahlen[0].id.clone();
        t.los(Befehl::Weitermachen(id));
        t.bis("alle Fotos", |t| t.z.zahlen(t.a()).gesamt == 4);
        t.bis("erstes Foto", |t| t.z.aktuell().is_some());
        let gezeigt = t.z.fotos(t.a());
        assert!(gezeigt.iter().all(|f| f.name != "daneben"));
    }
}

/// Das Programm endet, bevor jemand nachgesehen hat. Beim nächsten Start klärt es sich beim Lesen.
#[test]
fn ungeklaertes_uebersteht_das_beenden() {
    let mut t = Test::neu(&namen(2));
    let fotos = t.ordner.path().join("fotos");
    t.probe.klaeren_haengt.store(true, Ordering::SeqCst);
    t.los(Befehl::NeueAuswahl);
    let gezogen = namen(2).iter().map(|n| fotos.join(n)).collect();
    t.los(Befehl::OrdnerHinzufuegen(gezogen));
    t.beenden(Duration::from_secs(20));
    t.post.warte_ende();
    t.probe.klaeren_haengt.store(false, Ordering::SeqCst);

    let mut t = Test::in_ordner(t.ordner);
    let id = t.z.auswahlen[0].id.clone();
    t.arbeiter().start_ordner_lesen(&t.z);
    t.los(Befehl::Weitermachen(id));
    t.bis("Ordner gelesen", |t| t.z.zahlen(t.a()).gesamt == 2);
    t.bis("ein Eintrag", |t| t.a().ordner.len() == 1);
    assert_eq!(t.a().ordner[0].pfad, fotos.to_string_lossy());
    t.beenden(Duration::from_secs(20));
    t.post.warte_ende();
    let t = Test::in_ordner(t.ordner);
    assert_eq!(t.z.auswahlen[0].ordner.len(), 1, "auch im Stand");
}

/// Ein Ergebnis kann nach dem Ende seiner Arbeit noch liegen bleiben, während eine spätere fertig
/// wird. Das neuere bleibt, und eine wartende Auswahl bekommt ihren Ordner.
#[test]
fn ein_aelterer_lesevorgang_ersetzt_keinen_neueren() {
    let mut t = Test::neu(&namen(1));
    let fotos = t.ordner.path().join("fotos");
    let alt = || ablage::suche::ordner_lesen(&fotos, &[], &mut || true);
    let (vorher, noch_eins) = (alt(), alt());
    fs::write(fotos.join("neu.jpg"), "neu").unwrap();
    let aelter = |t: &Test, neu_fuer, fund| {
        t.arbeiter().bote.senden(Ergebnis::Ordner {
            nr: 0,
            pfad: fotos.clone(),
            neu_fuer,
            fund,
        });
        t.arbeiter().bote.senden(Ergebnis::Fehler("da".into()));
    };
    let da = |t: &Test| {
        let fehler = Auftrag::Hinweis(Hinweis::Fehler("da".into()));
        t.rest.iter().filter(|a| **a == fehler).count()
    };
    t.los(Befehl::NeueAuswahl);
    t.fotos_waehlen();
    t.bis("beide Fotos", |t| t.z.zahlen(t.a()).gesamt == 2);
    aelter(&t, None, vorher);
    t.bis("älteres Ergebnis", |t| da(t) == 1);
    assert_eq!(t.z.zahlen(t.a()).gesamt, 2);

    t.los(Befehl::Startseite);
    t.los(Befehl::NeueAuswahl);
    let id = t.a().id.clone();
    aelter(&t, Some(id), noch_eins);
    t.bis("noch ein älteres", |t| da(t) == 2);
    assert_eq!(t.z.zahlen(t.a()).gesamt, 2);
}

/// Wie oben, beim Auswerten: Das ältere Ergebnis kennt das neue Foto nicht.
#[test]
fn eine_aeltere_auswertung_ersetzt_keine_neuere() {
    let mut t = Test::neu(&namen(2));
    t.los(Befehl::NeueAuswahl);
    t.fotos_waehlen();
    t.bis("Ordner lesen", |t| !t.a().ordner.is_empty());
    t.bis("Ordner fertig", Test::ganz_ausgewertet);
    let ordner = t.a().ordner[0].pfad.clone();
    t.arbeiter().bote.senden(Ergebnis::OrdnerBereit {
        nr: 0,
        ordner,
        mit_angaben: HashSet::new(),
        merkmale: HashMap::new(),
    });
    t.arbeiter().bote.senden(Ergebnis::Fehler("da".into()));
    let da = Auftrag::Hinweis(Hinweis::Fehler("da".into()));
    t.bis("älteres Ergebnis", |t| t.rest.contains(&da));
    assert!(t.ganz_ausgewertet());
}

/// Dieselbe Größe und dieselbe Sekunde, aber ein anderer Inhalt: Die Kennung bleibt, Maße und
/// Aufnahmezeit werden neu gelesen. Das gilt auch für den Zwischenspeicher.
#[test]
fn eine_aenderung_in_derselben_sekunde_wird_neu_ausgewertet() {
    let zeit = |ms: u64| std::time::UNIX_EPOCH + Duration::from_millis(1_780_000_000_000 + ms);
    let aendern = |pfad: &Path, ms| {
        let datei = fs::File::options().write(true).open(pfad).unwrap();
        datei.set_modified(zeit(ms)).unwrap();
    };
    for neustart in [false, true] {
        let mut t = Test::neu(&namen(2));
        let foto = t.ordner.path().join("fotos").join("bild0000.jpg");
        aendern(&foto, 100);
        t.los(Befehl::NeueAuswahl);
        t.los(Befehl::SammelnSetzen(Sammeln::Quer));
        t.fotos_waehlen();
        t.bis("Ordner lesen", |t| !t.a().ordner.is_empty());
        t.bis("alle Maße", Test::ganz_ausgewertet);
        let hoehe = |t: &Test| {
            let mut fotos = t.z.bestand.values().flatten();
            let foto = fotos.find(|f| f.name == "bild0000").unwrap();
            (foto.id.clone(), foto.hoehe)
        };
        let (kennung, vorher) = hoehe(&t);
        assert_eq!((vorher, t.z.zahlen(t.a()).gesamt), (200, 2));

        aendern(&foto, 800);
        if neustart {
            t.beenden(Duration::from_secs(20));
            t.post.warte_ende();
            t = Test::in_ordner(t.ordner);
        }
        let hochkant = ("bild0000".to_owned(), (200, 300));
        t.probe.masse.lock().unwrap().extend([hochkant]);
        if neustart {
            let id = t.z.auswahlen[0].id.clone();
            t.los(Befehl::Weitermachen(id));
        } else {
            t.fotos_waehlen();
        }
        t.bis("neue Maße", |t| {
            !t.z.bestand.is_empty() && hoehe(t).1 == 300
        });
        assert_eq!(hoehe(&t).0, kennung, "Entscheidungen hängen an ihr");
        assert_eq!(t.z.zahlen(t.a()).gesamt, 1);
    }
}

/// Der Ordner ist schon in der Liste, und seine Fotos kommen einzeln noch einmal.
#[test]
fn einzeln_gezogene_fotos_eines_bekannten_ordners_lesen_ihn_einmal() {
    let mut t = Test::neu(&namen(60));
    t.los(Befehl::NeueAuswahl);
    t.fotos_waehlen();
    t.bis("Ordner lesen", |t| !t.a().ordner.is_empty());
    let fotos = t.ordner.path().join("fotos");
    t.probe.lesen_haengt.store(true, Ordering::SeqCst);
    t.fotos_waehlen();
    for name in namen(60) {
        t.los(Befehl::OrdnerHinzufuegen(vec![fotos.join(name)]));
    }
    t.bis("alles geklärt", |t| {
        t.z.angefordert.iter().all(|x| x.geklaert) && t.lesevorgaenge() == 2
    });
    t.probe.lesen_haengt.store(false, Ordering::SeqCst);
    let schon_da = Auftrag::Hinweis(Hinweis::OrdnerSchonDa("fotos".into()));
    t.bis("zweiter Fund", |t| t.rest.contains(&schon_da));
    t.bis("Ordner fertig", Test::ganz_ausgewertet);
    assert_eq!(t.lesevorgaenge(), 2);
    assert_eq!(t.rest.iter().filter(|a| **a == schon_da).count(), 1);
    assert_eq!(t.a().ordner.len(), 1);
    assert!(t.z.angefordert.is_empty());
}
