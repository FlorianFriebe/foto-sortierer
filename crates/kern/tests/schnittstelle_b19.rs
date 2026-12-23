//! Schnittstellen-Tests für B19: Rückgängig auf der Startseite, fehlende Ordner,
//! sofortiges Sichern bei Pause und Vorlage aus einer bestimmten Auswahl.
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use chrono::{Duration, NaiveDate, NaiveDateTime};
use kern::anwenden;
use kern::auswahl::*;
use kern::befehl::{Auftrag, Befehl, Hinweis, Meldung};
use kern::einstellungen::Einstellungen;
use kern::zustand::{Ansicht, FotoInfo, OrdnerFehler, Zeit, Zustand};

fn uhr() -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 12, 22)
        .unwrap()
        .and_hms_opt(20, 0, 0)
        .unwrap()
}

struct Test {
    z: Zustand,
    ms: u64,
}

impl Test {
    fn neu() -> Self {
        Self {
            z: Zustand::neu(
                Einstellungen::default(),
                Vec::new(),
                Zeit { ms: 0, uhr: uhr() },
            ),
            ms: 0,
        }
    }

    fn los(&mut self, befehl: Befehl) -> Vec<Auftrag> {
        self.ms += 1000;
        let jetzt = Zeit {
            ms: self.ms,
            uhr: uhr() + Duration::milliseconds(self.ms as i64),
        };
        anwenden(&mut self.z, befehl, jetzt)
    }

    fn auswahl_anlegen(&mut self, name: &str, ordner: &str, anzahl: u32) -> AuswahlId {
        self.los(Befehl::NeueAuswahl);
        self.los(Befehl::NameSetzen(name.into()));
        let neu_fuer = self.z.aktiv().map(|a| a.id.clone());
        self.los(Befehl::Gemeldet(Meldung::OrdnerGelesen {
            ordner: ordner.into(),
            fotos: fotos(ordner, anzahl),
            neu_fuer,
        }));
        self.los(Befehl::Starten);
        let id = self.z.aktiv().unwrap().id.clone();
        self.los(Befehl::Startseite);
        id
    }
}

fn foto_info(ordner: &str, relativ: &str, nr: u32) -> FotoInfo {
    let pfad = format!("{ordner}\\{relativ}");
    let dateiname = relativ.rsplit('\\').next().unwrap_or(relativ);
    let name = dateiname.strip_suffix(".jpg").unwrap_or(dateiname);
    FotoInfo {
        id: FotoId::neu(&pfad, 1000 + u64::from(nr), 1_700_000_000 + i64::from(nr)),
        pfad: PathBuf::from(&pfad),
        name: name.to_owned(),
        breite: 3000,
        hoehe: 2000,
        zeit: uhr() - Duration::days(300 - i64::from(nr)),
        aufnahme_bekannt: true,
        aehnlich: None,
        verwackelt: false,
        vorschlag: None,
    }
}

fn fotos(ordner: &str, anzahl: u32) -> Vec<FotoInfo> {
    (0..anzahl)
        .map(|nr| {
            let rel = if nr == 2 {
                format!("Tag2\\IMG_{nr}.jpg")
            } else {
                format!("IMG_{nr}.jpg")
            };
            foto_info(ordner, &rel, nr)
        })
        .collect()
}

fn hinweise(auftraege: &[Auftrag]) -> Vec<&Hinweis> {
    auftraege
        .iter()
        .filter_map(|a| match a {
            Auftrag::Hinweis(h) => Some(h),
            _ => None,
        })
        .collect()
}

#[test]
fn start_umbenennen_und_rueckgaengig() {
    let mut t = Test::neu();
    let id = t.auswahl_anlegen("Wohnzimmer", "D:\\Fotos\\Meer", 4);

    // Leerer oder gleicher Name tut nichts
    assert!(
        t.los(Befehl::Umbenennen(id.clone(), "   ".into()))
            .is_empty()
    );
    assert!(
        t.los(Befehl::Umbenennen(id.clone(), "Wohnzimmer".into()))
            .is_empty()
    );
    assert!(t.z.start_verlauf.is_empty());

    let auftraege = t.los(Befehl::Umbenennen(id.clone(), "Flur".into()));
    assert_eq!(t.z.auswahlen[0].name, "Flur");
    assert!(auftraege.contains(&Auftrag::StandSichern(id.clone())));
    assert_eq!(hinweise(&auftraege), [&Hinweis::Umbenannt("Flur".into())]);

    let auftraege = t.los(Befehl::Rueckgaengig);
    assert_eq!(t.z.auswahlen[0].name, "Wohnzimmer");
    assert!(auftraege.contains(&Auftrag::StandSichern(id)));

    let leer = t.los(Befehl::Rueckgaengig);
    assert_eq!(hinweise(&leer), [&Hinweis::NichtsRueckgaengig]);
}

