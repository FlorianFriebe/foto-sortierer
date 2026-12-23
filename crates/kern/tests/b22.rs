//! Karte mit Auswahl und Rahmen (B22): Befehle ohne Fenster.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

use chrono::{NaiveDate, NaiveDateTime};
use kern::{
    anwenden,
    auswahl::*,
    befehl::{Auftrag, Befehl, Hinweis},
    einstellungen::Einstellungen,
    zustand::{Zeit, Zustand},
};

fn uhr(tag: u32) -> NaiveDateTime {
    let tag = NaiveDate::from_ymd_opt(2026, 12, tag).unwrap();
    tag.and_hms_opt(20, 0, 0).unwrap()
}

fn los(z: &mut Zustand, befehl: Befehl) -> Vec<Auftrag> {
    let jetzt = Zeit {
        ms: z.jetzt.ms + 1000,
        uhr: uhr(23),
    };
    anwenden(z, befehl, jetzt)
}

fn leer() -> Zustand {
    let jetzt = Zeit {
        ms: 0,
        uhr: uhr(22),
    };
    Zustand::neu(Einstellungen::default(), Vec::new(), jetzt)
}

#[test]
fn entfernter_rahmen_bleibt_in_allen_auswahlen() {
    let mut z = leer();
    // Eine fertige Auswahl und ein Entwurf nutzen denselben gemerkten Rahmen
    los(&mut z, Befehl::NeueAuswahl);
    let oma = Rahmen::neu("Oma", 1366, 768);
    los(&mut z, Befehl::RahmenMerken(oma.clone()));
    let mut fertig = z.entwurf.take().unwrap();
    fertig.id = AuswahlId("fertig".into());
    z.auswahlen.push(fertig);
    los(&mut z, Befehl::NeueAuswahl);
    los(&mut z, Befehl::RahmenSetzen(oma.clone()));
    los(&mut z, Befehl::RahmenMerken(Rahmen::neu("Bad", 900, 600)));
    los(&mut z, Befehl::RahmenSetzen(oma.clone()));
    let vorher = (z.auswahlen.clone(), z.entwurf.clone());
    assert_eq!(z.auswahlen[0].rahmen, oma);

    let auftraege = los(&mut z, Befehl::RahmenEntfernen(0));
    assert_eq!(z.einstellungen.rahmen, [Rahmen::neu("Bad", 900, 600)]);
    assert_eq!((z.auswahlen.clone(), z.entwurf.clone()), vorher);
    assert!(auftraege.contains(&Auftrag::EinstellungenSichern));
    assert!(auftraege.contains(&Auftrag::Hinweis(Hinweis::RahmenEntfernt("Oma".into()))));
    // Weder Bilder noch der Stand einer Auswahl werden angefasst
    assert_eq!(auftraege.len(), 2, "{auftraege:?}");
}

#[test]
fn was_es_nicht_gibt_laesst_sich_nicht_entfernen() {
    let mut z = leer();
    los(&mut z, Befehl::NeueAuswahl);
    assert!(los(&mut z, Befehl::RahmenEntfernen(0)).is_empty());
}
