//! Befunde aus dem Probelauf H1: Eine vorbereitete Auswahl bleibt, der Name ist nie leer, Ordner
//! stehen in der Reihenfolge der Wahl.
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use chrono::{Duration, NaiveDate, NaiveDateTime};
use kern::anwenden;
use kern::auswahl::*;
use kern::befehl::{Auftrag, Befehl, Hinweis, Meldung};
use kern::einstellungen::Einstellungen;
use kern::zustand::{Ansicht, FotoInfo, Zeit, Zustand};

fn uhr() -> NaiveDateTime {
    let tag = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
    tag.and_hms_opt(20, 0, 0).unwrap()
}

/// Das `n`-te Foto ist `n` Tage alt, das älteste kommt zuerst.
fn fotos(ordner: &str, anzahl: i64) -> Vec<FotoInfo> {
    let foto = |n: i64| {
        let pfad = format!("{ordner}\\{n}.jpg");
        FotoInfo {
            id: FotoId::neu(&pfad, 1000, n),
            pfad: PathBuf::from(&pfad),
            name: n.to_string(),
            breite: 3000,
            hoehe: 2000,
            zeit: uhr() - Duration::days(n),
            aufnahme_bekannt: true,
            geaendert: 0,
            aehnlich: None,
            verwackelt: false,
            vorschlag: None,
        }
    };
    (0..anzahl).map(foto).collect()
}

/// Ohne Zielordner beginnt kein Aussuchen.
fn einstellungen() -> Einstellungen {
    Einstellungen {
        zielordner: "D:\\Bilderrahmen".into(),
        ..Einstellungen::default()
    }
}

struct Test {
    z: Zustand,
    ms: u64,
}

impl Test {
    fn neu(auswahlen: Vec<Auswahl>) -> Self {
        let jetzt = Zeit { ms: 0, uhr: uhr() };
        let z = Zustand::neu(einstellungen(), auswahlen, jetzt);
        Self { z, ms: 0 }
    }

    fn los(&mut self, befehl: Befehl) -> Vec<Auftrag> {
        self.ms += 1000;
        let uhr = uhr() + Duration::milliseconds(self.ms as i64);
        anwenden(&mut self.z, befehl, Zeit { ms: self.ms, uhr })
    }

    fn waehlen(&mut self, ordner: &[&str]) -> Vec<Auftrag> {
        let auftraege = self.gewaehlt(ordner);
        self.klaeren(auftraege)
    }

    /// Gewählt, aber am Datenträger hat noch niemand nachgesehen.
    fn gewaehlt(&mut self, ordner: &[&str]) -> Vec<Auftrag> {
        let pfade = ordner.iter().map(PathBuf::from).collect();
        self.los(Befehl::OrdnerHinzufuegen(pfade))
    }

    /// Sieht nach wie der Arbeiter. Fotos sind hier alle Pfade, die auf `.jpg` enden.
    fn klaeren(&mut self, auftraege: Vec<Auftrag>) -> Vec<Auftrag> {
        let mut rest = Vec::new();
        for auftrag in auftraege {
            let Auftrag::OrdnerKlaeren(pfade) = auftrag else {
                rest.push(auftrag);
                continue;
            };
            let ordner = |pfad: PathBuf| {
                let text = pfad.to_str().unwrap();
                let foto = text.to_lowercase().ends_with(".jpg");
                let ordner = text.rsplit_once('\\').filter(|_| foto);
                (pfad.clone(), ordner.map_or(pfad.clone(), |(o, _)| o.into()))
            };
            let geklaert = pfade.into_iter().map(ordner).collect();
            rest.extend(self.los(Befehl::Gemeldet(Meldung::OrdnerGeklaert(geklaert))));
        }
        rest
    }

    fn gelesen(&mut self, ordner: &str, anzahl: i64, fuer: Option<&AuswahlId>) -> Vec<Auftrag> {
        self.los(Befehl::Gemeldet(Meldung::OrdnerGelesen {
            ordner: ordner.into(),
            fotos: fotos(ordner, anzahl),
            neu_fuer: fuer.cloned(),
        }))
    }

    fn fehlt(&mut self, ordner: &str) {
        self.los(Befehl::Gemeldet(Meldung::OrdnerNichtErreichbar {
            ordner: ordner.into(),
            fehlt: true,
            grund: "nicht da".into(),
        }));
    }

    /// Ein Entwurf mit diesen Ordnern, alle gelesen.
    fn vorbereiten(&mut self, name: &str, ordner: &[&str]) -> AuswahlId {
        self.los(Befehl::NeueAuswahl);
        self.los(Befehl::NameSetzen(name.into()));
        let id = self.id();
        self.waehlen(ordner);
        for o in ordner {
            self.gelesen(o, 3, Some(&id));
        }
        id
    }

