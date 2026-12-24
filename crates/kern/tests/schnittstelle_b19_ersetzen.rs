//! „Ordner suchen“ in Fällen, die mit echten Dateien schwer nachzustellen sind: andere Laufwerke,
//! verschachtelte Ordner und Verlauf. Die Regeln mit echten Dateien prüft `app::arbeiter`.
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use chrono::{Duration, NaiveDate, NaiveDateTime};
use kern::anwenden;
use kern::auswahl::*;
use kern::befehl::{Auftrag, Befehl, Hinweis, Meldung};
use kern::zustand::{Ansicht, FotoInfo, Zeit, Zustand};

use Entscheidung::{Ja, Nein};

fn uhr() -> NaiveDateTime {
    let tag = NaiveDate::from_ymd_opt(2026, 12, 22).unwrap();
    tag.and_hms_opt(20, 0, 0).unwrap()
}

/// Größe und Zeit ergeben sich aus dem Dateinamen, damit Kopien überall gleich sind.
fn foto(ordner: &str, innen: &str) -> FotoInfo {
    let pfad = format!("{ordner}\\{innen}");
    let name = innen.rsplit('\\').next().unwrap();
    let wert: i64 = name.bytes().map(i64::from).sum();
    FotoInfo {
        id: FotoId::neu(&pfad, wert as u64, wert),
        pfad: PathBuf::from(&pfad),
        name: name.into(),
        breite: 3000,
        hoehe: 2000,
        zeit: uhr() + Duration::seconds(wert),
        aufnahme_bekannt: true,
        geaendert: 0,
        aehnlich: None,
        verwackelt: false,
        vorschlag: None,
    }
}

fn fotos(ordner: &str, namen: &[&str]) -> Vec<FotoInfo> {
    namen.iter().map(|n| foto(ordner, n)).collect()
}

struct Test {
    z: Zustand,
    ms: u64,
}

impl Test {
    /// Eine Auswahl, zu der gemerkt ist, was in `staende` steht. Kein Ordner ist gelesen.
    fn neu(ordner: &[&str], staende: &[(&str, &str, Entscheidung)]) -> Self {
        let mut a = Auswahl::neu(AuswahlId("a".into()), uhr());
        a.ablage.ort = "D:\\Bilderrahmen".into();
        a.ordner = ordner.iter().map(|o| OrdnerWahl::neu(*o)).collect();
        for (ordner, name, e) in staende {
            let stand = FotoStand {
                entscheidung: Some(*e),
                ..FotoStand::default()
            };
            a.fotos.insert(foto(ordner, name).id, stand);
        }
        let jetzt = Zeit { ms: 0, uhr: uhr() };
        let z = Zustand::neu(Default::default(), vec![a], jetzt);
        Self { z, ms: 0 }
    }

    fn los(&mut self, befehl: Befehl) -> Vec<Auftrag> {
        self.ms += 1000;
        let uhr = uhr() + Duration::milliseconds(self.ms as i64);
        anwenden(&mut self.z, befehl, Zeit { ms: self.ms, uhr })
    }

    fn gelesen(&mut self, ordner: &str, namen: &[&str]) {
        self.los(Befehl::Gemeldet(Meldung::OrdnerGelesen {
            ordner: ordner.into(),
            fotos: fotos(ordner, namen),
            neu_fuer: None,
        }));
    }

    fn fehlt(&mut self, ordner: &str) {
        self.los(Befehl::Gemeldet(Meldung::OrdnerNichtErreichbar {
            ordner: ordner.into(),
            fehlt: true,
            grund: "nicht da".into(),
        }));
    }

    fn ersetzen(&mut self, alt: &str, neu: &str, namen: &[&str]) -> Vec<Auftrag> {
        self.los(Befehl::Gemeldet(Meldung::ErsatzGelesen {
            auswahl: AuswahlId("a".into()),
            alt: alt.into(),
            ordner: neu.into(),
            fotos: fotos(neu, namen),
        }))
    }

