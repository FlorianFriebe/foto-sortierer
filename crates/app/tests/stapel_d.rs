//! Zusammenspiel von Vergleichen (D36), Abschluss (D37), großer Ansicht und Diashow (D39) und
//! eigenen Tasten (E41) im ganzen Programm.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod programm;

use std::path::Path;

use eframe::egui::{Key, vec2};
use image::imageops::blur;
use kern::{
    auswahl::Entscheidung,
    befehl::Befehl,
    kontrolle::Grund,
    verlauf::Schritt,
    zustand::{Ansicht, Filter, Werkzeug},
};
use oberflaeche::tasten::{Aktion, Kuerzel};
use programm::{FOTO, GROSS, Test, foto, motiv, speichern};

/// Ein Foto, das nur unvergrößert reicht, eine Serie, deren drittes verwackelt ist, ein zu kleines
/// und eins ohne Datum.
fn fotos(ordner: &Path) {
    speichern(ordner, "IMG_1.jpg", &motiv(1800, 1200, 1, 0.0), 1);
    for nr in 0..3 {
        let mut bild = motiv(2400, 1600, 8, nr as f32 * 12.0);
        if nr == 2 {
            bild = blur(&bild, 6.0);
        }
        speichern(ordner, &format!("IMG_{}.jpg", nr + 2), &bild, 5);
    }
    speichern(ordner, "IMG_5.jpg", &motiv(640, 480, 5, 0.0), 9);
    foto(ordner, "IMG_6.jpg", (2400, 1600), 11, 0.0, None);
}

fn starten(name: &'static str) -> Test {
    let mut t = Test::mit_fotos(name, GROSS, 6, |ordner| {
        fotos(ordner);
        vec![ordner.to_owned()]
    });
    t.mit_maus_starten();
    assert_eq!(t.aktuell(), "IMG_1");
    t
}

fn neu_starten(t: &mut Test, zeile: &str) {
    t.neu_starten_mit(|| {});
    t.bis(zeile, |t| t.sichtbar(zeile));
    t.weitermachen(zeile);
}

/// Das Bild in der großen Ansicht
fn gross(t: &Test) -> &str {
    let foto = t.z().ansehen.gross.as_ref();
    foto.map_or("", |f| &t.z().foto(f).unwrap().name)
}

fn hinweise(t: &Test) -> Vec<(&str, &[Grund])> {
    let mit = t.z().ansehen.mit_hinweis.iter();
    let mut alle: Vec<_> = mit
        .map(|(id, g)| (t.z().foto(id).unwrap().name.as_str(), g.as_slice()))
        .collect();
    alle.sort_unstable();
    alle
}

fn fertig(t: &mut Test, anzahl: usize) {
    t.bis("fertige Bilder", |t| {
        t.ziel().len() == anzahl && !t.p().arbeiter.gleicht_ab(&t.a().id)
    });
}

/// Bis ein Vergleich möglich ist
fn serie(t: &mut Test) {
    t.geladen();
    assert_eq!(t.aktuell(), "IMG_2");
    t.bis("Serie", |t| t.sichtbar("3 fast gleiche Fotos"));
}

