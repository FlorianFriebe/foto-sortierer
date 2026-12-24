//! „Ordner suchen“: Ein Quellordner ist umgezogen. Je Regel ein Test mit echten Dateien.

use kern::auswahl::{FotoStand, OrdnerWahl};
use kern::befehl::Hinweis;
use kern::zustand::StartSchritt;

use super::*;

/// Dateien eines Ordners samt Unterordnern mit Inhalt und Änderungszeit
type Dateien = BTreeMap<PathBuf, (Vec<u8>, std::time::SystemTime)>;

fn dateien(ordner: &Path) -> Dateien {
    let mut alle = Dateien::new();
    let mut offen = vec![ordner.to_owned()];
    while let Some(ort) = offen.pop() {
        for eintrag in fs::read_dir(ort).unwrap() {
            let pfad = eintrag.unwrap().path();
            if pfad.is_dir() {
                offen.push(pfad);
            } else {
                let zeit = fs::metadata(&pfad).unwrap().modified().unwrap();
                let innen = pfad.strip_prefix(ordner).unwrap().to_owned();
                alle.insert(innen, (fs::read(&pfad).unwrap(), zeit));
            }
        }
    }
    alle
}

/// Wie im Explorer: Die Kopie behält ihre Änderungszeit.
fn kopieren(von: &Path, nach: &Path) {
    fs::create_dir_all(nach).unwrap();
    for (innen, (inhalt, zeit)) in dateien(von) {
        let pfad = nach.join(innen);
        fs::write(&pfad, inhalt).unwrap();
        let datei = fs::File::options().write(true).open(&pfad).unwrap();
        datei.set_modified(zeit).unwrap();
    }
}

impl Test {
    fn ort(&self, name: &str) -> PathBuf {
        self.ordner.path().join(name)
    }

    fn text(&self, name: &str) -> String {
        self.ort(name).to_string_lossy().into_owned()
    }

    /// Entscheidet die nächsten Fotos und wartet, bis im Zielordner genau jedes Ja der Auswahl liegt.
    #[track_caller]
    fn entscheiden(&mut self, ja: &[bool]) {
        self.bis("Angaben", |t| t.z.fotos(t.a()).iter().all(|f| f.breite > 0));
        for ja in ja {
            let e = if *ja {
                Entscheidung::Ja
            } else {
                Entscheidung::Nein
            };
            self.los(Befehl::Entscheiden(e));
        }
        self.bis("fertige Bilder", |t| {
            let raus = t.z.ausgeschlossen(t.a());
            let mut staende = t.a().fotos.iter();
            staende.all(|(id, f)| {
                f.entscheidung != Some(Entscheidung::Ja) || f.datei.is_some() != raus.contains(id)
            })
        });
    }

    fn erstes_zeigen(&mut self) {
        let erstes = self.z.fotos(self.a())[0].id.clone();
        self.los(Befehl::FotoZeigen(erstes));
    }

    /// Beendet das Programm und startet es neu. Die Quellordner werden wie sonst auch gelesen.
    fn neustart(mut self) -> Self {
        self.los(Befehl::Startseite);
        self.beenden(Duration::from_secs(20));
        self.post.warte_ende();
        Self::wieder(self.ordner)
    }

    fn wieder(ordner: tempfile::TempDir) -> Self {
        let mut t = Self::in_ordner(ordner);
        t.arbeiter().start_ordner_lesen(&t.z);
        t.bis("Ordner lesen", |t| {
            let mut ordner = t.z.auswahlen.iter().flat_map(|a| &a.ordner);
            ordner.all(|o| {
                t.z.bestand.contains_key(&o.pfad) || t.z.nicht_erreichbar.contains_key(&o.pfad)
            })
        });
        t
    }

    fn hinweise(&self) -> Vec<&Hinweis> {
        let hinweise = self.rest.iter().filter_map(|a| match a {
            Auftrag::Hinweis(h) => Some(h),
            _ => None,
        });
        hinweise.collect()
    }

    /// Ersetzt „fotos“ in der ersten Auswahl und wartet auf die Antwort.
    #[track_caller]
    fn ersetzen(&mut self, neu: &str) -> Hinweis {
        self.rest.clear();
        self.los(Befehl::OrdnerErsetzen {
            auswahl: self.z.auswahlen[0].id.clone(),
            alt: self.text("fotos"),
            neu: self.ort(neu),
        });
        self.bis("Antwort", |t| !t.hinweise().is_empty());
        self.hinweise()[0].clone()
    }

