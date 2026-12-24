//! Vollansicht im ganzen Programm: entscheiden, zuschneiden, zurücknehmen, bis in die Datei.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod programm;

use eframe::egui::{Event, Key, vec2};
use kern::{befehl::Hinweis, zustand::Werkzeug};
use oberflaeche::kennung;
use programm::{FOTO, GROSS, Test, gezeigter_teil, nah};

/// Mehrere Sekunden lang geschieht nichts, auch die Meldung ist danach fort.
fn stille(t: &mut Test) {
    for _ in 0..5 {
        t.ruhen();
    }
}

/// Außer dem Foto ist nichts zu sehen. Beim Zuschneiden gehören die Hilfslinien dazu.
#[track_caller]
fn nur_das_foto(t: &Test) {
    let fenster = eframe::egui::Rect::from_min_size(Default::default(), GROSS);
    let sonst: Vec<_> = kennung::aufgezeichnet(&t.h.ctx)
        .into_iter()
        .filter(|m| m.lage.intersects(fenster))
        .map(|m| m.teil.to_string())
        .filter(|teil| {
            !["karte", "karte auf", "foto", "crop", "strichgriff"].contains(&teil.as_str())
        })
        .collect();
    assert!(sonst.is_empty(), "{sonst:?}");
}

#[test]
fn in_der_vollansicht_entscheiden_zuschneiden_und_zuruecknehmen() {
    let mut t = Test::mit_messfotos("c35");
    let originale = t.originale();
    t.klick("voll");
    assert!(t.z().vollansicht);
    assert_eq!(t.p().hinweise.last(), Some(&Hinweis::Vollansicht));
    assert!(t.sichtbar("Nur dein Foto. Esc oder V bringt dich zurück."));
    t.schuss_jetzt("meldung");
    stille(&mut t);
    nur_das_foto(&t);
    t.schuss("nur-das-foto");

    // Zuschneiden ohne Leiste: Rad zum Vergrößern, dann ziehen
    t.taste(Key::Z);
    stille(&mut t);
    nur_das_foto(&t);
    for _ in 0..3 {
        t.rad(FOTO, vec2(0.0, 2.0), Default::default());
    }
    t.ruhen();
    t.ziehen(FOTO, vec2(120.0, 60.0));
    let los = FOTO + vec2(120.0, 60.0);
    t.knopf(los, eframe::egui::PointerButton::Primary, false);
    t.ruhen();
    let bearbeitet = t.bearbeitung();
    assert!(bearbeitet.zoom > 1.05 && bearbeitet.mitte != [0.5; 2]);
    let hell = t.heller_teil();
    t.schuss("zuschnitt");

    // Esc verlässt erst das Werkzeug, dann die Vollansicht
    t.taste(Key::Escape);
    assert!(t.z().werkzeug.is_none() && t.z().vollansicht);

    // Ja mit der Taste, das fertige Bild zeigt den hellen Teil
    t.taste(Key::ArrowRight);
    assert_eq!((t.ja(), t.aktuell()), (1, "IMG_2"));
    assert!(t.z().vollansicht);
    t.bis("fertiges Bild", |t| t.ziel().len() == 1);
    let daten = t.ziel().into_values().next().unwrap();
    let datei = image::load_from_memory(&daten).unwrap().into_rgb8();
    nah(&gezeigter_teil(&datei), &hell, 0.01);

    // Nein durch Wischen, dann beides zurück
    t.geladen();
    t.ziehen(FOTO, vec2(-260.0, 0.0));
    let los = FOTO + vec2(-260.0, 0.0);
    t.knopf(los, eframe::egui::PointerButton::Primary, false);
    t.ruhen();
    assert_eq!((t.ja(), t.aktuell()), (1, "IMG_3"));
    t.taste(Key::Backspace);
    assert_eq!((t.ja(), t.aktuell()), (1, "IMG_2"));
    t.ja_zuruecknehmen(&bearbeitet);
    t.bis("Bild wieder fort", |t| t.ziel().is_empty());
    assert!(t.z().vollansicht);
    stille(&mut t);
    nur_das_foto(&t);

    t.taste(Key::Escape);
    assert!(!t.z().vollansicht);
    t.ruhen();
    assert!(t.ort("voll").is_some() && t.ort("griff").is_some());
    assert_eq!(t.originale(), originale);
}

/// Anpassen und Text bringen ihre Leiste mit. Der kleine Knopf erscheint mit der Maus und führt zurück.
#[test]
fn anpassen_und_text_mit_leiste_und_der_kleine_knopf_fuehrt_zurueck() {
    let mut t = Test::mit_messfotos("c35-knopf");
    t.taste(Key::V);
    stille(&mut t);
    assert!(t.ort("voll").is_none());
    for (taste, was) in [(Key::L, "anpassen"), (Key::T, "text")] {
        t.taste(taste);
        assert!(t.ort("bar unten dock hoch").is_some() && t.ort("bar nav").is_none());
        t.schuss(was);
    }
    t.taste(Key::Escape);
    stille(&mut t);
    nur_das_foto(&t);
    t.h.event(Event::PointerMoved(FOTO + vec2(20.0, 0.0)));
    t.ruhen();
    t.schuss_jetzt("knopf");
    t.klick("voll");
    assert!(!t.z().vollansicht && t.z().werkzeug != Some(Werkzeug::Zuschnitt));
}
