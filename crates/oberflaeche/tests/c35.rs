//! Vollansicht: nur das Foto, und trotzdem geht alles.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod programm;

use egui::{
    CursorIcon, Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, Pos2, Rect, TouchPhase,
    Vec2, pos2, vec2,
};
use kern::{
    auswahl::{Entscheidung, Lage},
    befehl::Befehl,
    einstellungen::{Doppeltippen, Uebergaenge},
    zustand::Werkzeug,
};
use oberflaeche::{ansicht::aussuchen::karte, kennung::aufgezeichnet};
use programm::{GROESSE, MITTE, Programm, knopf, taste};

/// Was zum Foto selbst gehört
const FOTO: [&str; 4] = ["karte", "karte auf", "foto", "crop"];

fn druecken(p: &mut Programm, key: Key) {
    p.bild(16.0, taste(key, Modifiers::NONE));
    p.bild(16.0, vec![]);
}

/// Offen, alles in Ruhe, die Maus steht auf dem Foto.
fn voll() -> Programm {
    let mut p = Programm::neu("aussuchen");
    p.ruhen();
    druecken(&mut p, Key::V);
    assert!(p.z.vollansicht);
    p.ruhen();
    p
}

/// Alle Kennungen im Fenster, die nicht zum Foto gehören.
fn sonst_noch(p: &Programm) -> Vec<String> {
    let fenster = |r: Rect| r.intersects(GROESSE);
    let alle = aufgezeichnet(&p.ctx).into_iter();
    alle.filter(|m| fenster(m.lage) && !FOTO.contains(&m.teil.as_ref()))
        .map(|m| m.teil.to_string())
        .collect()
}

fn regen(p: &mut Programm, ort: Pos2) {
    p.bild(16.0, vec![Event::PointerMoved(ort)]);
}

fn foto(p: &Programm) -> Rect {
    karte::lage(&p.ctx).unwrap().foto
}

fn nah(a: Rect, b: Rect) -> bool {
    (a.min - b.min).length() < 0.6 && (a.max - b.max).length() < 0.6
}

#[test]
fn nur_das_foto_ist_zu_sehen() {
    let mut p = Programm::neu("aussuchen");
    p.ruhen();
    let vorher = foto(&p);
    for teil in ["bar nav", "bar unten dock", "griff", "voll"] {
        assert!(sonst_noch(&p).iter().any(|t| t == teil), "{teil}");
    }
    let mut p = voll();
    assert_eq!(sonst_noch(&p), [""; 0]);
    let jetzt = foto(&p);
    assert!(jetzt.width() > vorher.width() + 100.0, "{vorher} {jetzt}");
    let platz = GROESSE.shrink(14.0);
    assert!(nah(jetzt, jetzt.intersect(platz)));
    assert!(
        (jetzt.width() - platz.width()).abs() < 0.6
            || (jetzt.height() - platz.height()).abs() < 0.6
    );

    // Zuschneiden ohne Leiste, dazu kommen nur die Linien auf dem Foto
    druecken(&mut p, Key::Z);
    p.ruhen();
    assert_eq!(p.z.werkzeug, Some(Werkzeug::Zuschnitt));
    let da = sonst_noch(&p);
    assert!(da.iter().all(|t| t == "strichgriff"), "{da:?}");
    // Anpassen und Text brauchen ihre Leiste
    for key in [Key::L, Key::T] {
        druecken(&mut p, key);
        p.ruhen();
        let da = sonst_noch(&p);
        assert!(da.iter().any(|t| t == "bar unten dock hoch"), "{da:?}");
        assert!(!da.iter().any(|t| t == "bar nav" || t == "griff"));
        assert!(foto(&p).bottom() < p.lage("bar unten dock hoch").unwrap().top());
        assert!(foto(&p).top() >= 13.9);
    }
}

#[test]
fn alles_gleitet_hinaus_und_wieder_herein() {
    let mut p = Programm::neu("aussuchen");
    p.ruhen();
    let teile = ["bar nav", "bar unten dock", "griff"];
    let ruhe = teile.map(|t| p.lage(t).unwrap());
    let klein = foto(&p);
    druecken(&mut p, Key::V);
    p.bild(100.0, vec![]);
    for (teil, vorher) in teile.into_iter().zip(ruhe) {
        let jetzt = p
            .lage(teil)
            .unwrap_or_else(|| panic!("{teil} ist sofort weg"));
        let weg = jetzt.top() - vorher.top();
        assert!(
            if teil == "bar nav" {
                weg < -1.0
            } else {
                weg > 1.0
            },
            "{teil}: {weg}"
        );
    }
    let unterwegs = foto(&p);
    p.ruhen();
    let gross = foto(&p);
    assert!(klein.width() < unterwegs.width() && unterwegs.width() < gross.width());
    assert!(teile.iter().all(|t| p.lage(t).is_none()));

    druecken(&mut p, Key::V);
    p.bild(100.0, vec![]);
    assert!(p.lage("griff").unwrap().top() > ruhe[2].top() + 1.0);
    p.ruhen();
    for (teil, vorher) in teile.into_iter().zip(ruhe) {
        assert!(nah(p.lage(teil).unwrap(), vorher), "{teil}");
    }
    assert!(nah(foto(&p), klein));

    // Mit einem Werkzeug war die Vorschauleiste schon fort, sie blitzt danach nicht auf
    for key in [Key::L, Key::V] {
        druecken(&mut p, key);
        p.ruhen();
    }
    druecken(&mut p, Key::Escape);
    assert!(p.z.vollansicht && p.z.werkzeug.is_none());
    assert!(p.lage("griff").is_none());
}