    /// Entscheidung nach dem Namen des Fotos in diesem Ordner, auch wenn es gerade fehlt
    fn entschieden(&self, ordner: &str) -> Vec<(String, Entscheidung)> {
        let ordner = FotoId::neu(&self.text(ordner), 0, 0);
        let ordner = ordner.als_text().trim_end_matches("|0|0").to_owned() + "\\";
        let fotos = self.z.auswahlen[0].fotos.iter();
        fotos
            .filter_map(|(id, stand)| {
                let name = id.als_text().strip_prefix(&ordner)?.split(".jpg").next()?;
                Some((name.to_owned(), stand.entscheidung?))
            })
            .collect()
    }

    /// So viele fertige Bilder kennt der Stand. Beim Warten nicht in den Zielordner sehen: Dort
    /// verschwindet beim Umbenennen gerade eine Datei.
    fn abgelegt(&self) -> usize {
        let staende = self.z.auswahlen[0].fotos.values();
        staende.filter(|f| f.datei.is_some()).count()
    }

    /// Entscheidungen, wie sie auf der Platte stehen
    fn gesichert(&self) -> BTreeMap<FotoId, FotoStand> {
        let orte = Orte::in_ordner(self.ort("programm"));
        let inhalt = fs::read(orte.auswahl(&self.z.auswahlen[0].id)).unwrap();
        serde_json::from_slice::<Auswahl>(&inhalt).unwrap().fotos
    }
}

fn liste(fotos: &[(&str, Entscheidung)]) -> Vec<(String, Entscheidung)> {
    fotos.iter().map(|(n, e)| ((*n).to_owned(), *e)).collect()
}

use Entscheidung::{Ja, Nein};

fn ersetzt(name: &str, fehlend: usize, schon_entschieden: usize) -> Hinweis {
    Hinweis::OrdnerErsetzt {
        name: name.into(),
        fehlend,
        schon_entschieden,
    }
}

/// Regel 1: Der neue Ordner hat schon eigene Entscheidungen, in dieser und in einer anderen Auswahl.
#[test]
fn eigene_entscheidungen_im_neuen_ordner_bleiben() {
    let mut t = Test::neu(&namen(4));
    let (alt, neu) = (t.ort("fotos"), t.ort("neu"));
    kopieren(&alt, &neu);
    let (alt_text, neu_text) = (t.text("fotos"), t.text("neu"));

    // Im neuen Ordner Nein und Ja, danach im alten Ja, Ja, Nein, Ja.
    t.los(Befehl::NeueAuswahl);
    let ziel = t.text("Ziel");
    t.los(Befehl::ZielordnerSetzen(ziel.clone()));
    t.los(Befehl::OrdnerHinzufuegen(vec![neu.clone()]));
    t.bis("neuer Ordner", |t| !t.a().ordner.is_empty());
    t.los(Befehl::Starten);
    t.entscheiden(&[false, true]);
    t.los(Befehl::OrdnerHinzufuegen(vec![alt.clone()]));
    t.bis("alter Ordner", |t| t.a().ordner.len() == 2);
    t.los(Befehl::OrdnerEntfernen(neu_text.clone()));
    t.los(Befehl::ZuOrdnerSpringen(alt_text));
    t.entscheiden(&[true, true, false, true]);
    assert_eq!(t.a().fotos.len(), 6);
    t.los(Befehl::Startseite);

    // Eine andere Auswahl mit demselben Zielordner hat im neuen Ordner alles abgelehnt bis auf eins.
    t.los(Befehl::NeueAuswahl);
    t.los(Befehl::ZielordnerSetzen(ziel));
    t.los(Befehl::OrdnerHinzufuegen(vec![neu.clone()]));
    t.bis("anderer Entwurf", |t| !t.a().ordner.is_empty());
    t.los(Befehl::Starten);
    t.entscheiden(&[false, false, true, false]);
    let andere = t.a().clone();
    let t = t.neustart();
    fs::rename(&alt, t.ort("weg")).unwrap();
    let bilder = dateien(&t.ziel().join("Quer"));
    let mut t = t.neustart();

    assert_eq!(t.ersetzen("neu"), ersetzt("neu", 0, 2));
    let alte = liste(&[("bild0000", Ja), ("bild0001", Ja)]);
    assert_eq!(t.entschieden("fotos"), alte, "im alten Ordner bleibt es");
    let neue = [
        ("bild0000", Nein),
        ("bild0001", Ja),
        ("bild0002", Nein),
        ("bild0003", Ja),
    ];
    assert_eq!(t.entschieden("neu"), liste(&neue));
    assert_eq!(t.z.auswahlen[1].fotos, andere.fotos, "fremde Auswahl");

    // So steht es auch nach einem Neustart da, und die Bilder liegen noch.
    let mut t = t.neustart();
    assert_eq!(t.entschieden("fotos"), alte);
    assert_eq!(t.entschieden("neu"), liste(&neue));
    assert_eq!(t.z.auswahlen[1].fotos, andere.fotos);
    let mut da = dateien(&t.ziel().join("Quer"));
    for (name, bild) in &bilder {
        assert_eq!(da.remove(name).as_ref(), Some(bild), "{}", name.display());
    }
    // Dazu nur das Ja aus dem neuen Ordner. Ohne ihn in der Liste lag dessen Bild im Papierkorb.
    assert_eq!(da.len(), 1);

    // Hin und zurück ändert an keinem einzigen Foto etwas.
    fs::rename(t.ort("neu"), t.ort("noch einmal")).unwrap();
    let stand = t.z.auswahlen[0].fotos.clone();
    t = t.neustart();
    let alt = t.text("neu");
    t.rest.clear();
    t.los(Befehl::OrdnerErsetzen {
        auswahl: t.z.auswahlen[0].id.clone(),
        alt,
        neu: t.ort("noch einmal"),
    });
    t.bis("Antwort", |t| !t.hinweise().is_empty());
    assert_eq!(*t.hinweise()[0], ersetzt("noch einmal", 0, 0));
    assert_eq!(t.entschieden("noch einmal"), liste(&neue));
    t.los(Befehl::Rueckgaengig);
    assert_eq!(t.z.auswahlen[0].fotos, stand);
}