    fn a(&self) -> &Auswahl {
        &self.z.auswahlen[0]
    }

    fn e(&self, ordner: &str, name: &str) -> Option<Entscheidung> {
        self.a().entscheidung(&foto(ordner, name).id)
    }
}

fn hinweis(auftraege: &[Auftrag]) -> &Hinweis {
    let mut hinweise = auftraege.iter().filter_map(|a| match a {
        Auftrag::Hinweis(h) => Some(h),
        _ => None,
    });
    let hinweis = hinweise.next().unwrap();
    assert_eq!(hinweise.next(), None);
    hinweis
}

fn ersetzt(name: &str, fehlend: usize, schon_entschieden: usize) -> Hinweis {
    Hinweis::OrdnerErsetzt {
        name: name.into(),
        fehlend,
        schon_entschieden,
    }
}

#[test]
fn suchen_fragt_erst_dann_liest_es() {
    let mut t = Test::neu(&["D:\\Rom"], &[("D:\\Rom", "a", Ja)]);
    let (auswahl, alt) = (AuswahlId("a".into()), "D:\\Rom".to_owned());
    let vorher = t.z.auswahlen.clone();
    let suchen = Befehl::OrdnerErsetzenSuchen {
        auswahl: auswahl.clone(),
        alt: alt.clone(),
    };
    let dialog = Auftrag::OrdnerErsetzenSuchen {
        auswahl: auswahl.clone(),
        alt: alt.clone(),
    };
    assert_eq!(t.los(suchen), [dialog]);
    let ersetzen = |neu: &str| Befehl::OrdnerErsetzen {
        auswahl: auswahl.clone(),
        alt: alt.clone(),
        neu: neu.into(),
    };
    let lesen = Auftrag::OrdnerErsetzenLesen {
        pfad: "D:\\Neu".into(),
        auswahl: auswahl.clone(),
        alt: alt.clone(),
    };
    assert_eq!(t.los(ersetzen("D:\\Neu")), [lesen]);
    // Derselbe Ordner noch einmal: Er ist wieder da und wird nur gelesen.
    let lesen = Auftrag::OrdnerLesen {
        pfad: "D:\\Rom".into(),
        neu_fuer: None,
    };
    assert_eq!(t.los(ersetzen("d:/rom/")), [lesen]);
    assert_eq!(t.z.auswahlen, vorher);
}

/// Die Kennung nennt kein Laufwerk. Liegt dasselbe Foto auch in einem anderen Ordner der Auswahl,
/// darf es dort seine Entscheidung nicht verlieren.
#[test]
fn foto_in_einem_anderen_ordner_behaelt_seine_entscheidung() {
    let ordner = ["C:\\Fotos", "D:\\Fotos\\Rom"];
    let staende = [("C:\\Fotos", "Rom\\a", Ja), ("C:\\Fotos", "Rom\\b", Nein)];
    for gelesen in [true, false] {
        let mut t = Test::neu(&ordner, &staende);
        if gelesen {
            t.gelesen("C:\\Fotos", &["Rom\\a"]);
        }
        t.fehlt("D:\\Fotos\\Rom");
        let auftraege = t.ersetzen("D:\\Fotos\\Rom", "E:\\Sicherung", &["a", "b"]);
        assert_eq!(*hinweis(&auftraege), ersetzt("Sicherung", 0, 0));
        assert_eq!(t.e("C:\\Fotos", "Rom\\a"), Some(Ja));
        // b gibt es in C:\Fotos nicht mehr, das steht aber erst fest, wenn der Ordner gelesen ist.
        let (dort, hier) = if gelesen {
            (Some(Nein), None)
        } else {
            (None, Some(Nein))
        };
        assert_eq!(t.e("E:\\Sicherung", "b"), dort);
        assert_eq!(t.e("C:\\Fotos", "Rom\\b"), hier);
    }
}