/// Vergleichen, letzte Kontrolle, aus der großen Ansicht bearbeiten und zurück, Neustart, und dann
/// mit Rückgängig bis ganz an den Anfang.
#[test]
fn vergleichen_kontrolle_nachbearbeiten_und_alles_zurueck() {
    let mut t = starten("stapel-weg");
    let originale = t.originale();
    // Vergrößert reicht IMG_1 nicht mehr für den Rahmen
    t.taste(Key::Z);
    for _ in 0..4 {
        t.taste(Key::Plus);
    }
    t.taste(Key::Escape);
    t.taste(Key::ArrowRight);

    // Vor dem Vergleichen noch zurücksetzen: Beides steht im Verlauf
    serie(&mut t);
    t.taste(Key::Z);
    t.taste(Key::Plus);
    let vergroessert = t.bearbeitung();
    t.taste(Key::Num0);
    assert_ne!(t.bearbeitung(), vergroessert);
    t.taste(Key::S);
    assert_eq!((t.z().werkzeug, t.ja()), (None, 1));
    assert!(t.z().vergleich.is_some());
    t.taste(Key::Num1);
    t.taste(Key::Num3);
    t.taste(Key::Enter);
    assert_eq!((t.ja(), t.aktuell()), (3, "IMG_5"));
    for name in ["IMG_5", "IMG_6"] {
        t.geladen();
        assert_eq!(t.aktuell(), name);
        t.taste(Key::ArrowRight);
    }
    assert!(t.sichtbar("Alles entschieden"), "{:?}", t.texte());
    assert!(t.sichtbar("5 Ja, 1 Nein. Deine Originale sind unverändert."));
    fertig(&mut t, 5);

    let soll: [(&str, &[Grund]); 4] = [
        ("IMG_1", &[Grund::ZuKlein]),
        ("IMG_4", &[Grund::Unscharf]),
        ("IMG_5", &[Grund::ZuKlein]),
        ("IMG_6", &[Grund::KeinDatum]),
    ];
    t.bis("Hinweise", |t| hinweise(t) == soll);
    t.schuss("schlussseite");
    t.klick("kontrolle");
    assert!(t.sichtbar("4 Bilder mit Hinweis"), "{:?}", t.texte());

    // Groß ansehen, zuschneiden, zurück zum selben Bild, auch wenn es keinen Hinweis mehr hat
    t.klick("gross:0");
    assert_eq!(gross(&t), "IMG_1");
    let vorher = t.ziel();
    t.taste(Key::Z);
    t.geladen();
    assert_eq!((t.z().ansicht, t.aktuell()), (Ansicht::Aussuchen, "IMG_1"));
    assert_eq!(t.z().werkzeug, Some(Werkzeug::Zuschnitt));
    t.taste(Key::Num0);
    // „Vorher“ ist eine eigene Stufe, erst danach geht es zurück
    t.taste(Key::O);
    t.taste(Key::Escape);
    assert!(!t.z().original);
    assert_eq!(t.z().ansicht, Ansicht::Aussuchen);
    t.taste(Key::Escape);
    assert_eq!((t.z().ansicht, gross(&t)), (Ansicht::Ansehen, "IMG_1"));
    assert_eq!(t.z().ansehen.filter, Filter::MitHinweis);
    t.bis("Hinweis erledigt", |t| hinweise(t) == soll[1..]);
    t.schuss("wieder-gross");
    t.taste(Key::ArrowRight);
    assert_eq!(gross(&t), "IMG_4");
    t.taste(Key::ArrowLeft);
    assert_eq!(gross(&t), "IMG_6", "IMG_1 ist erledigt");

    // Licht zurücksetzen und wieder holen: Rückgängig bleibt beim Foto und im Werkzeug
    t.taste(Key::L);
    t.geladen();
    t.taste(Key::E);
    let hell = t.bearbeitung();
    t.taste(Key::Num0);
    assert_ne!(t.bearbeitung(), hell);
    t.taste(Key::Backspace);
    assert_eq!(t.bearbeitung(), hell);
    assert_eq!(t.z().werkzeug, Some(Werkzeug::Anpassen));
    t.taste(Key::Escape);
    assert_eq!((t.z().ansicht, gross(&t)), (Ansicht::Ansehen, "IMG_6"));
    t.taste(Key::Escape);
    assert!(t.sichtbar("3 Bilder mit Hinweis"), "{:?}", t.texte());
    fertig(&mut t, 5);
    assert_ne!(t.ziel(), vorher);

    // Die Diashow zeigt dieselben Bilder und lässt den Filter stehen
    t.klick("dia");
    assert_eq!(t.z().ansehen.reihe.len(), 3);
    t.taste(Key::Escape);
    assert!(!t.z().ansehen.diashow && !t.z().vollbild);
    assert_eq!(t.z().ansehen.filter, Filter::MitHinweis);

    neu_starten(&mut t, "6 von 6 entschieden");
    let verlauf = t.a().verlauf.clone();
    let art = |s: &Schritt| match s {
        Schritt::Entschieden { .. } => 'e',
        Schritt::Gruppe(..) => 'g',
        Schritt::Zurueckgesetzt { .. } => 'z',
        _ => '?',
    };
    assert_eq!(verlauf.iter().map(art).collect::<String>(), "ezgeez");
    for rest in (0..verlauf.len()).rev() {
        t.taste(Key::Backspace);
        assert_eq!(t.a().verlauf.len(), rest);
        if rest == 1 {
            assert_eq!(t.aktuell(), "IMG_2");
            assert_eq!(t.bearbeitung().zoom, vergroessert.zoom);
        }
    }
    assert_eq!((t.ja(), t.aktuell()), (0, "IMG_1"));
    assert_eq!(t.z().zahlen(t.a()).offen, 6);
    t.bis("fertige Bilder fort", |t| t.ziel().is_empty());
    assert_eq!(t.originale(), originale);
}