/// Regel 1: Der neue Stand lässt sich weder im eigenen Ordner noch als Kopie sichern, und das
/// Programm endet so. Dann gilt der alte, und der Zielordner passt noch dazu.
#[test]
fn scheiterndes_sichern_verliert_weder_entscheidungen_noch_bilder() {
    let mut t = Test::neu(&namen(4));
    t.auswahl_starten();
    t.entscheiden(&[true, false, true]);
    let mut t = t.neustart();
    let vorher = t.z.auswahlen[0].clone();
    let bilder = t.fertige();
    assert_eq!(bilder.len(), 2);
    fs::rename(t.ort("fotos"), t.ort("neu")).unwrap();
    t = t.neustart();

    let orte = Orte::in_ordner(t.ort("programm"));
    let sperre = OrdnerSperre::neu(&orte.auswahlen());
    assert_eq!(t.ersetzen("neu"), ersetzt("neu", 0, 0));
    t.bis("Fehler gemeldet", |t| {
        let mut hinweise = t.hinweise().into_iter();
        hinweise.any(|h| matches!(h, Hinweis::Fehler(_)))
    });
    // Der Zielordner wird trotzdem angeglichen.
    let id = t.z.auswahlen[0].id.clone();
    t.los(Befehl::Weitermachen(id));
    t.entscheiden(&[true]);
    assert_eq!(t.fertige().len(), 3);
    t.beenden(Duration::from_millis(100));
    t.post.warte_ende();
    drop(sperre);
    // Kam die Kopie an, gilt sie, siehe `nach_trotzdem_schliessen_gilt_die_neuere_kopie`.
    let kopie = Orte::kopie(&t.ziel());
    let mut stand: serde_json::Value = serde_json::from_slice(&fs::read(&kopie).unwrap()).unwrap();
    stand["auswahlen"][&vorher.id.0] = serde_json::to_value(&vorher).unwrap();
    fs::write(&kopie, stand.to_string()).unwrap();

    let mut t = Test::wieder(t.ordner);
    assert_eq!(t.z.auswahlen[0].ordner, vorher.ordner);
    assert_eq!(t.z.auswahlen[0].fotos, vorher.fotos);
    let papierkorb = t.ziel().join(".papierkorb");
    assert!(!papierkorb.exists());
    // Auch ein Abgleich mit dem alten Stand lässt die Bilder liegen, obwohl der Ordner fehlt. Weg
    // kommt nur das eine, dessen Entscheidung nie gesichert war.
    let id = t.z.auswahlen[0].id.clone();
    t.los(Befehl::Weitermachen(id));
    let mut t = t.neustart();
    assert_eq!(t.fertige(), bilder);
    assert_eq!(dateien(&papierkorb).len(), 1);
    assert_eq!(t.ersetzen("neu"), ersetzt("neu", 0, 0));
    let id = t.z.auswahlen[0].id.clone();
    t.los(Befehl::Weitermachen(id));
    t.entscheiden(&[false]);
    // Beim Beenden wird der Zielordner fertig angeglichen.
    let t = t.neustart();
    assert_eq!(t.fertige(), bilder);
}