#[test]
fn start_entfernen_und_rueckgaengig_bewahrt_position_und_offen() {
    let mut t = Test::neu();
    let c = t.auswahl_anlegen("Küche", "D:\\Fotos\\Kueche", 2);
    let b = t.auswahl_anlegen("Flur", "D:\\Fotos\\Flur", 2);
    let a = t.auswahl_anlegen("Wohnzimmer", "D:\\Fotos\\Meer", 2);
    // Reihenfolge: [a, b, c], offen = Some(a)
    let reihenfolge =
        |t: &Test| -> Vec<AuswahlId> { t.z.auswahlen.iter().map(|x| x.id.clone()).collect() };
    assert_eq!(reihenfolge(&t), [a.clone(), b.clone(), c.clone()]);
    assert_eq!(t.z.offen, Some(a.clone()));

    // Erst die mittlere entfernen, dann die aktive umbenennen und entfernen
    let auf = t.los(Befehl::AuswahlEntfernen(b.clone()));
    assert!(auf.contains(&Auftrag::StandAblegen(b.clone())));
    assert_eq!(hinweise(&auf), [&Hinweis::AuswahlEntfernt("Flur".into())]);
    assert_eq!(reihenfolge(&t), [a.clone(), c.clone()]);
    assert_eq!(t.z.offen, Some(a.clone()));

    t.los(Befehl::Umbenennen(a.clone(), "Sofa".into()));
    let auf = t.los(Befehl::AuswahlEntfernen(a.clone()));
    assert!(auf.contains(&Auftrag::StandAblegen(a.clone())));
    assert_eq!(t.z.offen, None);
    assert_eq!(reihenfolge(&t), std::slice::from_ref(&c));

    // Rückgängig 1: aktive Auswahl kommt an Stelle 0 mit `offen` zurück
    let auf = t.los(Befehl::Rueckgaengig);
    assert!(auf.contains(&Auftrag::StandSichern(a.clone())));
    assert_eq!(hinweise(&auf), [&Hinweis::WiederDa(1)]);
    assert_eq!(reihenfolge(&t), [a.clone(), c.clone()]);
    assert_eq!(t.z.offen, Some(a.clone()));
    assert_eq!(t.z.auswahlen[0].name, "Sofa");

    // Rückgängig 2: Umbenennen zurück
    t.los(Befehl::Rueckgaengig);
    assert_eq!(t.z.auswahlen[0].name, "Wohnzimmer");

    // Rückgängig 3: mittlere Auswahl kommt an Stelle 1 zurück
    let auf = t.los(Befehl::Rueckgaengig);
    assert!(auf.contains(&Auftrag::StandSichern(b.clone())));
    assert_eq!(reihenfolge(&t), [a.clone(), b, c]);
    assert_eq!(t.z.offen, Some(a));
}

#[test]
fn rueckgaengig_in_aussuchen_und_ansehen_nutzt_weiterhin_den_auswahlverlauf() {
    let mut t = Test::neu();
    let id = t.auswahl_anlegen("Wohnzimmer", "D:\\Fotos\\Meer", 4);
    t.los(Befehl::Umbenennen(id.clone(), "Neu".into()));
    assert_eq!(t.z.start_verlauf.len(), 1);

    t.los(Befehl::Weitermachen(id.clone()));
    assert_eq!(t.z.ansicht, Ansicht::Aussuchen);
    let auf = t.los(Befehl::Rueckgaengig);
    assert_eq!(hinweise(&auf), [&Hinweis::NichtsRueckgaengig]);
    assert_eq!(t.z.auswahlen[0].name, "Neu");
    assert_eq!(t.z.start_verlauf.len(), 1);

    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.los(Befehl::AnsichtOeffnen(Ansicht::Ansehen));
    let auf = t.los(Befehl::Rueckgaengig);
    assert_eq!(hinweise(&auf), [&Hinweis::NichtsRueckgaengig]);
    assert_eq!(t.z.auswahlen[0].name, "Neu");
}

