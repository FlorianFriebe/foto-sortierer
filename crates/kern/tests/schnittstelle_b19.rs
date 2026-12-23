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
        [&Hinweis::OrdnerDabei {
            name: "Sommer".into(),
            fotos: 4,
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