/// Regel 2: Gibt es Entscheidungen und passt keine, ändert sich nichts.
#[test]
fn falscher_ordner_aendert_nichts() {
    let mut t = Test::neu(&namen(3));
    t.auswahl_starten();
    t.entscheiden(&[true, false]);
    let mut t = t.neustart();
    fs::rename(t.ort("fotos"), t.ort("neu")).unwrap();
    // gleiche Namen, andere Fotos
    fs::create_dir(t.ort("fremd")).unwrap();
    for name in namen(3) {
        fs::write(t.ort("fremd").join(name), "ein ganz anderes Foto").unwrap();
    }
    // nur das eine Foto, das noch offen ist
    kopieren(&t.ort("neu"), &t.ort("offen"));
    fs::remove_file(t.ort("offen").join("bild0000.jpg")).unwrap();
    fs::remove_file(t.ort("offen").join("bild0001.jpg")).unwrap();
    fs::create_dir(t.ort("leer")).unwrap();
    t = t.neustart();
    let vorher = (t.z.auswahlen.clone(), t.z.bestand.clone());
    let gesichert = t.gesichert();

    let nein = |name: &str| Hinweis::OrdnerPasstNicht(name.into());
    assert_eq!(t.ersetzen("fremd"), nein("fremd"));
    assert_eq!(t.ersetzen("offen"), nein("offen"));
    let leer = Hinweis::OrdnerOhneFotos("leer".into());
    assert_eq!(t.ersetzen("leer"), leer);
    assert!(matches!(t.ersetzen("gibt es nicht"), Hinweis::Fehler(_)));
    assert_eq!((t.z.auswahlen.clone(), t.z.bestand.clone()), vorher);
    assert!(t.z.start_verlauf.is_empty());
    assert!(t.z.nicht_erreichbar.contains_key(&t.text("fotos")));
    let mut t = t.neustart();
    assert_eq!(t.gesichert(), gesichert);
    assert_eq!(t.ersetzen("neu"), ersetzt("neu", 0, 0));
}

/// Regel 2: Ist nichts entschieden, lässt sich auch nichts falsch zuordnen.
#[test]
fn ohne_entscheidungen_gilt_der_gewaehlte_ordner() {
    let mut t = Test::neu(&namen(3));
    t.auswahl_starten();
    let mut t = t.neustart();
    fs::rename(t.ort("fotos"), t.ort("neu")).unwrap();
    fs::create_dir(t.ort("leer")).unwrap();
    t = t.neustart();
    let originale = dateien(&t.ort("neu"));
    let vorher = t.z.auswahlen[0].clone();
    let leer = Hinweis::OrdnerOhneFotos("leer".into());
    assert_eq!(t.ersetzen("leer"), leer);

    let umgestellt = Hinweis::OrdnerUmgestellt("neu".into());
    assert_eq!(t.ersetzen("neu"), umgestellt);
    t.los(Befehl::Rueckgaengig);
    assert_eq!(t.z.auswahlen[0].ordner, vorher.ordner);
    assert_eq!(t.ersetzen("neu"), umgestellt);
    let mut t = t.neustart();
    assert_eq!(t.z.auswahlen[0].ordner[0].pfad, t.text("neu"));
    let id = t.z.auswahlen[0].id.clone();
    t.los(Befehl::Weitermachen(id));
    t.entscheiden(&[true, false, true]);
    assert_eq!(t.fertige().len(), 2);
    let alle = liste(&[("bild0000", Ja), ("bild0001", Nein), ("bild0002", Ja)]);
    assert_eq!(t.entschieden("neu"), alle);
    assert_eq!(dateien(&t.ort("neu")), originale);
}