#[test]
fn unerreichbarer_ordner_merkt_fehler_und_verschwindet_nach_lesen() {
    let mut t = Test::neu();
    let pfad = "D:\\Fotos\\Abgesteckt";

    // Auf der Startseite: fehlender Ordner wird gemerkt, ohne Fehler-Toast
    let auf = t.los(Befehl::Gemeldet(Meldung::OrdnerNichtErreichbar {
        ordner: pfad.into(),
        fehlt: true,
        grund: format!("Der Ordner {pfad} ist nicht da."),
    }));
    assert!(hinweise(&auf).is_empty());
    assert_eq!(
        t.z.nicht_erreichbar.get(pfad),
        Some(&OrdnerFehler {
            fehlt: true,
            grund: format!("Der Ordner {pfad} ist nicht da."),
        })
    );

    // Anderer Fehler (z. B. kein Zugriff) wird auch auf der Startseite gemeldet
    let gesperrt = "D:\\Fotos\\Gesperrt";
    let auf = t.los(Befehl::Gemeldet(Meldung::OrdnerNichtErreichbar {
        ordner: gesperrt.into(),
        fehlt: false,
        grund: format!("{gesperrt}: Zugriff verweigert"),
    }));
    assert_eq!(
        hinweise(&auf),
        [&Hinweis::Fehler(format!("{gesperrt}: Zugriff verweigert"))]
    );
    assert_eq!(
        t.z.nicht_erreichbar.get(gesperrt).map(|f| f.fehlt),
        Some(false)
    );

    // Sobald der Ordner wieder gelesen wird, verschwindet das Merkmal
    t.los(Befehl::Gemeldet(Meldung::OrdnerGelesen {
        ordner: pfad.into(),
        fotos: fotos(pfad, 2),
        neu_fuer: None,
    }));
    assert!(!t.z.nicht_erreichbar.contains_key(pfad));
    assert!(t.z.nicht_erreichbar.contains_key(gesperrt));
}

#[test]
fn ordner_ersetzen_behaelt_entscheidungen_bearbeitung_aktuell_und_verlauf() {
    let mut t = Test::neu();
    let alt = "D:\\Fotos\\Urlaub";
    let zweiter = "D:\\Fotos\\Berge";
    t.los(Befehl::NeueAuswahl);
    let id = t.z.aktiv().unwrap().id.clone();
    t.los(Befehl::Gemeldet(Meldung::OrdnerGelesen {
        ordner: alt.into(),
        fotos: fotos(alt, 4),
        neu_fuer: Some(id.clone()),
    }));
    t.los(Befehl::Gemeldet(Meldung::OrdnerGelesen {
        ordner: zweiter.into(),
        fotos: fotos(zweiter, 2),
        neu_fuer: Some(id.clone()),
    }));
    t.los(Befehl::OrtSetzen {
        ordner: alt.into(),
        ort: "Ostsee".into(),
    });
    t.los(Befehl::Starten);

    // Foto 0 bearbeiten und mit Ja entscheiden, Foto 1 mit Nein, aktuell landet bei Foto 2 (Tag2)
    t.los(Befehl::Drehen(1));
    t.los(Befehl::ZoomSetzen(2.5));
    t.los(Befehl::NotizSetzen("Am Strand".into()));
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.los(Befehl::Entscheiden(Entscheidung::Nein));
    let aktuell_alt = t.z.aktuell().unwrap().clone();
    t.los(Befehl::Startseite);

    // Ordner ist weg -> nicht erreichbar
    t.z.bestand.remove(alt);
    t.los(Befehl::Gemeldet(Meldung::OrdnerNichtErreichbar {
        ordner: alt.into(),
        fehlt: true,
        grund: format!("Der Ordner {alt} ist nicht da."),
    }));

    // Dialog-Auftrag nur für vorhandene Auswahl und Ordner
    let auf = t.los(Befehl::OrdnerErsetzenSuchen {
        auswahl: id.clone(),
        alt: alt.into(),
    });
    assert_eq!(
        auf,
        [Auftrag::OrdnerErsetzenSuchen {
            auswahl: id.clone(),
            alt: alt.into(),
        }]
    );

    // Ordner wurde umbenannt und verschoben
    let neu = "E:\\Archiv\\2026\\Sommer";
    let auf = t.los(Befehl::OrdnerErsetzen {
        auswahl: id.clone(),
        alt: alt.into(),
        neu: PathBuf::from(neu),
    });
    assert_eq!(
        auf,
        [Auftrag::OrdnerErsetzenLesen {
            pfad: PathBuf::from(neu),
            auswahl: id.clone(),
            alt: alt.into(),
        }]
    );

    let neue_fotos = fotos(neu, 4);
    let auf = t.los(Befehl::Gemeldet(Meldung::OrdnerFuerErsatzGelesen {
        auswahl: id.clone(),
        alt: alt.into(),
        ordner: neu.into(),
        fotos: neue_fotos.clone(),
    }));
    assert!(auf.contains(&Auftrag::StandSichern(id.clone())));
    assert!(auf.contains(&Auftrag::Auswerten(neu.into())));
    assert_eq!(
        hinweise(&auf),
        [&Hinweis::OrdnerErsetzt {
            name: "Sommer".into(),
            fotos: 4,
            fehlend: 0,
        }]
    );

    let a = &t.z.auswahlen[0];
    assert_eq!(a.ordner[0].pfad, neu);
    assert_eq!(a.ordner[0].ort, "Ostsee", "Ort des Ordners bleibt");
    assert_eq!(a.ordner[1].pfad, zweiter);
    assert_eq!(a.entscheidung(&neue_fotos[0].id), Some(Entscheidung::Ja));
    assert_eq!(a.entscheidung(&neue_fotos[1].id), Some(Entscheidung::Nein));
    let b = a.fotos[&neue_fotos[0].id].bearbeitung.as_ref().unwrap();
    assert_eq!(b.drehung, 1);
    assert_eq!(b.zoom, 2.5);
    assert_eq!(b.notiz, "Am Strand");
    assert_ne!(a.aktuell.as_ref(), Some(&aktuell_alt));
    assert_eq!(a.aktuell.as_ref(), Some(&neue_fotos[2].id));

    // Weitermachen landet beim selben Foto, und Rückgängig holt Foto 1 zurück
    t.los(Befehl::Weitermachen(id));
    assert_eq!(t.z.aktuell(), Some(&neue_fotos[2].id));
    t.los(Befehl::Rueckgaengig);
    assert_eq!(t.z.aktuell(), Some(&neue_fotos[1].id));
    assert_eq!(t.z.aktiv().unwrap().entscheidung(&neue_fotos[1].id), None);
}