/// Der umbenannte Ordner liegt in einem, der auch in der Liste steht.
#[test]
fn unterordner_eines_gewaehlten_ordners() {
    let staende = [("C:\\Fotos", "Rom\\a", Ja), ("C:\\Fotos", "Rom\\b", Nein)];
    let mut t = Test::neu(&["C:\\Fotos", "C:\\Fotos\\Rom"], &staende);
    t.fehlt("C:\\Fotos\\Rom");
    let auftraege = t.ersetzen("C:\\Fotos\\Rom", "C:\\Fotos\\Rom 2", &["a", "b"]);
    assert_eq!(*hinweis(&auftraege), ersetzt("Rom 2", 0, 0));
    assert_eq!(t.e("C:\\Fotos\\Rom 2", "a"), Some(Ja));
    assert_eq!(t.e("C:\\Fotos\\Rom 2", "b"), Some(Nein));
}

/// Ein ganzer Datenträger umfasst jeden Pfad. Was im neuen Ordner schon entschieden war, zählt
/// trotzdem nicht als wiedergefunden.
#[test]
fn ganzer_datentraeger_als_alter_ordner() {
    let staende = [("E:", "a", Ja), ("C:\\Karte", "x", Nein)];
    let mut t = Test::neu(&["E:\\"], &staende);
    t.fehlt("E:\\");
    let vorher = t.z.auswahlen.clone();
    let auftraege = t.ersetzen("E:\\", "C:\\Karte", &["x", "y"]);
    assert_eq!(
        *hinweis(&auftraege),
        Hinweis::OrdnerPasstNicht("Karte".into())
    );
    assert_eq!(t.z.auswahlen, vorher);

    t.ersetzen("E:\\", "C:\\Karte", &["a", "x", "y"]);
    assert_eq!(t.e("C:\\Karte", "a"), Some(Ja));
    assert_eq!(t.e("C:\\Karte", "x"), Some(Nein));
    t.los(Befehl::Weitermachen(AuswahlId("a".into())));
    t.los(Befehl::Entscheiden(Ja));
    assert_eq!(t.e("C:\\Karte", "y"), Some(Ja));
    t.los(Befehl::Startseite);
    t.los(Befehl::Rueckgaengig);
    for (name, e) in [("a", Ja), ("y", Ja)] {
        assert_eq!(t.e("E:", name), Some(e), "{name}");
    }
    assert_eq!(t.e("C:\\Karte", "x"), Some(Nein));
    assert_eq!(t.a().fotos.len(), 3);
}

/// Abgelehnt wird nur, wenn im alten Ordner wirklich etwas entschieden ist.
#[test]
fn abgelehnt_wird_nur_mit_entscheidungen_im_alten_ordner() {
    let nein = Hinweis::OrdnerPasstNicht("Neu".into());
    let ja = Hinweis::OrdnerUmgestellt("Neu".into());
    let ordner = ["D:\\Fotos\\Rom", "C:\\Fotos"];
    for (staende, gelesen, soll) in [
        // nichts oder nur anderswo entschieden
        (vec![], None, &ja),
        (vec![("C:\\Fotos", "Bonn\\a", Ja)], None, &ja),
        (vec![("C:\\Fotos", "Rom\\a", Ja)], Some("Rom\\a"), &ja),
        // Der andere Ordner ist gelesen, das Foto ist nicht dort oder das lässt sich nicht sagen
        (vec![("C:\\Fotos", "Rom\\a", Ja)], Some("Bonn\\a"), &nein),
        (vec![("C:\\Fotos", "Rom\\a", Nein)], None, &nein),
    ] {
        let mut t = Test::neu(&ordner, &staende);
        t.fehlt("D:\\Fotos\\Rom");
        if let Some(name) = gelesen {
            t.gelesen("C:\\Fotos", &[name]);
        }
        let vorher = t.z.auswahlen.clone();
        let auftraege = t.ersetzen("D:\\Fotos\\Rom", "E:\\Neu", &["x", "y"]);
        assert_eq!(hinweis(&auftraege), soll, "{staende:?} {gelesen:?}");
        if *soll == nein {
            assert_eq!(t.z.auswahlen, vorher);
            continue;
        }
        assert_eq!(t.a().ordner[0].pfad, "E:\\Neu");
        assert_eq!(t.a().fotos, vorher[0].fotos);
        t.los(Befehl::Rueckgaengig);
        assert_eq!(t.a().ordner, vorher[0].ordner);
        assert_eq!(t.a().fotos, vorher[0].fotos);
    }
}

