//! Abnahmetests für Paket E45: Übernommenes kommt dazu, was schon da ist, bleibt.
#![allow(clippy::unwrap_used)]

use chrono::{NaiveDate, NaiveDateTime};
use kern::anwenden::anwenden;
use kern::auswahl::{Auswahl, AuswahlId, Entscheidung, FotoId, FotoStand, OrdnerWahl, Rahmen};
use kern::befehl::{Auftrag, Befehl, Hinweis, Meldung};
use kern::einstellungen::{BenannterStil, Einstellungen, Thema};
use kern::uebernahme::{Fehlt, Fund, Stammt, Uebernahme};
use kern::zustand::{Zeit, Zustand};

fn am(tag: u32) -> NaiveDateTime {
    let tag = NaiveDate::from_ymd_opt(2025, 7, tag).unwrap();
    tag.and_hms_opt(12, 0, 0).unwrap()
}

fn zustand(auswahlen: Vec<Auswahl>, einstellungen: Einstellungen) -> Zustand {
    let zeit = Zeit { ms: 0, uhr: am(30) };
    Zustand::neu(einstellungen, auswahlen, zeit)
}

fn los(z: &mut Zustand, befehl: Befehl) -> Vec<Auftrag> {
    let jetzt = z.jetzt;
    anwenden(z, befehl, jetzt)
}

fn melden(z: &mut Zustand, meldung: Meldung) -> Vec<Auftrag> {
    los(z, Befehl::Gemeldet(meldung))
}

fn fund() -> Fund {
    Fund {
        auswahlen: 2,
        ja: 1,
        nein: 1,
        ..Default::default()
    }
}

fn foto(ordner: &str, nr: u32) -> FotoId {
    FotoId::neu(&format!("{ordner}\\IMG_{nr}.jpg"), 1, 1)
}

fn stand(entscheidung: Entscheidung) -> FotoStand {
    FotoStand {
        entscheidung: Some(entscheidung),
        ..Default::default()
    }
}

fn auswahl(id: &str, tag: u32, ordner: &str) -> Auswahl {
    let mut a = Auswahl::neu(AuswahlId(id.into()), am(tag));
    a.name = id.into();
    a.ordner = vec![OrdnerWahl::neu(ordner)];
    a.fotos.insert(foto(ordner, 1), stand(Entscheidung::Ja));
    a.fotos.insert(foto(ordner, 2), stand(Entscheidung::Nein));
    a
}

fn uebernahme(auswahlen: Vec<Auswahl>, rest: &[&str]) -> Uebernahme {
    Uebernahme {
        auswahlen,
        einstellungen: Einstellungen::default(),
        einstellungen_ganz: true,
        rest: rest.iter().map(|r| (*r).to_owned()).collect(),
    }
}

fn stammt(ordner: &str, fehlt: Fehlt) -> Stammt {
    Stammt {
        ziel: "D:\\Rahmen".into(),
        ordner: ordner.into(),
        fehlt,
        ersetzt: false,
    }
}

fn gelesen(z: &mut Zustand, alles: Uebernahme) -> Vec<Auftrag> {
    los(z, Befehl::VorgaengerUebernehmen);
    melden(z, Meldung::VorgaengerGelesen(Box::new(alles)))
}

fn hinweise(auftraege: &[Auftrag]) -> Vec<&Hinweis> {
    let mut alle = Vec::new();
    for auftrag in auftraege {
        if let Auftrag::Hinweis(hinweis) = auftrag {
            alle.push(hinweis);
        }
    }
    alle
}

fn namen(z: &Zustand) -> Vec<&str> {
    z.auswahlen.iter().map(|a| a.name.as_str()).collect()
}

#[test]
fn die_karte_kommt_nur_wenn_es_etwas_gibt() {
    let mut z = zustand(vec![], Einstellungen::default());
    melden(&mut z, Meldung::VorgaengerGefunden(Fund::default()));
    assert!(z.vorgaenger.is_none());
    melden(&mut z, Meldung::VorgaengerGefunden(fund()));
    assert_eq!(z.vorgaenger.as_ref().unwrap().fund, fund());

    // Während es läuft, startet es nicht noch einmal und die Karte bleibt.
    let auftraege = los(&mut z, Befehl::VorgaengerUebernehmen);
    let aussen =
        |a: &Auftrag| matches!(a, Auftrag::Aussen(b) if **b == Befehl::VorgaengerUebernehmen);
    assert!(auftraege.iter().any(aussen));
    assert!(
        !los(&mut z, Befehl::VorgaengerUebernehmen)
            .iter()
            .any(aussen)
    );
    los(&mut z, Befehl::VorgaengerAusblenden);
    assert!(z.vorgaenger.as_ref().unwrap().laeuft);
}