#[test]
fn ordner_ersetzen_ohne_passendes_foto_lehnt_ab_und_verliert_nichts() {
    let mut t = Test::neu();
    let alt = "D:\\Fotos\\Urlaub";
    let id = t.auswahl_anlegen("Urlaub", alt, 3);
    t.los(Befehl::Weitermachen(id.clone()));
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.los(Befehl::Startseite);
    t.z.bestand.remove(alt);
    t.los(Befehl::Gemeldet(Meldung::OrdnerNichtErreichbar {
        ordner: alt.into(),
        fehlt: true,
        grund: "nicht da".into(),
    }));
    let vorher = t.z.auswahlen[0].clone();

    // Anderer Ordner mit ganz anderen Fotos
    let falsch = "E:\\GanzWoanders";
    let andere_fotos = vec![foto_info(falsch, "ANDERS_99.jpg", 99)];
    let auf = t.los(Befehl::Gemeldet(Meldung::OrdnerFuerErsatzGelesen {
        auswahl: id.clone(),
        alt: alt.into(),
        ordner: falsch.into(),
        fotos: andere_fotos,
    }));
    assert_eq!(
        hinweise(&auf),
        [&Hinweis::OrdnerPasstNicht("GanzWoanders".into())]
    );
    assert_eq!(t.z.auswahlen[0], vorher);
    assert!(t.z.nicht_erreichbar.contains_key(alt));
    assert!(!t.z.bestand.contains_key(falsch));

    // Leerer Ordner wird ebenfalls abgelehnt
    let auf = t.los(Befehl::Gemeldet(Meldung::OrdnerFuerErsatzGelesen {
        auswahl: id,
        alt: alt.into(),
        ordner: "E:\\Leer".into(),
        fotos: Vec::new(),
    }));
    assert_eq!(hinweise(&auf), [&Hinweis::OrdnerOhneFotos("Leer".into())]);
    assert_eq!(t.z.auswahlen[0], vorher);
}

#[test]
fn pause_fordert_sofortiges_sichern_an() {
    let mut t = Test::neu();
    let id = t.auswahl_anlegen("Wohnzimmer", "D:\\Fotos\\Meer", 3);
    t.los(Befehl::Weitermachen(id.clone()));
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    let auf = t.los(Befehl::Startseite);
    assert!(auf.contains(&Auftrag::StandSichern(id.clone())));
    assert!(auf.contains(&Auftrag::StandSofortSichern(id)));
}

#[test]
fn vorlage_merken_fuer_bestimmte_auswahl_auch_ohne_aktive() {
    let mut t = Test::neu();
    let eins = t.auswahl_anlegen("Wohnzimmer", "D:\\Fotos\\Meer", 2);
    t.los(Befehl::Weitermachen(eins.clone()));
    t.los(Befehl::RahmenSetzen(Rahmen::neu("4K", 3840, 2160)));
    t.los(Befehl::Startseite);

    let zwei = t.auswahl_anlegen("Oma", "D:\\Fotos\\Oma", 2);
    t.los(Befehl::Weitermachen(zwei.clone()));
    t.los(Befehl::RahmenSetzen(Rahmen::neu("8 Zoll", 1024, 768)));
    t.los(Befehl::Startseite);

    // Ohne aktive Auswahl eine bestimmte Auswahl als Vorlage merken
    t.z.offen = None;
    let auf = t.los(Befehl::VorlageMerken(Some(eins.clone()), "Groß".into()));
    assert!(auf.contains(&Auftrag::EinstellungenSichern));
    assert_eq!(hinweise(&auf), [&Hinweis::Gemerkt("Groß".into())]);
    assert_eq!(t.z.einstellungen.vorlagen[0].vorgaben.rahmen.breite, 3840);

    // Mit aktiver Auswahl `eins` lässt sich trotzdem `zwei` merken, und `None` nimmt `eins`
    t.z.offen = Some(eins);
    t.los(Befehl::VorlageMerken(Some(zwei), "Omas Rahmen".into()));
    t.los(Befehl::VorlageMerken(None, "Aktive".into()));
    assert_eq!(t.z.einstellungen.vorlagen[1].vorgaben.rahmen.breite, 1024);
    assert_eq!(t.z.einstellungen.vorlagen[2].vorgaben.rahmen.breite, 3840);
}