    fn id(&self) -> AuswahlId {
        self.z.aktiv().unwrap().id.clone()
    }

    fn ordner(&self) -> Vec<&str> {
        let a = self.z.aktiv().unwrap();
        a.ordner.iter().map(|o| o.pfad.as_str()).collect()
    }

    /// Nur was gesichert ist, übersteht das Beenden.
    fn neustart(&self) -> Self {
        let text = serde_json::to_string(&self.z.auswahlen).unwrap();
        Self::neu(serde_json::from_str(&text).unwrap())
    }
}

fn hinweise(auftraege: &[Auftrag]) -> Vec<&Hinweis> {
    let hinweise = auftraege.iter().filter_map(|a| match a {
        Auftrag::Hinweis(h) => Some(h),
        _ => None,
    });
    hinweise.collect()
}

fn pausiert(name: &str) -> Hinweis {
    Hinweis::Pausiert(name.into())
}

#[test]
fn haus_macht_aus_dem_entwurf_eine_auswahl() {
    let mut t = Test::neu(Vec::new());
    let id = t.vorbereiten("Oma", &["D:\\A", "D:\\B"]);
    t.los(Befehl::RahmenSetzen(Rahmen::neu("Flur", 1024, 768)));
    let auftraege = t.los(Befehl::Startseite);
    assert_eq!(t.z.ansicht, Ansicht::Start);
    assert!(t.z.entwurf.is_none());
    assert_eq!(t.z.auswahlen.len(), 1);
    let a = &t.z.auswahlen[0];
    assert_eq!((a.name.as_str(), a.rahmen.name.as_str()), ("Oma", "Flur"));
    assert_eq!(a.ordner.len(), 2);
    assert!(auftraege.contains(&Auftrag::StandSofortSichern(id.clone())));
    assert_eq!(hinweise(&auftraege), [&pausiert("Oma")]);

    // Die nächste beginnt leer, und ohne Ordner verschwindet sie.
    t.los(Befehl::NeueAuswahl);
    assert!(t.ordner().is_empty());
    let auftraege = t.los(Befehl::Startseite);
    assert!(hinweise(&auftraege).is_empty());
    assert!(t.z.entwurf.is_none());
    assert_eq!(t.z.auswahlen.len(), 1);

    t.los(Befehl::Weitermachen(id));
    assert_eq!(t.z.ansicht, Ansicht::Aussuchen);
    assert_eq!(t.z.aktuell(), Some(&fotos("D:\\A", 3)[2].id));
}

/// „Weitermachen“ beginnt beim ersten Foto, egal welcher Ordner nach dem Neustart zuerst da ist.
#[test]
fn vorbereitete_auswahl_beginnt_nach_dem_neustart_beim_ersten_foto() {
    let erstes = fotos("D:\\A", 3)[2].id.clone();
    for reihe in [["D:\\A", "D:\\B"], ["D:\\B", "D:\\A"]] {
        for vorher in 0..=2 {
            let mut t = Test::neu(Vec::new());
            let id = t.vorbereiten("Oma", &["D:\\A", "D:\\B"]);
            t.los(Befehl::Startseite);
            let mut t = t.neustart();
            for (nr, ordner) in reihe.into_iter().enumerate() {
                if nr == vorher {
                    t.los(Befehl::Weitermachen(id.clone()));
                }
                t.gelesen(ordner, 3, None);
            }
            if vorher == 2 {
                t.los(Befehl::Weitermachen(id));
            }
            assert_eq!(t.z.aktuell(), Some(&erstes), "{reihe:?} {vorher}");
        }
    }
}

/// Die Aufnahmezeiten kommen erst nach und nach. Beim ersten Foto beginnt es trotzdem. Wer schon
/// ausgesucht hat, bleibt dagegen, wo er war.
#[test]
fn erstes_foto_gilt_erst_beim_weitermachen() {
    let mut t = Test::neu(Vec::new());
    let id = t.vorbereiten("Oma", &["D:\\A"]);
    t.los(Befehl::Startseite);
    let mut anders = fotos("D:\\A", 3)[0].clone();
    anders.zeit -= Duration::days(100);
    let erstes = anders.id.clone();
    t.los(Befehl::Gemeldet(Meldung::FotoAusgewertet(anders)));
    t.los(Befehl::Weitermachen(id.clone()));
    assert_eq!(t.z.aktuell(), Some(&erstes));

    let anderes = fotos("D:\\A", 3)[1].id.clone();
    t.los(Befehl::FotoZeigen(anderes.clone()));
    t.los(Befehl::Startseite);
    t.los(Befehl::Weitermachen(id));
    assert_eq!(t.z.aktuell(), Some(&anderes));
}