#[test]
fn neue_auswahlen_stehen_nach_der_zeit_dazwischen() {
    let eigene = vec![auswahl("neu", 20, "D:\\A"), auswahl("alt", 1, "D:\\B")];
    let mut z = zustand(eigene, Einstellungen::default());
    let eigene = z.auswahlen.clone();
    melden(&mut z, Meldung::VorgaengerGefunden(fund()));
    let dazu = vec![
        auswahl("vorgaenger-1", 25, "D:\\C"),
        auswahl("vorgaenger-2", 10, "D:\\D"),
    ];
    let auftraege = gelesen(&mut z, uebernahme(dazu, &[]));
    assert_eq!(namen(&z), ["vorgaenger-1", "neu", "vorgaenger-2", "alt"]);
    assert_eq!((&z.auswahlen[1], &z.auswahlen[3]), (&eigene[0], &eigene[1]));
    for id in ["vorgaenger-1", "vorgaenger-2"] {
        let sichern = Auftrag::StandSofortSichern(AuswahlId(id.into()));
        assert!(auftraege.contains(&sichern), "{id}");
    }
    assert!(auftraege.contains(&Auftrag::EinstellungenSichern));
    let soll = Hinweis::Uebernommen {
        auswahlen: 2,
        fotos: 4,
        rest: false,
    };
    assert_eq!(hinweise(&auftraege), [&soll]);
    assert!(z.vorgaenger.is_none(), "alles da");
    melden(&mut z, Meldung::VorgaengerGefunden(fund()));
    assert!(z.vorgaenger.is_none(), "auch nach dem Neustart");
}

#[test]
fn zweimal_uebernehmen_aendert_nichts_mehr() {
    let mut z = zustand(vec![], Einstellungen::default());
    melden(&mut z, Meldung::VorgaengerGefunden(fund()));
    let alle = || {
        vec![
            auswahl("vorgaenger-1", 25, "D:\\C"),
            auswahl("vorgaenger-2", 10, "D:\\D"),
        ]
    };
    gelesen(&mut z, uebernahme(alle(), &["Ein Rest."]));
    assert_eq!(z.einstellungen.vorgaenger.rest, ["Ein Rest."]);
    assert!(!z.vorgaenger.as_ref().unwrap().laeuft, "noch einmal geht");

    // Inzwischen anders entschieden, die andere entfernt
    let anders = z.auswahlen[0].fotos.get_mut(&foto("D:\\C", 1)).unwrap();
    anders.entscheidung = Some(Entscheidung::Nein);
    los(
        &mut z,
        Befehl::AuswahlEntfernen(AuswahlId("vorgaenger-2".into())),
    );
    let vorher = z.auswahlen.clone();
    gelesen(&mut z, uebernahme(alle(), &[]));
    assert_eq!(z.auswahlen, vorher);
}

#[test]
fn ein_wieder_erreichbarer_ordner_wird_nachgeholt() {
    let mut z = zustand(vec![], Einstellungen::default());
    let mut ohne = auswahl("vorgaenger-1", 25, "E:\\Stick");
    ohne.fotos.clear();
    stammt("E:\\Stick", Fehlt::Ordner).merken(&mut ohne.ordner[0]);
    gelesen(&mut z, uebernahme(vec![ohne], &[]));
    let rest = &z.einstellungen.vorgaenger.rest;
    assert!(rest[0].starts_with("Nicht erreichbar: E:\\Stick."));
    // Eins hat man hier schon anders entschieden. Das Laufwerk heißt jetzt F.
    let hier = &mut z.auswahlen[0];
    let eigene = foto("F:\\Stick", 2);
    hier.fotos.insert(eigene.clone(), stand(Entscheidung::Ja));
    let mut da = auswahl("vorgaenger-1", 25, "F:\\Stick");
    stammt("E:\\Stick", Fehlt::Nichts).merken(&mut da.ordner[0]);
    let auftraege = gelesen(&mut z, uebernahme(vec![da], &[]));
    let hier = &z.auswahlen[0];
    assert_eq!(hier.ordner[0].pfad, "F:\\Stick");
    let fehlt = Stammt::von(&hier.ordner[0]).unwrap().fehlt;
    assert_eq!(fehlt, Fehlt::Nichts);
    assert_eq!(hier.fotos.len(), 2);
    assert_eq!(hier.entscheidung(&eigene), Some(Entscheidung::Ja));
    let soll = Hinweis::Uebernommen {
        auswahlen: 0,
        fotos: 1,
        rest: false,
    };
    assert_eq!(hinweise(&auftraege), [&soll]);
}