#[test]
fn ohne_uebergaenge_ist_sofort_nur_das_foto_da() {
    let mut p = Programm::neu("aussuchen");
    p.z.einstellungen.aussehen.uebergaenge = Uebergaenge::Aus;
    p.ruhen();
    druecken(&mut p, Key::V);
    assert_eq!(sonst_noch(&p), [""; 0]);
}

#[test]
fn der_knopf_erscheint_nur_bei_mausbewegung() {
    let mut p = voll();
    assert_eq!(p.zeiger, CursorIcon::None, "der Zeiger ist weg");
    regen(&mut p, MITTE + vec2(3.0, 0.0));
    assert_eq!(p.zeiger, CursorIcon::Grab);
    // Dieselbe Stelle noch einmal ist keine Bewegung
    p.bild(1500.0, vec![Event::PointerMoved(MITTE + vec2(3.0, 0.0))]);
    let lage = p.lage("voll").unwrap();
    assert!(nah(
        lage,
        Rect::from_min_size(pos2(1228.0, 18.0), Vec2::splat(34.0))
    ));
    let symbol = p.lage("symbol").unwrap();
    // So steht es in vollansicht-hell.json, dort samt 32 Punkten Titelleiste
    assert!(nah(
        symbol,
        Rect::from_min_size(pos2(1236.5, 26.5), Vec2::splat(17.0))
    ));
    p.bild(120.0, vec![]);
    assert_eq!(p.zeiger, CursorIcon::None);
    p.bild(250.0, vec![]);
    assert_eq!(sonst_noch(&p), [""; 0], "nach 1,6 s ist er weg");

    // Weg heißt: Dort lässt sich das Foto greifen, statt aus Versehen zurückzugehen
    let ort = lage.center();
    p.bild(16.0, vec![knopf(ort, true)]);
    p.bild(16.0, vec![knopf(ort, false)]);
    assert!(p.z.vollansicht);

    regen(&mut p, ort);
    p.bild(16.0, vec![]);
    p.bild(16.0, vec![knopf(ort, true)]);
    p.bild(16.0, vec![knopf(ort, false)]);
    p.bild(16.0, vec![]);
    assert!(!p.z.vollansicht, "der Knopf führt zurück");
}

#[test]
fn beim_wischen_weicht_der_knopf() {
    let mut p = voll();
    p.bild(16.0, vec![knopf(MITTE, true)]);
    for i in 1..=30 {
        regen(&mut p, MITTE + vec2(3.0 * i as f32, 0.0));
    }
    assert!(p.lage("voll").is_none());
    assert_eq!(p.zeiger, CursorIcon::Grabbing);
    p.bild(16.0, vec![knopf(MITTE + vec2(90.0, 0.0), false)]);
    assert!(p.entschieden().is_empty(), "zu kurz");
}

#[test]
fn tab_holt_den_knopf_ohne_maus_hervor() {
    let mut p = voll();
    druecken(&mut p, Key::Tab);
    p.ruhen();
    assert!(p.lage("voll").is_some());
    let foto = p.aktuell();
    druecken(&mut p, Key::ArrowRight);
    assert_eq!(p.auswahl().entscheidung(&foto), Some(Entscheidung::Ja));
    assert!(p.z.vollansicht);
    druecken(&mut p, Key::Enter);
    assert!(!p.z.vollansicht);
}

/// Der Zeiger bleibt, wo er etwas zeigt: beim Zuschneiden, und außerhalb des Fotos.
#[test]
fn beim_zuschneiden_bleibt_der_zeiger() {
    let mut p = voll();
    druecken(&mut p, Key::Z);
    p.ruhen();
    assert_eq!(p.zeiger, CursorIcon::Move);
    druecken(&mut p, Key::Escape);
    p.ruhen();
    assert_eq!(p.zeiger, CursorIcon::None);
    druecken(&mut p, Key::V);
    p.ruhen();
    assert_eq!(p.zeiger, CursorIcon::Grab, "danach wie immer");
}

