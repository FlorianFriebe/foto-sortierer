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
    fn neu() -> Self {
        Self {
            z: Zustand::neu(einstellungen(), Vec::new(), Zeit { ms: 0, uhr: uhr() }),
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
        geaendert: 0,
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
fn weitermachen_behaelt_gemerktes_foto_solange_sein_ordner_laedt_oder_fehlt() {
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

#[test]
fn befund_8_entscheiden_auf_fehlendem_foto_speichert_nichts_und_meldet_hinweis() {
    let mut t = Test::neu();
    let ordner_a = "D:\\Fotos\\A";
    let ordner_b = "D:\\Fotos\\B";
    t.los(Befehl::NeueAuswahl);
    let id = t.z.aktiv().unwrap().id.clone();
    let fotos_a = fotos(ordner_a, 2);
    let fotos_b = fotos(ordner_b, 2);
    t.los(Befehl::Gemeldet(Meldung::OrdnerGelesen {
        ordner: ordner_a.into(),
        fotos: fotos_a,
        neu_fuer: Some(id.clone()),
    }));
    t.los(Befehl::Gemeldet(Meldung::OrdnerGelesen {
        ordner: ordner_b.into(),
        fotos: fotos_b.clone(),
        neu_fuer: Some(id.clone()),
    }));
    t.los(Befehl::Starten);
    let gemerkt = fotos_b[1].id.clone();
    t.los(Befehl::FotoZeigen(gemerkt.clone()));
    t.los(Befehl::Startseite);

    // Ordner B fehlt beim Weitermachen -> gemerktes Foto bleibt, darf aber nicht entschieden werden
    t.z.bestand.remove(ordner_b);
    t.los(Befehl::Weitermachen(id));
    assert_eq!(t.z.aktuell(), Some(&gemerkt));

    let auf = t.los(Befehl::Entscheiden(Entscheidung::Nein));
    assert_eq!(
        t.z.aktiv().unwrap().entscheidung(&gemerkt),
        None,
        "nicht sichtbares Foto außerhalb des Bestands darf nicht entschieden werden"
    );
    assert_eq!(
        hinweise(&auf),
        [&Hinweis::FotoNichtDa],
        "kurzer Hinweis statt stillem Nichts erwartet"
    );
    assert_eq!(t.z.aktuell(), Some(&gemerkt));
}

#[test]
fn befund_9_zurueckholen_fordert_abgleich_an() {
    let mut t = Test::neu();
    let id = t.auswahl_anlegen("Wohnzimmer", "D:\\Fotos\\Meer", 3);
    t.los(Befehl::Weitermachen(id.clone()));
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.los(Befehl::Startseite);
    t.los(Befehl::AuswahlEntfernen(id.clone()));
    let auf = t.los(Befehl::Rueckgaengig);
    assert!(auf.contains(&Auftrag::StandSichern(id.clone())));
    assert!(auf.contains(&Auftrag::Abgleichen(id)));
}