/// Ist kein Ordner angehakt, gibt es nichts auszusuchen, genau wie bei „Aussuchen starten“.
#[test]
fn weitermachen_ohne_fotos_fuehrt_zu_den_ordnern() {
    let mut t = Test::neu(Vec::new());
    let id = t.vorbereiten("Oma", &["D:\\A"]);
    t.los(Befehl::OrdnerUmschalten("D:\\A".into()));
    t.los(Befehl::Startseite);
    let auftraege = t.los(Befehl::Weitermachen(id));
    assert_eq!(hinweise(&auftraege), [&Hinweis::KeineFotos]);
    assert_eq!(t.z.ansicht, Ansicht::Ordner);
    t.los(Befehl::OrdnerUmschalten("D:\\A".into()));
    t.los(Befehl::Starten);
    assert_eq!(t.z.ansicht, Ansicht::Aussuchen);
    assert_eq!(t.z.auswahlen.len(), 1);
}

#[test]
fn auch_andere_wege_behalten_den_entwurf() {
    for andere_karte in [true, false] {
        let mut t = Test::neu(Vec::new());
        let erste = t.vorbereiten("Erste", &["D:\\A"]);
        t.los(Befehl::Startseite);
        let zweite = t.vorbereiten("Zweite", &["D:\\B"]);
        let auftraege = t.los(if andere_karte {
            Befehl::Weitermachen(erste.clone())
        } else {
            Befehl::NeueAuswahl
        });
        assert_eq!(hinweise(&auftraege), [&pausiert("Zweite")]);
        assert!(auftraege.contains(&Auftrag::StandSofortSichern(zweite.clone())));
        let ids = t.z.auswahlen.iter().map(|a| &a.id);
        assert!(ids.eq([&zweite, &erste]));
        assert_eq!(t.z.offen == Some(erste), andere_karte);
        assert_eq!(t.z.entwurf.is_none(), andere_karte);
    }
}

/// Wer gleich nach dem Hinzufügen geht, verliert den Ordner nicht, auch nicht beim Beenden.
#[test]
fn noch_nicht_gelesene_ordner_gehen_mit() {
    let mut t = Test::neu(Vec::new());
    t.los(Befehl::NeueAuswahl);
    let id = t.id();
    t.waehlen(&["D:\\A", "D:\\B", "D:\\C\\bild.JPG"]);
    t.gelesen("D:\\B", 3, Some(&id));
    t.los(Befehl::Startseite);
    let alle = ["D:\\A", "D:\\B", "D:\\C"];
    assert_eq!(t.ordner(), alle);
    let mut nach_neustart = t.neustart();
    nach_neustart.los(Befehl::Weitermachen(id.clone()));
    assert_eq!(nach_neustart.ordner(), alle);

    // Kommt er danach an, ist er kein zweites Mal dabei, und niemand redet dazwischen.
    t.gelesen("D:\\A", 3, None);
    let auftraege = t.gelesen("D:\\A", 3, Some(&id));
    assert!(hinweise(&auftraege).is_empty());
    t.fehlt("D:\\C");
    assert_eq!(t.ordner(), alle);
    t.los(Befehl::Weitermachen(id.clone()));
    assert_eq!(t.z.aktuell(), Some(&fotos("D:\\A", 3)[2].id));
    // Alles ist angekommen: Noch einmal gewählt gilt wieder das Übliche.
    t.waehlen(&["D:\\A"]);
    let auftraege = t.gelesen("D:\\A", 3, Some(&id));
    let schon_da = Hinweis::OrdnerSchonDa("A".into());
    assert_eq!(hinweise(&auftraege), [&schon_da]);
}

#[test]
fn name_ist_nie_leer_und_hoechstens_80_zeichen_lang() {
    let lang = "ä".repeat(100);
    let gekuerzt = "ä".repeat(80);
    let mut t = Test::neu(Vec::new());
    let id = t.vorbereiten("  Oma ", &["D:\\A"]);
    assert_eq!(t.z.aktiv().unwrap().name, "Oma");
    // im Entwurf, danach in der laufenden Auswahl
    for _ in 0..2 {
        for leer in ["", "   "] {
            t.los(Befehl::NameSetzen(leer.into()));
            assert_eq!(t.z.aktiv().unwrap().name, "Oma");
        }
        t.los(Befehl::NameSetzen(lang.clone()));
        assert_eq!(t.z.aktiv().unwrap().name, gekuerzt);
        t.los(Befehl::NameSetzen("Oma".into()));
        let auftraege = t.los(Befehl::Startseite);
        assert_eq!(hinweise(&auftraege), [&pausiert("Oma")]);
    }
    assert!(t.los(Befehl::Umbenennen(id.clone(), " ".into())).is_empty());
    t.los(Befehl::Umbenennen(id, lang.clone()));
    assert_eq!(t.z.auswahlen[0].name, gekuerzt);

    // Ein früherer Stand kann leere und zu lange Namen enthalten.
    for (name, soll) in [("", "Neue Auswahl"), (&lang, &gekuerzt), ("Oma", "Oma")] {
        let mut a = t.z.auswahlen[0].clone();
        a.name = name.into();
        a.begrenzen();
        assert_eq!(a.name, soll);
    }
}