#[test]
fn entscheiden_zuschneiden_rueckgaengig_und_esc() {
    let mut p = voll();
    let erstes = p.aktuell();
    // Wischen
    p.bild(16.0, vec![knopf(MITTE, true)]);
    for i in 1..=10 {
        regen(&mut p, MITTE + vec2(25.0 * i as f32, 0.0));
    }
    p.bild(16.0, vec![knopf(MITTE + vec2(250.0, 0.0), false)]);
    p.ruhen();
    assert_eq!(p.auswahl().entscheidung(&erstes), Some(Entscheidung::Ja));
    // Taste
    let zweites = p.aktuell();
    assert_ne!(erstes, zweites);
    druecken(&mut p, Key::ArrowLeft);
    p.ruhen();
    assert_eq!(p.auswahl().entscheidung(&zweites), Some(Entscheidung::Nein));
    for vorher in [&zweites, &erstes] {
        druecken(&mut p, Key::Backspace);
        p.ruhen();
        assert_eq!(p.aktuell(), *vorher);
        assert_eq!(p.auswahl().entscheidung(vorher), None);
    }
    assert!(p.z.vollansicht, "das alles geht, ohne sie zu verlassen");
    assert_eq!(sonst_noch(&p), [""; 0]);

    // Zuschneiden mit Doppeltippen, Rad und Pfeiltasten
    regen(&mut p, MITTE);
    for unten in [true, false, true, false] {
        p.bild(60.0, vec![knopf(MITTE, unten)]);
    }
    p.ruhen();
    assert_eq!(p.z.werkzeug, Some(Werkzeug::Zuschnitt));
    p.bild(16.0, vec![rad(vec2(0.0, 60.0))]);
    p.ruhen();
    let b = |p: &Programm| p.z.bearbeitung(p.auswahl(), &p.aktuell());
    assert!(b(&p).zoom > 1.1);
    let mitte = b(&p).mitte;
    druecken(&mut p, Key::ArrowUp);
    assert_ne!(b(&p).mitte, mitte);
    druecken(&mut p, Key::H);
    assert_eq!(b(&p).lage, Lage::Hochkant);

    druecken(&mut p, Key::Escape);
    assert!(
        p.z.werkzeug.is_none() && p.z.vollansicht,
        "erst das Werkzeug"
    );
    druecken(&mut p, Key::Escape);
    assert!(!p.z.vollansicht, "dann die Vollansicht");
}

/// Auch der Horizont geht ohne Leiste. Esc beendet erst das Zeichnen, dann Werkzeug und Vollansicht.
#[test]
fn horizont_zeichnen_ohne_leiste() {
    let mut p = voll();
    druecken(&mut p, Key::X);
    p.ruhen();
    assert_eq!(p.zeiger, CursorIcon::Crosshair);
    p.bild(16.0, vec![knopf(MITTE, true)]);
    for i in 1..=10 {
        regen(&mut p, MITTE + vec2(30.0, 2.0) * i as f32);
    }
    p.bild(16.0, vec![knopf(MITTE + vec2(300.0, 20.0), false)]);
    p.ruhen();
    let b = p.z.bearbeitung(p.auswahl(), &p.aktuell());
    assert!((b.begradigen + 3.8).abs() < 0.11, "{}", b.begradigen);
    druecken(&mut p, Key::X);
    let offen = |p: &Programm| (p.z.horizont, p.z.werkzeug.is_some(), p.z.vollansicht);
    for soll in [
        (true, true, true),
        (false, true, true),
        (false, false, true),
        (false, false, false),
    ] {
        assert_eq!(offen(&p), soll);
        druecken(&mut p, Key::Escape);
    }
}

fn rad(um: Vec2) -> Event {
    Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: um,
        phase: TouchPhase::Move,
        source: MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    }
}

/// Auch am äußersten Rand gilt das Touchpad dem Foto.
#[test]
fn touchpad_entscheidet_ueberall_im_fenster() {
    for ort in [pos2(640.0, 762.0), pos2(640.0, 4.0), pos2(640.0, 700.0)] {
        let mut p = voll();
        let foto = p.aktuell();
        regen(&mut p, ort);
        for _ in 0..12 {
            p.bild(16.0, vec![rad(vec2(-25.0, 0.0))]);
        }
        p.ruhen();
        assert!(p.auswahl().entscheidung(&foto).is_some(), "{ort}");
    }
}

/// Doppeltippen schaltet schon beim Drücken um. Das Foto wächst auch dann, statt zu springen.
#[test]
fn doppeltippen_laesst_das_foto_wachsen() {
    let mut p = Programm::neu("aussuchen");
    p.z.einstellungen.bedienung.doppeltippen = Doppeltippen::Vollansicht;
    p.ruhen();
    let klein = foto(&p);
    for unten in [true, false, true] {
        p.bild(60.0, vec![knopf(MITTE, unten)]);
    }
    p.bild(16.0, vec![]);
    assert!(p.z.vollansicht);
    p.bild(60.0, vec![]);
    let unterwegs = foto(&p);
    p.bild(16.0, vec![knopf(MITTE, false)]);
    p.ruhen();
    let gross = foto(&p);
    assert!(klein.width() < unterwegs.width() && unterwegs.width() < gross.width() - 1.0);
}

#[test]
fn am_ende_der_fotos_ist_die_vollansicht_zu() {
    let mut p = voll();
    let anzahl = p.z.fotos(p.auswahl()).len();
    for _ in 0..anzahl {
        p.tun(Befehl::Entscheiden(Entscheidung::Ja));
    }
    p.ruhen();
    assert!(p.z.aktuell().is_none() && !p.z.vollansicht);
    assert!(p.lage("bar nav").is_some());
}