/// Schon zugeschnitten, aber noch nicht entschieden: Der Zuschnitt geht nicht verloren.
#[test]
fn bearbeitetes_ohne_entscheidung_zieht_mit_um() {
    let mut t = Test::neu(&["D:\\Rom"], &[]);
    let gedreht = FotoStand {
        bearbeitung: Some(Bearbeitung::default()),
        ..FotoStand::default()
    };
    let (alt, neu) = (foto("D:\\Rom", "a").id, foto("D:\\Neu", "a").id);
    t.z.auswahlen[0].fotos.insert(alt, gedreht.clone());
    t.fehlt("D:\\Rom");
    let auftraege = t.ersetzen("D:\\Rom", "D:\\Neu", &["a", "b"]);
    assert_eq!(
        *hinweis(&auftraege),
        Hinweis::OrdnerUmgestellt("Neu".into())
    );
    assert_eq!(t.a().fotos[&neu].bearbeitung, gedreht.bearbeitung);
}

/// Nur der Laufwerksbuchstabe ist anders: Die Kennungen sind schon richtig.
#[test]
fn anderes_laufwerk() {
    let staende = [("D:\\Rom", "a", Ja), ("D:\\Rom", "b", Nein)];
    let mut t = Test::neu(&["D:\\Rom"], &staende);
    t.fehlt("D:\\Rom");
    let vorher = t.a().fotos.clone();
    let auftraege = t.ersetzen("D:\\Rom", "F:\\Rom", &["a", "c"]);
    assert_eq!(*hinweis(&auftraege), ersetzt("Rom", 1, 0));
    assert_eq!(t.a().ordner[0].pfad, "F:\\Rom");
    assert_eq!(t.a().fotos, vorher);
    t.los(Befehl::Rueckgaengig);
    assert_eq!(t.a().ordner[0].pfad, "D:\\Rom");
    assert_eq!(t.a().fotos, vorher);
    assert!(t.z.nicht_erreichbar["D:\\Rom"].fehlt);
}

/// Der Verlauf zieht mit um: Schritte von vor dem Ersetzen lassen sich danach zurücknehmen.
#[test]
fn verlauf_gilt_nach_dem_ersetzen_weiter() {
    let mut t = Test::neu(&["D:\\Rom"], &[]);
    let id = AuswahlId("a".into());
    t.gelesen("D:\\Rom", &["a", "b", "c", "d"]);
    t.los(Befehl::Weitermachen(id.clone()));
    for e in [Ja, Nein, Ja] {
        t.los(Befehl::Entscheiden(e));
    }
    t.los(Befehl::NeinsNochmal("D:\\Rom".into()));
    t.los(Befehl::Startseite);
    t.z.bestand.clear();
    t.fehlt("D:\\Rom");
    t.ersetzen("D:\\Rom", "D:\\Neu", &["a", "b", "c", "d"]);
    t.los(Befehl::Weitermachen(id));
    assert_eq!(t.z.aktuell(), Some(&foto("D:\\Neu", "d").id));
    t.los(Befehl::Rueckgaengig);
    assert_eq!(t.e("D:\\Neu", "b"), Some(Nein));
    for _ in 0..3 {
        t.los(Befehl::Rueckgaengig);
    }
    assert_eq!(t.z.aktuell(), Some(&foto("D:\\Neu", "a").id));
    assert!(t.a().verlauf.is_empty());
    assert!(t.a().fotos.values().all(|f| f.entscheidung.is_none()));
}