/// Mit dem Ordner ist auch sein Unterordner umgezogen, der eigens in der Liste steht. Beide lassen
/// sich ersetzen, egal in welchem etwas entschieden ist und welcher zuerst drankommt.
#[test]
fn ordner_und_unterordner_lassen_sich_beide_ersetzen() {
    let namen = ["bild0000.jpg", "bild0001.jpg", "Bucht/x.jpg", "Bucht/y.jpg"];
    for in_bucht in [false, true] {
        for bucht_zuerst in [false, true] {
            let fall = format!("{in_bucht} {bucht_zuerst}");
            let mut t = Test::neu(&[]);
            fs::create_dir(t.ort("fotos").join("Bucht")).unwrap();
            for name in namen {
                fs::write(t.ort("fotos").join(name), name).unwrap();
            }
            t.auswahl_starten();
            t.los(Befehl::OrdnerHinzufuegen(vec![
                t.ort("fotos").join("Bucht"),
            ]));
            t.bis("Bucht", |t| t.a().ordner.len() == 2);
            let innen = |f: &FotoInfo| f.pfad.to_string_lossy().contains("Bucht");
            let ziele: Vec<_> = {
                let fotos = t.z.fotos(t.a());
                let gesucht = fotos.iter().filter(|f| innen(f) == in_bucht);
                let innen = if in_bucht { "bucht\\" } else { "" };
                let gesucht = gesucht.map(|f| (f.id.clone(), format!("{innen}{}", f.name)));
                gesucht.collect()
            };
            assert_eq!(ziele.len(), 2, "{fall}");
            let mut soll = Vec::new();
            for ((foto, name), ja) in ziele.into_iter().zip([true, false]) {
                t.los(Befehl::FotoZeigen(foto));
                t.entscheiden(&[ja]);
                soll.push((name, if ja { Ja } else { Nein }));
            }
            soll.sort_by(|a, b| a.0.cmp(&b.0));
            let mut t = t.neustart();
            let bilder = t.fertige();
            fs::rename(t.ort("fotos"), t.ort("See")).unwrap();
            t = t.neustart();

            let mut paare = [
                (t.ort("fotos"), t.ort("See")),
                (t.ort("fotos").join("Bucht"), t.ort("See").join("Bucht")),
            ];
            if bucht_zuerst {
                paare.reverse();
            }
            for (alt, neu) in &paare {
                t.rest.clear();
                t.los(Befehl::OrdnerErsetzen {
                    auswahl: t.z.auswahlen[0].id.clone(),
                    alt: alt.to_string_lossy().into_owned(),
                    neu: neu.clone(),
                });
                t.bis("Antwort", |t| !t.hinweise().is_empty());
                let passt = !matches!(t.hinweise()[0], Hinweis::OrdnerPasstNicht(_));
                assert!(passt, "{fall}: {}", neu.display());
            }
            let t = t.neustart();
            let ordner = t.z.auswahlen[0].ordner.iter().map(|o| o.pfad.clone());
            let da = [
                t.text("See"),
                t.ort("See").join("Bucht").to_string_lossy().into(),
            ];
            assert!(ordner.eq(da), "{fall}");
            assert!(t.z.nicht_erreichbar.is_empty(), "{fall}");
            assert_eq!(t.entschieden("See"), soll, "{fall}");
            assert_eq!(t.fertige(), bilder, "{fall}");
        }
    }
}

/// Regel 3: Fehlende Fotos werden gezählt, ihre Entscheidungen und Bilder bleiben.
#[test]
fn fehlende_fotos_werden_genannt_und_bleiben_entschieden() {
    let mut t = Test::neu(&namen(5));
    t.auswahl_starten();
    t.entscheiden(&[true, true, false, false]);
    let mut t = t.neustart();
    let bilder = t.fertige();
    fs::rename(t.ort("fotos"), t.ort("neu")).unwrap();
    for nr in [1, 2, 4] {
        fs::remove_file(t.ort("neu").join(format!("bild{nr:04}.jpg"))).unwrap();
    }
    t = t.neustart();

    // Das fünfte war noch offen und zählt nicht.
    assert_eq!(t.ersetzen("neu"), ersetzt("neu", 2, 0));
    let mut t = t.neustart();
    let fehlende = liste(&[("bild0001", Ja), ("bild0002", Nein)]);
    let gefundene = liste(&[("bild0000", Ja), ("bild0003", Nein)]);
    assert_eq!(t.entschieden("fotos"), fehlende);
    assert_eq!(t.entschieden("neu"), gefundene);
    // Ein neues Foto kommt dazu und wird abgelegt, die beiden alten Bilder bleiben.
    fs::write(t.ort("neu").join("bild0009.jpg"), "neu").unwrap();
    t = t.neustart();
    let id = t.z.auswahlen[0].id.clone();
    t.los(Befehl::Weitermachen(id));
    t.entscheiden(&[true]);
    assert_eq!(t.fertige()[..2], bilder);
    assert_eq!(t.fertige().len(), 3);
}