#[test]
fn befund_1_ersetzen_ueberschreibt_keine_entscheidung_und_erkennt_schreibweisen_und_ueberlappung() {
    // 1a: Vorhandene Entscheidung (Nein) darf bei Überlappung (Ober-/Unterordner) nie durch
    // umgezogenes Ja überschrieben werden, auch nicht im Verlauf.
    let mut t = Test::neu();
    let alt = "D:\\Alt";
    let kind = "E:\\Archiv\\Unter";
    let mut alt_fotos = vec![
        foto_info(alt, "root.jpg", 1),
        foto_info(alt, "Unter\\gleich.jpg", 2),
    ];
    let kind_foto = foto_info(kind, "gleich.jpg", 2);
    t.los(Befehl::NeueAuswahl);
    let id = t.z.aktiv().unwrap().id.clone();
    t.los(Befehl::Gemeldet(Meldung::OrdnerGelesen {
        ordner: alt.into(),
        fotos: alt_fotos.clone(),
        neu_fuer: Some(id.clone()),
    }));
    t.los(Befehl::Gemeldet(Meldung::OrdnerGelesen {
        ordner: kind.into(),
        fotos: vec![kind_foto.clone()],
        neu_fuer: Some(id.clone()),
    }));
    t.los(Befehl::Starten);

    // Beide Fotos aus `alt` auf Ja, das Foto in `kind` auf Nein
    t.los(Befehl::FotoZeigen(alt_fotos[0].id.clone()));
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.los(Befehl::FotoZeigen(alt_fotos[1].id.clone()));
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.los(Befehl::FotoZeigen(kind_foto.id.clone()));
    t.los(Befehl::Entscheiden(Entscheidung::Nein));
    t.los(Befehl::Startseite);

    // 1b: Denselben Ordner in anderer Schreibweise als schon vorhanden erkennen (auch über Befehl)
    let auf_befehl = t.los(Befehl::OrdnerErsetzen {
        auswahl: id.clone(),
        alt: alt.into(),
        neu: PathBuf::from("e:/archiv/unter/"),
    });
    assert_eq!(
        hinweise(&auf_befehl),
        [&Hinweis::OrdnerSchonDa("unter".into())]
    );
    let auf = t.los(Befehl::Gemeldet(Meldung::OrdnerFuerErsatzGelesen {
        auswahl: id.clone(),
        alt: alt.into(),
        ordner: "E:\\ARCHIV\\UNTER\\".into(),
        fotos: vec![kind_foto.clone()],
    }));
    assert_eq!(hinweise(&auf), [&Hinweis::OrdnerSchonDa("UNTER".into())]);

    // 1c: Oberordner `E:\Archiv` enthält sowohl `root.jpg` als auch `Unter\gleich.jpg`.
    // `root.jpg` zieht um, `E:\Archiv\Unter\gleich.jpg` behält sein Nein und erscheint nicht doppelt!
    let ober = "E:\\Archiv";
    let ober_fotos = vec![
        foto_info(ober, "root.jpg", 1),
        foto_info(ober, "Unter\\gleich.jpg", 2),
    ];
    t.los(Befehl::Gemeldet(Meldung::OrdnerFuerErsatzGelesen {
        auswahl: id.clone(),
        alt: alt.into(),
        ordner: ober.into(),
        fotos: ober_fotos.clone(),
    }));
    let a = t.z.auswahlen.iter().find(|a| a.id == id).unwrap();
    assert_eq!(a.entscheidung(&ober_fotos[0].id), Some(Entscheidung::Ja));
    assert_eq!(
        a.entscheidung(&kind_foto.id),
        Some(Entscheidung::Nein),
        "vorhandenes Nein darf nie überschrieben werden"
    );
    // Keine doppelten Fotos in z.fotos(a)
    let alle = t.z.fotos(a);
    assert_eq!(
        alle.len(),
        2,
        "Ober- und Unterordner dürfen kein Foto doppelt führen"
    );

    // Auch beim Rückgängig-Schritt in Aussuchen darf ein umgezogener Verlaufsschritt das Nein nicht ändern
    t.los(Befehl::Weitermachen(id.clone()));
    t.los(Befehl::Rueckgaengig); // nimmt Nein von kind_foto zurück -> None
    t.los(Befehl::FotoZeigen(kind_foto.id.clone()));
    t.los(Befehl::Entscheiden(Entscheidung::Nein)); // wieder Nein
    // Der ältere Verlaufsschritt für `alt\Unter\gleich.jpg` darf NICHT auf `kind_foto.id` umgebogen sein
    let a = t.z.aktiv().unwrap();
    let kind_schritte = a
        .verlauf
        .iter()
        .filter(|s| {
            matches!(
                s,
                kern::verlauf::Schritt::Entschieden { vorher, .. } if vorher.foto == kind_foto.id
            )
        })
        .count();
    assert_eq!(
        kind_schritte, 1,
        "Verlaufsschritt aus altem Ordner darf nicht auf vorhandenes Foto umgebogen werden"
    );
    alt_fotos.clear();

    // 1d: Unterordner einer schon enthaltenen Quelle (`E:\Archiv`) darf ebenfalls kein Nein überschreiben
    let mut t2 = Test::neu();
    let alt2 = "D:\\Alt2";
    let ober2 = "E:\\Archiv";
    let alt2_foto = foto_info(alt2, "gleich.jpg", 2);
    let ober2_foto = foto_info(ober2, "Unter\\gleich.jpg", 2);
    t2.los(Befehl::NeueAuswahl);
    let id2 = t2.z.aktiv().unwrap().id.clone();
    t2.los(Befehl::Gemeldet(Meldung::OrdnerGelesen {
        ordner: alt2.into(),
        fotos: vec![alt2_foto.clone()],
        neu_fuer: Some(id2.clone()),
    }));
    t2.los(Befehl::Gemeldet(Meldung::OrdnerGelesen {
        ordner: ober2.into(),
        fotos: vec![ober2_foto.clone()],
        neu_fuer: Some(id2.clone()),
    }));
    t2.los(Befehl::Starten);
    t2.los(Befehl::FotoZeigen(alt2_foto.id.clone()));
    t2.los(Befehl::Entscheiden(Entscheidung::Ja));
    t2.los(Befehl::FotoZeigen(ober2_foto.id.clone()));
    t2.los(Befehl::Entscheiden(Entscheidung::Nein));
    t2.los(Befehl::Startseite);
    let unter2 = "E:\\Archiv\\Unter";
    let auf2 = t2.los(Befehl::Gemeldet(Meldung::OrdnerFuerErsatzGelesen {
        auswahl: id2.clone(),
        alt: alt2.into(),
        ordner: unter2.into(),
        fotos: vec![foto_info(unter2, "gleich.jpg", 2)],
    }));
    assert_eq!(
        hinweise(&auf2),
        [&Hinweis::OrdnerPasstNicht("Unter".into())]
    );
    assert_eq!(
        t2.z.auswahlen[0].entscheidung(&ober2_foto.id),
        Some(Entscheidung::Nein)
    );

    // 1e: Anderes Laufwerk mit gleichem Pfad ohne Buchstaben (FotoId-Kollision) überschreibt kein Nein
    let mut t3 = Test::neu();
    let alt3 = "D:\\Alt3";
    let fremd3 = "F:\\Archiv\\Urlaub";
    let alt3_foto = foto_info(alt3, "img.jpg", 7);
    let fremd3_foto = foto_info(fremd3, "img.jpg", 7);
    t3.los(Befehl::NeueAuswahl);
    let id3 = t3.z.aktiv().unwrap().id.clone();
    t3.los(Befehl::Gemeldet(Meldung::OrdnerGelesen {
        ordner: alt3.into(),
        fotos: vec![alt3_foto.clone()],
        neu_fuer: Some(id3.clone()),
    }));
    t3.los(Befehl::Gemeldet(Meldung::OrdnerGelesen {
        ordner: fremd3.into(),
        fotos: vec![fremd3_foto.clone()],
        neu_fuer: Some(id3.clone()),
    }));
    t3.los(Befehl::Starten);
    t3.los(Befehl::FotoZeigen(alt3_foto.id.clone()));
    t3.los(Befehl::Entscheiden(Entscheidung::Ja));
    t3.los(Befehl::FotoZeigen(fremd3_foto.id.clone()));
    t3.los(Befehl::Entscheiden(Entscheidung::Nein));
    t3.los(Befehl::Startseite);
    let auf3 = t3.los(Befehl::Gemeldet(Meldung::OrdnerFuerErsatzGelesen {
        auswahl: id3,
        alt: alt3.into(),
        ordner: "E:\\Archiv\\Urlaub".into(),
        fotos: vec![foto_info("E:\\Archiv\\Urlaub", "img.jpg", 7)],
    }));
    assert_eq!(
        hinweise(&auf3),
        [&Hinweis::OrdnerPasstNicht("Urlaub".into())]
    );
    assert_eq!(
        t3.z.auswahlen[0].entscheidung(&fremd3_foto.id),
        Some(Entscheidung::Nein)
    );
}