fn umbelegen(t: &mut Test, neu: &[(Aktion, Key)]) {
    let mut e = t.z().einstellungen.clone();
    for (aktion, taste) in neu {
        aktion.vergeben(0, Kuerzel::nur(*taste), &mut e);
    }
    let p = t.h.state_mut().as_mut().unwrap();
    p.befehl(Befehl::EinstellungenSetzen(Box::new(e)));
    t.ruhen();
}

/// Umbelegt sind auch Tasten, die beim Vergleichen und in der Diashow fest sind: Dort wirken sie
/// weiter wie immer, überall sonst gilt die neue Handlung.
#[test]
fn vergleichen_und_diashow_mit_umbelegten_tasten() {
    let mut t = starten("stapel-tasten");
    umbelegen(
        &mut t,
        &[
            (Aktion::Aehnliche, Key::K),
            (Aktion::Ansehen, Key::Num1),
            (Aktion::Nein, Key::Space),
            (Aktion::Ja, Key::J),
            (Aktion::Vollansicht, Key::ArrowRight),
            (Aktion::Anpassen, Key::P),
        ],
    );
    neu_starten(&mut t, "0 von 6 entschieden");
    t.geladen();
    t.taste(Key::ArrowRight);
    assert_eq!((t.z().vollansicht, t.ja()), (true, 0));
    t.taste(Key::ArrowRight);
    t.taste(Key::J);
    assert_eq!(t.ja(), 1);

    serie(&mut t);
    t.taste(Key::S);
    assert!(t.z().vergleich.is_none(), "S gilt nicht mehr");
    t.schuss("taste-am-knopf");
    assert!(t.sichtbar("K"), "{:?}", t.texte());
    t.taste(Key::K);
    let fotos = t.z().vergleich.clone().unwrap().fotos;
    // Die Ziffer wählt, statt „Ansehen“ zu öffnen
    t.taste(Key::Num1);
    assert_eq!(t.z().ansicht, Ansicht::Aussuchen);
    t.klick("sbild");
    let hier = |t: &Test| t.z().vergleich.as_ref().unwrap().gross.clone();
    assert_eq!(hier(&t).as_ref(), Some(&fotos[0]));
    // Pfeil und Leertaste ebenso
    t.taste(Key::ArrowRight);
    assert_eq!(hier(&t).as_ref(), Some(&fotos[1]));
    t.taste(Key::Space);
    t.taste(Key::J);
    t.rad(FOTO, vec2(0.0, 2.0), Default::default());
    assert_eq!(t.z().vergleich.as_ref().unwrap().gewaehlt.len(), 2);
    assert_eq!(t.ja(), 1, "J entscheidet beim Vergleichen nichts");
    t.taste(Key::Enter);
    assert_eq!((t.ja(), t.aktuell()), (3, "IMG_5"));
    assert_eq!(t.a().entscheidung(&fotos[2]), Some(Entscheidung::Nein));
    t.geladen();
    t.taste(Key::Space);
    t.geladen();
    t.taste(Key::J);
    assert_eq!(t.ja(), 4);
    assert!(t.sichtbar("Alles entschieden"));
    fertig(&mut t, 4);

    t.taste(Key::Num1);
    assert_eq!(t.z().ansicht, Ansicht::Ansehen);
    t.klick("gross:0");
    assert!(t.sichtbar("P"), "{:?}", t.texte());
    t.taste(Key::L);
    assert_eq!(t.z().ansicht, Ansicht::Ansehen, "L gilt nicht mehr");
    t.taste(Key::P);
    assert_eq!(t.z().werkzeug, Some(Werkzeug::Anpassen));
    t.taste(Key::P);
    assert_eq!((t.z().ansicht, gross(&t)), (Ansicht::Ansehen, "IMG_1"));

    // Diashow: Leertaste beginnt und hält an, die Pfeile blättern, Esc beendet
    t.taste(Key::Space);
    assert!(t.z().ansehen.diashow);
    t.taste(Key::Space);
    assert!(t.z().ansehen.angehalten);
    let reihe = t.z().ansehen.reihe.clone();
    assert_eq!(reihe.len(), 4);
    t.taste(Key::ArrowRight);
    assert_eq!(t.z().ansehen.gross.as_ref(), Some(&reihe[1]));
    t.taste(Key::ArrowLeft);
    for taste in [Key::J, Key::Num1, Key::P] {
        t.taste(taste);
    }
    assert!(t.z().ansehen.diashow && t.z().ansehen.angehalten);
    assert_eq!(t.z().ansehen.gross.as_ref(), Some(&reihe[0]));
    t.taste(Key::Escape);
    assert!(!t.z().ansehen.diashow);
    assert_eq!((t.ja(), t.z().ansicht), (4, Ansicht::Ansehen));
}