/// Während des Aussuchens nimmt Rückgängig eine Entscheidung zurück, nicht das Ersetzen.
#[test]
fn ersetzen_wird_nur_auf_der_startseite_zurueckgenommen() {
    let mut t = Test::neu(&["D:\\Rom"], &[("D:\\Rom", "a", Ja)]);
    t.fehlt("D:\\Rom");
    t.los(Befehl::Weitermachen(AuswahlId("a".into())));
    let auftraege = t.ersetzen("D:\\Rom", "D:\\Neu", &["a", "b"]);
    let b = foto("D:\\Neu", "b").id;
    assert!(auftraege.contains(&Auftrag::Laden(b.clone())));
    assert_eq!(t.z.aktuell(), Some(&b));
    assert_eq!(t.z.ansicht, Ansicht::Aussuchen);
    t.los(Befehl::Entscheiden(Nein));
    t.los(Befehl::Rueckgaengig);
    t.los(Befehl::Rueckgaengig);
    assert_eq!(t.a().ordner[0].pfad, "D:\\Neu");
    assert_eq!(t.e("D:\\Neu", "a"), Some(Ja));
}

/// Ist der neue Ordner inzwischen aus der Liste, gibt es nichts zurückzustellen.
#[test]
fn ruecknahme_ohne_den_ordner_aendert_nichts() {
    let mut t = Test::neu(&["D:\\Rom"], &[("D:\\Rom", "a", Ja)]);
    t.fehlt("D:\\Rom");
    t.ersetzen("D:\\Rom", "D:\\Neu", &["a"]);
    t.los(Befehl::Weitermachen(AuswahlId("a".into())));
    t.los(Befehl::OrdnerEntfernen("D:\\Neu".into()));
    t.los(Befehl::Startseite);
    let vorher = t.a().fotos.clone();
    let auftraege = t.los(Befehl::Rueckgaengig);
    assert_eq!(*hinweis(&auftraege), Hinweis::NichtsRueckgaengig);
    assert_eq!(t.a().fotos, vorher);
}

/// Eine andere Auswahl liest den neuen Ordner schon. Verlöre er dabei Maße und Aufnahmezeit, hießen
/// ihre fertigen Bilder beim nächsten Abgleich anders.
#[test]
fn schon_gelesener_ordner_behaelt_seine_angaben() {
    let mut t = Test::neu(&["D:\\alt"], &[("D:\\alt", "a.jpg", Ja)]);
    let mut andere = Auswahl::neu(AuswahlId("b".into()), uhr());
    andere.ordner = vec![OrdnerWahl::neu("D:\\neu")];
    t.z.auswahlen.push(andere);
    t.fehlt("D:\\alt");
    t.gelesen("D:\\neu", &["a.jpg", "b.jpg"]);
    let vorher = t.z.bestand["D:\\neu"].clone();

    // Frisch gelesen ist nur bekannt, was im Verzeichnis steht.
    let mut frisch = fotos("D:\\neu", &["a.jpg", "b.jpg", "c.jpg"]);
    for f in &mut frisch {
        (f.breite, f.hoehe, f.aufnahme_bekannt) = (0, 0, false);
    }
    let dazu = frisch[2].clone();
    let auftraege = t.los(Befehl::Gemeldet(Meldung::ErsatzGelesen {
        auswahl: AuswahlId("a".into()),
        alt: "D:\\alt".into(),
        ordner: "D:\\neu".into(),
        fotos: frisch,
    }));
    assert_eq!(*hinweis(&auftraege), ersetzt("neu", 0, 0));
    let jetzt = &t.z.bestand["D:\\neu"];
    assert_eq!(jetzt.len(), 3);
    assert!(vorher.iter().all(|f| jetzt.contains(f)));
    assert!(jetzt.contains(&dazu));
}