#[test]
fn befund_2_offenes_foto_allein_genuegt_nicht_und_ersetzen_ist_ruecknehmbar() {
    let mut t = Test::neu();
    let alt = "D:\\Fotos\\Urlaub";
    let id = t.auswahl_anlegen("Urlaub", alt, 4);
    t.los(Befehl::Weitermachen(id.clone()));
    // 3 Fotos entscheiden, Foto 3 bleibt offen und ist `aktuell`
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    let offen_aktuell = t.z.aktuell().unwrap().clone();
    assert!(t.z.aktiv().unwrap().entscheidung(&offen_aktuell).is_none());
    t.los(Befehl::Startseite);
    t.z.bestand.remove(alt);
    let alt_fehler = OrdnerFehler {
        fehlt: true,
        grund: format!("Der Ordner {alt} ist nicht da."),
    };
    t.los(Befehl::Gemeldet(Meldung::OrdnerNichtErreichbar {
        ordner: alt.into(),
        fehlt: alt_fehler.fehlt,
        grund: alt_fehler.grund.clone(),
    }));
    let vorher = t.z.auswahlen[0].clone();

    // Neuer Ordner enthält NUR das eine offene gemerkte Foto (IMG_3.jpg), keines der 3 entschiedenen!
    let falsch = "E:\\NurOffen";
    let nur_offen = vec![foto_info(falsch, "IMG_3.jpg", 3)];
    let auf = t.los(Befehl::Gemeldet(Meldung::OrdnerFuerErsatzGelesen {
        auswahl: id.clone(),
        alt: alt.into(),
        ordner: falsch.into(),
        fotos: nur_offen,
    }));
    assert_eq!(
        hinweise(&auf),
        [&Hinweis::OrdnerPasstNicht("NurOffen".into())],
        "offenes/gemerktes Foto allein darf nicht genügen"
    );
    assert_eq!(t.z.auswahlen[0], vorher);

    // Neuer Ordner enthält 1 von 3 entschiedenen Fotos -> Ersetzen erlaubt, 2 fehlende bleiben gespeichert,
    // Meldung nennt Zahl der fehlenden, und der Schritt liegt im Start-Verlauf und lässt sich rückgängig machen.
    let teil = "E:\\Teilweise";
    let teil_fotos = vec![foto_info(teil, "IMG_0.jpg", 0)];
    let auf = t.los(Befehl::Gemeldet(Meldung::OrdnerFuerErsatzGelesen {
        auswahl: id.clone(),
        alt: alt.into(),
        ordner: teil.into(),
        fotos: teil_fotos.clone(),
    }));
    assert_eq!(
        hinweise(&auf),
        [&Hinweis::OrdnerErsetzt {
            name: "Teilweise".into(),
            fotos: 1,
            fehlend: 2,
        }]
    );
    assert_eq!(t.z.auswahlen[0].ordner[0].pfad, teil);
    assert_eq!(
        t.z.auswahlen[0].entscheidung(&teil_fotos[0].id),
        Some(Entscheidung::Ja)
    );
    assert_eq!(
        t.z.auswahlen[0]
            .fotos
            .values()
            .filter(|f| f.entscheidung == Some(Entscheidung::Ja))
            .count(),
        3,
        "auch fehlende Fotos behalten ihren Stand"
    );
    assert!(
        !t.z.start_verlauf.is_empty(),
        "Ordner ersetzen muss im Start-Verlauf landen"
    );

    // Rückgängig auf der Startseite stellt Auswahl und `nicht_erreichbar` vollständig wieder her
    let auf = t.los(Befehl::Rueckgaengig);
    assert!(auf.contains(&Auftrag::StandSichern(id)));
    assert_eq!(t.z.auswahlen[0], vorher);
    assert_eq!(t.z.nicht_erreichbar.get(alt), Some(&alt_fehler));
    assert!(!t.z.bestand.contains_key(teil));

    // Nur bearbeitetes (unentschiedenes) Foto zählt ebenfalls als zu findender Stand
    let mut tb = Test::neu();
    let alt_b = "D:\\Fotos\\Bearbeitet";
    let id_b = tb.auswahl_anlegen("Bearbeitet", alt_b, 2);
    tb.los(Befehl::Weitermachen(id_b.clone()));
    tb.los(Befehl::ZoomSetzen(2.0)); // Foto 0 bearbeitet, noch unentschieden
    let foto1_id = tb.z.bestand[alt_b][1].id.clone();
    tb.los(Befehl::FotoZeigen(foto1_id)); // Foto 1 ist aktuell und unbearbeitet
    tb.los(Befehl::Startseite);
    tb.z.bestand.remove(alt_b);
    let auf_b = tb.los(Befehl::Gemeldet(Meldung::OrdnerFuerErsatzGelesen {
        auswahl: id_b.clone(),
        alt: alt_b.into(),
        ordner: "E:\\NurUnbearbeitet".into(),
        fotos: vec![foto_info("E:\\NurUnbearbeitet", "IMG_1.jpg", 1)],
    }));
    assert_eq!(
        hinweise(&auf_b),
        [&Hinweis::OrdnerPasstNicht("NurUnbearbeitet".into())]
    );
    let gut_b = foto_info("E:\\MitBearbeitung", "IMG_0.jpg", 0);
    let auf_b = tb.los(Befehl::Gemeldet(Meldung::OrdnerFuerErsatzGelesen {
        auswahl: id_b,
        alt: alt_b.into(),
        ordner: "E:\\MitBearbeitung".into(),
        fotos: vec![gut_b.clone()],
    }));
    assert_eq!(
        hinweise(&auf_b),
        [&Hinweis::OrdnerErsetzt {
            name: "MitBearbeitung".into(),
            fotos: 1,
            fehlend: 0,
        }]
    );
    assert_eq!(
        tb.z.auswahlen[0].fotos[&gut_b.id]
            .bearbeitung
            .as_ref()
            .unwrap()
            .zoom,
        2.0
    );
}

