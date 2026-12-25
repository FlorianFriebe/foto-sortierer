//! Ähnliche Fotos vergleichen (D36): große Gruppen, und Blättern nur, wenn ein Foto groß ist.
#![allow(clippy::unwrap_used)]

use chrono::{NaiveDate, NaiveDateTime, TimeDelta};
use kern::anwenden;
use kern::auswahl::{Entscheidung, FotoId};
use kern::befehl::{Auftrag, Befehl, Meldung};
use kern::einstellungen::Einstellungen;
use kern::zustand::{FotoInfo, Zeit, Zustand};

fn uhr() -> NaiveDateTime {
    let tag = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
    tag.and_hms_opt(15, 0, 0).unwrap()
}

fn id(nr: usize) -> FotoId {
    FotoId::neu(&format!("D:\\A\\{nr}.jpg"), 1, nr as i64)
}

fn los(z: &mut Zustand, befehl: Befehl) -> Vec<Auftrag> {
    anwenden(z, befehl, Zeit { ms: 0, uhr: uhr() })
}

/// Beim Aussuchen, alle Fotos sehen fast gleich aus.
fn gruppe(anzahl: usize) -> Zustand {
    let einstellungen = Einstellungen {
        zielordner: "D:\\Bilderrahmen".into(),
        ..Einstellungen::default()
    };
    let mut z = Zustand::neu(einstellungen, Vec::new(), Zeit { ms: 0, uhr: uhr() });
    los(&mut z, Befehl::NeueAuswahl);
    let neu_fuer = z.aktiv().map(|a| a.id.clone());
    let foto = |nr: usize| FotoInfo {
        id: id(nr),
        pfad: format!("D:\\A\\{nr}.jpg").into(),
        name: nr.to_string(),
        breite: 3000,
        hoehe: 2000,
        zeit: uhr() + TimeDelta::seconds(nr as i64),
        aufnahme_bekannt: true,
        geaendert: 0,
        aehnlich: Some(1),
        verwackelt: false,
        vorschlag: None,
    };
    let gelesen = Meldung::OrdnerGelesen {
        ordner: "D:\\A".into(),
        fotos: (0..anzahl).map(foto).collect(),
        neu_fuer,
    };
    los(&mut z, Befehl::Gemeldet(gelesen));
    los(&mut z, Befehl::Starten);
    z
}

fn offen(z: &mut Zustand) -> Vec<FotoId> {
    let auftraege = los(z, Befehl::VergleichOeffnen);
    let fotos = z.vergleich.as_ref().unwrap().fotos.clone();
    let geladen = auftraege.iter().filter(|a| matches!(a, Auftrag::Laden(_)));
    assert_eq!(geladen.count(), fotos.len());
    fotos
}

#[test]
fn hoechstens_zwoelf_auf_einmal_und_keins_geht_verloren() {
    let ids = |von: usize, bis: usize| (von..bis).map(id).collect::<Vec<_>>();
    assert_eq!(offen(&mut gruppe(12)), ids(0, 12));
    let mut z = gruppe(30);
    assert_eq!(offen(&mut z), ids(0, 12));
    // Wer mittendrin steht, sieht den Teil um das Foto herum
    los(&mut z, Befehl::Schliessen);
    los(&mut z, Befehl::FotoZeigen(id(27)));
    assert_eq!(offen(&mut z), ids(18, 30));
    los(&mut z, Befehl::Schliessen);
    los(&mut z, Befehl::FotoZeigen(id(0)));

    let mut gesehen = 0;
    while z.aktuell().is_some() {
        let fotos = offen(&mut z);
        gesehen += fotos.len();
        los(&mut z, Befehl::VergleichWaehlen(fotos[0].clone()));
        los(&mut z, Befehl::VergleichFertig);
        assert!(z.vergleich.is_none());
    }
    let a = z.aktiv().unwrap();
    let alle = (0..30).map(|nr| a.entscheidung(&id(nr)));
    assert_eq!((gesehen, alle.flatten().count()), (30, 30));
    assert_eq!(a.verlauf.len(), 3);
    assert_eq!(a.entscheidung(&id(12)), Some(Entscheidung::Ja));
}

#[test]
fn blaettern_geht_im_kreis_und_nur_wenn_ein_foto_gross_ist() {
    let mut z = gruppe(3);
    offen(&mut z);
    let gross = |z: &Zustand| z.vergleich.as_ref().unwrap().gross.clone();
    los(&mut z, Befehl::VergleichBlaettern(1));
    assert_eq!(gross(&z), None);
    los(&mut z, Befehl::VergleichGross(Some(id(1))));
    for (schritt, danach) in [(1, 2), (1, 0), (-1, 2), (-1, 1)] {
        los(&mut z, Befehl::VergleichBlaettern(schritt));
        assert_eq!(gross(&z), Some(id(danach)));
    }
    // Esc schließt erst das große, dann den Vergleich
    los(&mut z, Befehl::Schliessen);
    assert_eq!(gross(&z), None);
    los(&mut z, Befehl::Schliessen);
    assert!(z.vergleich.is_none());
}