#[test]
fn ordner_stehen_in_der_reihenfolge_der_wahl() {
    let namen = ["D:\\A", "D:\\B", "D:\\C"];
    let mut t = Test::neu(Vec::new());
    for reihe in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        t.los(Befehl::NeueAuswahl);
        let id = t.id();
        t.waehlen(&["D:\\Z"]);
        t.gelesen("D:\\Z", 1, Some(&id));
        // Der schon vorhandene behält seinen Platz.
        t.waehlen(&[namen[0], namen[1], "D:\\Z", namen[2]]);
        t.gelesen("D:\\Z", 1, Some(&id));
        for nr in reihe {
            t.gelesen(namen[nr], 1, Some(&id));
        }
        assert_eq!(
            t.ordner(),
            ["D:\\Z", "D:\\A", "D:\\B", "D:\\C"],
            "{reihe:?}"
        );
        // Entfernt und neu gewählt kommt er ans Ende.
        t.los(Befehl::OrdnerEntfernen("D:\\A".into()));
        t.waehlen(&["D:\\A"]);
        t.gelesen("D:\\A", 1, Some(&id));
        assert_eq!(
            t.ordner(),
            ["D:\\Z", "D:\\B", "D:\\C", "D:\\A"],
            "{reihe:?}"
        );
        t.los(Befehl::Startseite);
    }
}

/// Fehlt einer oder ist er leer, stimmt die Reihenfolge der übrigen trotzdem. Bei einem Foto zählt
/// sein Ordner.
#[test]
fn reihenfolge_stimmt_auch_mit_fehlenden_und_leeren_ordnern() {
    let mut t = Test::neu(Vec::new());
    t.los(Befehl::NeueAuswahl);
    let id = t.id();
    t.waehlen(&["D:\\fehlt", "D:\\A\\bild.jpg", "D:\\leer", "D:\\B"]);
    // Während die ersten noch gelesen werden, kommt einer dazu.
    t.waehlen(&["D:\\C"]);
    t.gelesen("D:\\C", 1, Some(&id));
    t.gelesen("D:\\B", 1, Some(&id));
    t.fehlt("D:\\fehlt");
    t.gelesen("D:\\leer", 0, Some(&id));
    t.gelesen("D:\\A", 1, Some(&id));
    assert_eq!(t.ordner(), ["D:\\A", "D:\\B", "D:\\C"]);
}

/// Welcher Ordner gemeint ist, sagt der Arbeiter. Es zählt genau das, vor und nach dem Haus.
#[test]
fn ein_foto_meint_seinen_ordner_mit_jedem_trenner() {
    for (foto, ordner) in [
        (r"D:\foto.jpg", r"D:\"),
        (r"D:\C\foto.JPG", r"D:\C"),
        ("D:/C/foto.jpg", "D:/C"),
        (r"D:\C/D\foto.jpg", r"D:\C/D"),
        (r"\\nas\fotos\foto.jpg", r"\\nas\fotos\"),
        (r"\\nas\fotos\Rom\foto.jpg", r"\\nas\fotos\Rom"),
        (r"D:\Rom.2024\Bilder", r"D:\Rom.2024\Bilder"),
        (r"D:\C\.jpg", r"D:\C\.jpg"),
    ] {
        for vorher in [true, false] {
            let mut t = Test::neu(Vec::new());
            t.los(Befehl::NeueAuswahl);
            t.gewaehlt(&[foto]);
            let geklaert = vec![(PathBuf::from(foto), PathBuf::from(ordner))];
            let geklaert = Befehl::Gemeldet(Meldung::OrdnerGeklaert(geklaert));
            if vorher {
                t.los(geklaert);
                t.los(Befehl::Startseite);
            } else {
                t.los(Befehl::Startseite);
                t.los(geklaert);
            }
            assert_eq!(t.z.auswahlen[0].ordner[0].pfad, ordner, "{foto}");
        }
    }
}

#[test]
fn geschwister_werden_mit_jedem_trenner_erkannt() {
    let mut t = Test::neu(Vec::new());
    t.los(Befehl::NeueAuswahl);
    let auftraege = t.waehlen(&[r"D:\A\1.jpg", r"D:\A\2.jpg", r"D:\B\1.jpg"]);
    let gelesen: Vec<_> = auftraege
        .iter()
        .filter_map(|a| match a {
            Auftrag::OrdnerLesen { pfad, .. } => pfad.to_str(),
            _ => None,
        })
        .collect();
    assert_eq!(gelesen, [r"D:\A", r"D:\B"]);
}