/// Regel 4: Fertige Bilder bleiben unberührt liegen, auch nach „Ganz von vorn“ und beim Zurücknehmen.
#[test]
fn fertige_bilder_bleiben_liegen_und_kommen_nicht_doppelt() {
    let mut t = Test::neu(&namen(6));
    t.auswahl_starten();
    let mut ablage = t.a().ablage.clone();
    ablage.name.teile = vec![Baustein::Nummer];
    t.los(Befehl::AblageSetzen(ablage));
    // Das erste Foto bleibt offen, seine Nummer kommt erst später dazwischen.
    let zweites = t.z.fotos(t.a())[1].id.clone();
    t.los(Befehl::FotoZeigen(zweites));
    t.entscheiden(&[true, true, true]);
    let mut t = t.neustart();
    let vorher = dateien(&t.ziel().join("Quer"));
    assert_eq!(vorher.len(), 3);
    fs::rename(t.ort("fotos"), t.ort("neu")).unwrap();
    t = t.neustart();

    assert_eq!(t.ersetzen("neu"), ersetzt("neu", 0, 0));
    let id = t.z.auswahlen[0].id.clone();
    t.los(Befehl::Weitermachen(id.clone()));
    t.erstes_zeigen();
    // Erst wenn dieses Bild liegt, ist auch der Abgleich nach dem Ersetzen vorbei.
    t.entscheiden(&[true]);
    let papierkorb = t.ziel().join(".papierkorb");
    let nachher = dateien(&t.ziel().join("Quer"));
    assert_eq!(nachher.len(), 4);
    for (name, bild) in &vorher {
        assert_eq!(nachher.get(name), Some(bild), "{}", name.display());
    }
    assert!(!papierkorb.exists());

    // Beim Verlassen wird neu gezählt, danach alles zurückgenommen.
    t.los(Befehl::Startseite);
    let gezaehlt = [
        ("001", "bild0000 1"),
        ("002", "bild0001 1"),
        ("003", "bild0002 1"),
        ("004", "bild0003 1"),
    ];
    let gezaehlt = gezaehlt.map(|(n, i)| (n.to_owned(), i.to_owned()));
    let entschieden = t.entschieden("neu");
    let fertig = |t: &Test| t.fertige() == gezaehlt;
    t.bis("neu gezählt", |t| {
        let stand = t.z.auswahlen[0].fotos.values();
        let namen = stand.filter_map(|f| f.datei.as_deref());
        namen
            .into_iter()
            .eq(["001", "002", "003", "004"].map(|n| format!("Quer/{n}.jpg")))
    });
    assert!(fertig(&t));
    assert!(matches!(
        t.z.start_verlauf.last(),
        Some(StartSchritt::OrdnerErsetzt(_))
    ));
    t.los(Befehl::Rueckgaengig);
    assert_eq!(t.entschieden("fotos"), entschieden);
    let mut t = t.neustart();
    assert_eq!(t.z.auswahlen[0].ordner[0].pfad, t.text("fotos"));
    assert!(fertig(&t));
    assert!(!papierkorb.exists());

    // Nach „Ganz von vorn“ bleiben die Bilder, bis neu entschieden ist (S8).
    fs::rename(t.ort("neu"), t.ort("fotos")).unwrap();
    t = t.neustart();
    t.los(Befehl::Weitermachen(id.clone()));
    let fotos = t.text("fotos");
    t.los(Befehl::GanzVonVorn(fotos));
    t = t.neustart();
    fs::rename(t.ort("fotos"), t.ort("anders")).unwrap();
    t = t.neustart();
    assert_eq!(t.ersetzen("anders"), ersetzt("anders", 0, 0));
    t.los(Befehl::Weitermachen(id));
    t.erstes_zeigen();
    t.entscheiden(&[true]);
    // Beim Beenden wird der Zielordner fertig angeglichen.
    let t = t.neustart();
    assert_eq!(t.entschieden("anders"), liste(&[("bild0000", Ja)]));
    assert!(fertig(&t));
    assert!(!papierkorb.exists());
}

/// Regel 4: Hat der neue Ordner schon ein Ja, zu dem das Bild noch fehlt, gibt es trotzdem nur eins.
#[test]
fn zweimal_ja_gibt_nicht_zwei_bilder() {
    let mut t = Test::neu(&namen(2));
    t.auswahl_starten();
    t.entscheiden(&[true]);
    let mut t = t.neustart();
    let bilder = t.fertige();
    fs::rename(t.ort("fotos"), t.ort("neu")).unwrap();
    let foto = fs::metadata(t.ort("neu").join("bild0000.jpg")).unwrap();
    let zeit = foto.modified().unwrap();
    let zeit = zeit.duration_since(std::time::UNIX_EPOCH).unwrap();
    let pfad = t.ort("neu").join("bild0000.jpg");
    let dort = FotoId::neu(&pfad.to_string_lossy(), foto.len(), zeit.as_secs() as i64);
    let ja = FotoStand {
        entscheidung: Some(Ja),
        ..FotoStand::default()
    };
    t = t.neustart();
    t.z.auswahlen[0].fotos.insert(dort, ja);
    assert_eq!(t.ersetzen("neu"), ersetzt("neu", 0, 0));
    let id = t.z.auswahlen[0].id.clone();
    t.los(Befehl::Weitermachen(id));
    // Das doppelte Ja bleibt ohne Bild gemerkt, darauf wartet `entscheiden` vergeblich.
    t.los(Befehl::Entscheiden(Nein));
    let mut t = t.neustart();
    let beginn = Instant::now();
    t.bis("Zeit für den Abgleich", |_| {
        beginn.elapsed() > Duration::from_millis(600)
    });
    assert_eq!(t.fertige(), bilder);
}