/// Dort gehörte der Platz des Textes zum Stil des Ordners. Er gilt auch für Fotos, die erst hier
/// behalten werden, bis jemand den Text auf allen verschiebt.
#[test]
fn der_textplatz_eines_ordners_gilt_fuer_neue_fotos() {
    let mut a = auswahl("vorgaenger-1", 25, "D:\\Meer");
    let mut berge = OrdnerWahl::neu("D:\\Berge");
    berge.textplatz = Some([1.0, 0.0]);
    a.ordner.push(berge);
    let text = serde_json::to_string(&a).unwrap();
    assert_eq!(serde_json::from_str::<Auswahl>(&text).unwrap(), a);
    let id = a.id.clone();
    let mut z = zustand(vec![a], Einstellungen::default());
    for ordner in ["D:\\Meer", "D:\\Berge"] {
        let fotos = [3, 4].map(|nr| kern::zustand::FotoInfo {
            id: foto(ordner, nr),
            name: format!("IMG_{nr}"),
            pfad: format!("{ordner}\\IMG_{nr}.jpg").into(),
            breite: 600,
            hoehe: 400,
            zeit: am(1),
            geaendert: 1,
            aufnahme_bekannt: true,
            aehnlich: None,
            verwackelt: false,
            vorschlag: None,
        });
        z.bestand.insert(ordner.into(), fotos.to_vec());
    }
    let platz = |z: &Zustand, ordner: &str| {
        let foto = foto(ordner, 3);
        z.bearbeitung(&z.auswahlen[0], &foto).textplatz
    };
    assert_eq!(platz(&z, "D:\\Meer"), None);
    assert_eq!(platz(&z, "D:\\Berge"), Some([1.0, 0.0]));
    los(&mut z, Befehl::Weitermachen(id));
    los(&mut z, Befehl::TextplatzSetzen([0.0, 0.5]));
    assert_eq!(platz(&z, "D:\\Berge"), None);
    assert_eq!(z.auswahlen[0].text.platz, [0.0, 0.5]);
}

#[test]
fn eigene_einstellungen_gehen_vor() {
    let stil = |name: &str, gross: bool| BenannterStil {
        name: name.into(),
        stil: kern::auswahl::TextStil {
            grossbuchstaben: gross,
            ..Default::default()
        },
    };
    let mut hier = Einstellungen::default();
    hier.aussehen.thema = Thema::Hell;
    hier.stile = vec![stil("Mein", false)];
    hier.rahmen = vec![Rahmen::neu("Flur", 1000, 700)];
    hier.tasten.insert("nein".into(), vec!["J".into()]);
    let mut neu = Einstellungen::default();
    neu.aussehen.thema = Thema::Dunkel;
    neu.aussehen.schriftgroesse = 120;
    neu.stile = vec![stil("Mein", true), stil("Anderer", true)];
    neu.rahmen = vec![Rahmen::neu("Flur", 800, 600), Rahmen::neu("Bad", 900, 600)];
    neu.tasten.insert("ja".into(), vec!["J".into(), "K".into()]);
    neu.tasten.insert("nein".into(), vec!["N".into()]);

    let mut z = zustand(vec![], hier.clone());
    let mut alles = uebernahme(vec![], &[]);
    alles.einstellungen = neu;
    gelesen(&mut z, alles);
    let e = &z.einstellungen;
    assert_eq!(e.aussehen.thema, Thema::Hell);
    assert_eq!(e.aussehen.schriftgroesse, 120, "das war noch die Vorgabe");
    assert_eq!(e.stile, [hier.stile[0].clone(), stil("Anderer", true)]);
    assert_eq!(e.rahmen[0], hier.rahmen[0]);
    assert_eq!(e.rahmen.len(), 2);
    assert_eq!(e.tasten["nein"], ["J"]);
    assert_eq!(e.tasten["ja"], ["K"], "J ist hier schon vergeben");
}

#[test]
fn ausblenden_laesst_sich_zuruecknehmen() {
    let mut z = zustand(vec![], Einstellungen::default());
    melden(&mut z, Meldung::VorgaengerGefunden(fund()));
    let auftraege = los(&mut z, Befehl::VorgaengerAusblenden);
    assert_eq!(hinweise(&auftraege), [&Hinweis::VorgaengerAusgeblendet]);
    assert!(z.vorgaenger.is_none() && z.einstellungen.vorgaenger.fertig);
    los(&mut z, Befehl::Rueckgaengig);
    assert_eq!(z.vorgaenger.as_ref().unwrap().fund, fund());
    assert!(!z.einstellungen.vorgaenger.fertig);
}

/// Einstellungen ohne Übernahme sehen aus wie vorher, mit ihr überstehen sie den Neustart.
#[test]
fn der_merker_steht_nur_wenn_noetig_in_den_einstellungen() {
    let text = serde_json::to_string(&Einstellungen::default()).unwrap();
    assert!(!text.contains("vorgaenger"));
    let mut z = zustand(vec![], Einstellungen::default());
    gelesen(
        &mut z,
        uebernahme(vec![auswahl("vorgaenger-1", 1, "D:\\C")], &["Rest"]),
    );
    let text = serde_json::to_string(&z.einstellungen).unwrap();
    let wieder: Einstellungen = serde_json::from_str(&text).unwrap();
    assert_eq!(wieder, z.einstellungen);
}