#[test]
fn befund_5_weitermachen_behaelt_gemerktes_foto_solange_sein_ordner_laedt_oder_fehlt() {
    let mut t = Test::neu();
    let ordner_a = "D:\\Fotos\\A";
    let ordner_b = "D:\\Fotos\\B";
    let ordner_c = "D:\\Fotos\\C";
    t.los(Befehl::NeueAuswahl);
    let id = t.z.aktiv().unwrap().id.clone();
    let fotos_a = fotos(ordner_a, 2);
    let fotos_b = fotos(ordner_b, 2);
    let fotos_c = fotos(ordner_c, 1);
    for (o, f) in [
        (ordner_a, &fotos_a),
        (ordner_b, &fotos_b),
        (ordner_c, &fotos_c),
    ] {
        t.los(Befehl::Gemeldet(Meldung::OrdnerGelesen {
            ordner: o.into(),
            fotos: f.clone(),
            neu_fuer: Some(id.clone()),
        }));
    }
    t.los(Befehl::Starten);

    // Gemerktes Foto in Ordner B
    let gemerkt = fotos_b[1].id.clone();
    t.los(Befehl::FotoZeigen(gemerkt.clone()));
    assert_eq!(t.z.aktuell(), Some(&gemerkt));
    t.los(Befehl::Startseite);

    // Neustart-Situation: Ordner A ist schon geladen, Ordner B und C laden noch
    t.z.bestand.remove(ordner_b);
    t.z.bestand.remove(ordner_c);
    t.los(Befehl::Weitermachen(id.clone()));
    assert_eq!(
        t.z.aktuell(),
        Some(&gemerkt),
        "gemerktes Foto darf nicht gewechselt werden, solange sein Ordner noch lädt"
    );

    // Ordner B ist nicht erreichbar -> gemerktes Foto bleibt weiterhin erhalten
    t.los(Befehl::Gemeldet(Meldung::OrdnerNichtErreichbar {
        ordner: ordner_b.into(),
        fehlt: true,
        grund: "nicht da".into(),
    }));
    assert_eq!(t.z.aktuell(), Some(&gemerkt));

    // Kommt Ordner B wieder MIT dem gemerkten Foto, bleibt es gewählt und wird geladen
    let auf = t.los(Befehl::Gemeldet(Meldung::OrdnerGelesen {
        ordner: ordner_b.into(),
        fotos: fotos_b.clone(),
        neu_fuer: None,
    }));
    assert_eq!(t.z.aktuell(), Some(&gemerkt));
    assert!(auf.contains(&Auftrag::Laden(gemerkt.clone())));

    // Noch einmal ohne Ordner B, dann kommt Ordner B OHNE das gemerkte Foto (C fehlt weiter)
    t.los(Befehl::Startseite);
    t.z.bestand.remove(ordner_b);
    t.los(Befehl::Weitermachen(id));
    assert_eq!(t.z.aktuell(), Some(&gemerkt));
    t.los(Befehl::Gemeldet(Meldung::OrdnerGelesen {
        ordner: ordner_b.into(),
        fotos: vec![fotos_b[0].clone()],
        neu_fuer: None,
    }));
    assert_ne!(t.z.aktuell(), Some(&gemerkt));
    assert!(t.z.aktuell().is_some());
}