/// Regel 5: Rückgängig betrifft nur das Ersetzen. Später Entschiedenes, Name und Rahmen bleiben.
#[test]
fn rueckgaengig_nimmt_nur_das_ersetzen_zurueck() {
    let mut t = Test::neu(&namen(6));
    t.auswahl_starten();
    t.entscheiden(&[true, false]);
    let mut t = t.neustart();
    fs::rename(t.ort("fotos"), t.ort("neu")).unwrap();
    t = t.neustart();
    assert_eq!(t.ersetzen("neu"), ersetzt("neu", 0, 0));

    let id = t.z.auswahlen[0].id.clone();
    t.los(Befehl::Weitermachen(id.clone()));
    let rahmen = kern::auswahl::Rahmen::neu("Flur", 800, 600);
    t.los(Befehl::RahmenSetzen(rahmen.clone()));
    t.entscheiden(&[true, true, false]);
    // Das erste Foto wird nachträglich ein Nein.
    t.erstes_zeigen();
    t.los(Befehl::Entscheiden(Nein));
    t.bis("Bild weg", |t| t.abgelegt() == 2);
    t.los(Befehl::Startseite);
    let bilder = t.fertige();
    let spaeter = [
        ("bild0000", Nein),
        ("bild0001", Nein),
        ("bild0002", Ja),
        ("bild0003", Ja),
        ("bild0004", Nein),
    ];
    let verlauf = t.z.auswahlen[0].verlauf.len();
    assert_eq!(t.entschieden("neu"), liste(&spaeter));

    t.los(Befehl::Rueckgaengig);
    let mut t = t.neustart();
    let a = &t.z.auswahlen[0];
    assert_eq!(a.ordner[0].pfad, t.text("fotos"));
    assert_eq!(a.rahmen, rahmen);
    assert_eq!(a.verlauf.len(), verlauf);
    assert_eq!(t.entschieden("fotos"), liste(&spaeter));
    assert_eq!(t.entschieden("neu"), []);
    assert_eq!(t.fertige(), bilder);

    // Ist der alte Ordner wieder da, geht es dort weiter, und der Verlauf stimmt.
    fs::rename(t.ort("neu"), t.ort("fotos")).unwrap();
    t = t.neustart();
    t.los(Befehl::Weitermachen(id));
    let offen = t.aktuell();
    assert_eq!(t.z.foto(&offen).unwrap().name, "bild0005");
    t.entscheiden(&[true]);
    assert_eq!(t.fertige().len(), 3);
    t.los(Befehl::Rueckgaengig);
    t.los(Befehl::Rueckgaengig);
    assert_eq!(t.entschieden("fotos")[0], ("bild0000".into(), Ja));
    t.bis("Bild wieder da", |t| t.abgelegt() == 3);
    assert_eq!(t.fertige().len(), 3);
}

/// Regel 6: Weder im alten noch im neuen Ordner ändert sich eine Datei.
#[test]
fn originale_bleiben_beim_ersetzen_unveraendert() {
    let mut t = Test::neu(&namen(5));
    t.auswahl_starten();
    t.entscheiden(&[true, false, true]);
    let mut t = t.neustart();
    fs::rename(t.ort("fotos"), t.ort("neu")).unwrap();
    // schreibgeschützt, wie im Bauplan unter „Schutz der Originale“
    let schutz = |t: &Test, an: bool| {
        for (name, _) in dateien(&t.ort("neu")) {
            let pfad = t.ort("neu").join(name);
            let mut rechte = fs::metadata(&pfad).unwrap().permissions();
            rechte.set_readonly(an);
            fs::set_permissions(&pfad, rechte).unwrap();
        }
    };
    schutz(&t, true);
    let vorher = dateien(&t.ort("neu"));
    t = t.neustart();
    let id = t.z.auswahlen[0].id.clone();
    assert_eq!(t.ersetzen("neu"), ersetzt("neu", 0, 0));
    t.los(Befehl::Weitermachen(id));
    t.entscheiden(&[true]);
    t.los(Befehl::Startseite);
    t.los(Befehl::Rueckgaengig);
    assert_eq!(t.ersetzen("neu"), ersetzt("neu", 0, 0));
    let t = t.neustart();
    assert_eq!(dateien(&t.ort("neu")), vorher);
    assert!(!t.ort("fotos").exists());
    schutz(&t, false);
}

/// Die Karte ist schon offen, wenn der neue Ordner gelesen ist: Das gemerkte Foto wird geladen.
#[test]
fn ersetzen_waehrend_aussuchen_laedt_das_foto() {
    let mut t = Test::neu(&namen(4));
    t.auswahl_starten();
    t.entscheiden(&[true, false]);
    let mut t = t.neustart();
    fs::rename(t.ort("fotos"), t.ort("neu")).unwrap();
    t = t.neustart();
    let id = t.z.auswahlen[0].id.clone();
    t.los(Befehl::Weitermachen(id));
    t.bis("alter Ordner fehlt", |t| !t.hinweise().is_empty());
    assert!(t.z.foto(&t.aktuell()).is_none());
    assert!(matches!(t.ersetzen("neu"), Hinweis::OrdnerErsetzt { .. }));
    let foto = t.aktuell();
    assert_eq!(t.z.foto(&foto).unwrap().name, "bild0002");
    t.bis("Foto geladen", |t| t.arbeiter().foto(&foto).is_some());
}

/// Taucht der alte Ordner während der Suche wieder auf oder ist der neue schon dabei, bleibt es so.
#[test]
fn ersetzen_ohne_grund_aendert_nichts() {
    let mut t = Test::neu(&namen(2));
    kopieren(&t.ort("fotos"), &t.ort("neu"));
    t.auswahl_starten();
    t.entscheiden(&[true]);
    t.los(Befehl::Startseite);
    let vorher = t.z.auswahlen.clone();
    assert_eq!(t.ersetzen("neu"), Hinweis::WiederDa(1));
    assert_eq!(t.z.auswahlen, vorher);

    let neu = OrdnerWahl::neu(t.text("neu"));
    t.z.auswahlen[0].ordner.push(neu);
    fs::rename(t.ort("fotos"), t.ort("weg")).unwrap();
    let mut t = t.neustart();
    let vorher = t.z.auswahlen.clone();
    assert_eq!(t.ersetzen("neu"), Hinweis::OrdnerSchonDa("neu".into()));
    assert_eq!(t.z.auswahlen, vorher);
}

/// Ein abgewählter Ordner nimmt seine Bilder aus dem Zielordner mit, und gewählt bringt er sie
/// zurück. Solange er fehlt, bleibt alles liegen.
#[test]
fn abgewaehlter_ordner_nimmt_seine_bilder_erst_mit_wenn_er_da_ist() {
    let mut t = Test::neu(&namen(2));
    fs::create_dir(t.ort("zwei")).unwrap();
    fs::write(t.ort("zwei").join("x.jpg"), "x").unwrap();
    let zwei = t.text("zwei");
    t.los(Befehl::NeueAuswahl);
    t.ziel_waehlen();
    t.los(Befehl::OrdnerHinzufuegen(vec![
        t.ort("fotos"),
        t.ort("zwei"),
    ]));
    t.bis("Ordner lesen", |t| t.z.fotos(t.a()).len() == 3);
    t.los(Befehl::Starten);
    t.entscheiden(&[true, true, true]);
    let alle = t.fertige();
    let id = t.a().id.clone();

    fs::rename(t.ort("zwei"), t.ort("abgesteckt")).unwrap();
    t = t.neustart();
    t.los(Befehl::Weitermachen(id.clone()));
    t.los(Befehl::AnsichtOeffnen(Ansicht::Ordner));
    t.los(Befehl::OrdnerUmschalten(zwei.clone()));
    t = t.neustart();
    assert_eq!(t.fertige(), alle, "der Ordner fehlt nur");

    // Er taucht erst wieder auf, nachdem er abgewählt ist.
    fs::rename(t.ort("abgesteckt"), t.ort("zwei")).unwrap();
    t = t.neustart();
    t.bis("Bild weg", |t| t.fertige().len() == 2);
    t.bis("Stand weiß es", |t| t.abgelegt() == 2);
    assert_eq!(t.entschieden("zwei"), liste(&[("x", Ja)]));

    t.los(Befehl::Weitermachen(id));
    t.los(Befehl::AnsichtOeffnen(Ansicht::Ordner));
    t.los(Befehl::OrdnerUmschalten(zwei));
    let t = t.neustart();
    assert_eq!(t.fertige(), alle);
}
