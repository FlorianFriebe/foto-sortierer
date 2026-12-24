//! Ausschnitt auf dem Foto: greifen, ziehen, zoomen. Und die Datei zeigt genau den hellen Teil.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod grafik;
mod programm;

use egui::{
    CursorIcon, Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2,
    RawInput, Rect, TouchDeviceId, TouchId, TouchPhase, Vec2, accesskit, pos2, vec2,
};
use egui_kittest::Harness;
use image::{RgbImage, imageops};
use kern::{
    anwenden::anwenden,
    auswahl::{Bearbeitung, Entscheidung, Hilfslinie, Lage, LinienArt},
    befehl::Befehl,
    einstellungen::{Doppeltippen, Uebergaenge},
    rahmen::ausgabe,
    zuschnitt,
    zustand::{Werkzeug, Zustand},
};
use oberflaeche::{
    ansicht::aussuchen::karte,
    bilder::{Bilder, Fassung},
    kennung::{Merkmal, aufgezeichnet},
    rahmen::Fenster,
};
use programm::{MITTE, Programm, beispiel, knopf, taste};

/// Das kleinste Fenster ohne Titelleiste
const KLEIN: Rect = Rect {
    min: Pos2::ZERO,
    max: pos2(980.0, 588.0),
};

// ---------- Hilfen ----------

/// Zuschnitt offen, alles in Ruhe.
fn offen() -> Programm {
    let mut p = Programm::neu("aussuchen");
    p.tun(Befehl::WerkzeugOeffnen(Werkzeug::Zuschnitt));
    p.ruhen();
    p
}

/// Offen und so weit vergrößert, dass sich der Ausschnitt in beide Richtungen schieben lässt.
fn offen_mit_zoom(zoom: f32) -> Programm {
    let mut p = offen();
    p.tun(Befehl::ZoomSetzen(zoom));
    p.ruhen();
    p
}

fn bearbeitung(z: &Zustand) -> Bearbeitung {
    z.bearbeitung(z.aktiv().unwrap(), z.aktuell().unwrap())
}

fn lage(p: &Programm) -> karte::Lage {
    karte::lage(&p.ctx).unwrap()
}

/// Hilfslinien auf dem Foto. Ebenso heißen die Griffe der Regler, die haben eine andere Farbe.
fn linien(p: &Programm) -> Vec<Merkmal> {
    let farbe = Some(egui::Color32::from_white_alpha(0x73));
    let mut alle = aufgezeichnet(&p.ctx);
    alle.retain(|m| m.teil == "strichgriff" && m.grund == farbe);
    alle
}

fn rad(um: Vec2, modifiers: Modifiers) -> Event {
    Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: um,
        phase: TouchPhase::Move,
        source: MouseWheelSource::Wheel,
        modifiers,
    }
}

/// Ein Finger auf dem Bildschirm. Den ersten meldet das Fenster zusätzlich als Maus.
fn finger(nummer: u64, phase: TouchPhase, pos: Pos2) -> Vec<Event> {
    let mut alle = vec![Event::Touch {
        device_id: TouchDeviceId(1),
        id: TouchId(nummer),
        phase,
        pos,
        force: None,
    }];
    if nummer == 1 {
        alle.push(Event::PointerMoved(pos));
        match phase {
            TouchPhase::Start => alle.push(knopf(pos, true)),
            TouchPhase::Move => {}
            _ => alle.extend([knopf(pos, false), Event::PointerGone]),
        }
    }
    alle
}

/// Drückt, zieht in Schritten und lässt los.
fn ziehen(p: &mut Programm, von: Pos2, um: Vec2) {
    p.bild(500.0, vec![Event::PointerMoved(von)]);
    p.bild(16.0, vec![knopf(von, true)]);
    halten_und_ziehen(p, von, um);
}

/// Der Rest eines Zugs, wenn der Knopf schon unten ist.
fn halten_und_ziehen(p: &mut Programm, von: Pos2, um: Vec2) {
    for i in 1..=8 {
        let ort = von + um * (i as f32 / 8.0);
        p.bild(16.0, vec![Event::PointerMoved(ort)]);
    }
    p.bild(16.0, vec![knopf(von + um, false)]);
    p.ruhen();
}

/// Tippt einmal und drückt gleich wieder, ohne loszulassen.
fn doppeltippen_und_halten(p: &mut Programm, ort: Pos2) {
    p.bild(500.0, vec![Event::PointerMoved(ort)]);
    p.bild(60.0, vec![knopf(ort, true)]);
    p.bild(60.0, vec![knopf(ort, false)]);
    p.bild(60.0, vec![knopf(ort, true)]);
    p.bild(16.0, vec![]);
}

fn doppeltippen(p: &mut Programm, ort: Pos2) {
    doppeltippen_und_halten(p, ort);
    p.bild(60.0, vec![knopf(ort, false)]);
    p.ruhen();
}

fn im_foto(p: &Programm) {
    let l = lage(p);
    assert!(l.foto.expand(0.05).contains_rect(l.ausschnitt), "{l:?}");
    let b = bearbeitung(&p.z);
    assert!((1.0..=8.0).contains(&b.zoom), "{}", b.zoom);
    assert!(b.mitte.iter().all(|m| (0.0..=1.0).contains(m)), "{b:?}");
}

fn nah(a: f32, b: f32, grenze: f32) -> bool {
    (a - b).abs() <= grenze
}

// ---------- Jeder Weg führt zum selben Wert ----------

#[test]
fn jeder_weg_zum_zoom_endet_beim_selben_ausschnitt() {
    type Weg = (&'static str, fn() -> Programm);
    let wege: [Weg; 7] = [
        ("Regler", || offen_mit_zoom(2.0)),
        ("Ecke", || {
            let mut p = offen();
            let r = lage(&p).ausschnitt;
            let von = r.right_bottom() - vec2(5.0, 5.0);
            ziehen(&mut p, von, (r.center() - von) / 2.0);
            p
        }),
        ("Doppeltippen und halten an der Ecke", || {
            let mut p = Programm::neu("aussuchen");
            p.ruhen();
            let r = lage(&p).foto;
            let von = r.left_top() + r.size() * 0.1;
            doppeltippen_und_halten(&mut p, von);
            halten_und_ziehen(&mut p, von, (r.center() - von) / 2.0);
            p
        }),
        ("Mausrad", || {
            let mut p = offen();
            for _ in 0..4 {
                let um = vec2(0.0, 2.0_f32.ln() / 0.004 / 4.0);
                p.bild(16.0, vec![rad(um, Modifiers::NONE)]);
            }
            p.ruhen();
            p
        }),
        ("Strg und Mausrad, öffnet auch", || {
            let mut p = Programm::neu("aussuchen");
            p.ruhen();
            for _ in 0..4 {
                let um = vec2(0.0, 2.0_f32.ln() / 0.0015 / 4.0);
                p.bild(16.0, vec![rad(um, Modifiers::CTRL)]);
            }
            p.ruhen();
            p
        }),
        ("zwei Finger, öffnet auch", || {
            let mut p = Programm::neu("aussuchen");
            p.ruhen();
            let (a, b) = (MITTE - vec2(60.0, 0.0), MITTE + vec2(60.0, 0.0));
            p.bild(16.0, finger(1, TouchPhase::Start, a));
            p.bild(16.0, finger(2, TouchPhase::Start, b));
            for i in 1..=6 {
                let weg = vec2(10.0 * i as f32, 0.0);
                let mut beide = finger(1, TouchPhase::Move, a - weg);
                beide.extend(finger(2, TouchPhase::Move, b + weg));
                p.bild(16.0, beide);
            }
            p.bild(16.0, finger(2, TouchPhase::End, b + vec2(60.0, 0.0)));
            p.bild(16.0, finger(1, TouchPhase::End, a - vec2(60.0, 0.0)));
            p.ruhen();
            p
        }),
        ("Taste +, dann der Rest mit dem Regler", || {
            let mut p = offen();
            for _ in 0..4 {
                p.bild(16.0, taste(Key::Plus, Modifiers::NONE));
            }
            assert!(nah(bearbeitung(&p.z).zoom, 1.15_f32.powi(4), 1e-3));
            p.tun(Befehl::ZoomMal(2.0 / 1.15_f32.powi(4)));
            p.ruhen();
            p
        }),
    ];
    let soll = lage(&wege[0].1()).ausschnitt;
    for (name, weg) in wege {
        let p = weg();
        assert_eq!(p.z.werkzeug, Some(Werkzeug::Zuschnitt), "{name}");
        let b = bearbeitung(&p.z);
        assert!(nah(b.zoom, 2.0, 0.01), "{name}: {}", b.zoom);
        assert_eq!(b.mitte, [0.5; 2], "{name}");
        let ist = lage(&p).ausschnitt;
        assert!(
            ist.min.distance(soll.min) < 2.0,
            "{name}: {ist} statt {soll}"
        );
        assert!(p.entschieden().is_empty() || p.entschieden() == offen().entschieden());
    }
}

#[test]
fn minus_macht_plus_rueckgaengig_und_bleibt_in_den_grenzen() {
    let mut p = offen();
    for _ in 0..3 {
        p.bild(16.0, taste(Key::Plus, Modifiers::NONE));
    }
    for _ in 0..3 {
        p.bild(16.0, taste(Key::Minus, Modifiers::NONE));
    }
    assert!(nah(bearbeitung(&p.z).zoom, 1.0, 1e-4));
    for _ in 0..30 {
        p.bild(16.0, taste(Key::Plus, Modifiers::NONE));
    }
    assert_eq!(bearbeitung(&p.z).zoom, 8.0);
    // Die Taste wirkt sofort, ohne auf einen Übergang zu warten
    let vorher = lage(&p).ausschnitt;
    p.bild(16.0, taste(Key::Minus, Modifiers::NONE));
    p.bild(16.0, vec![]);
    let gleich = lage(&p).ausschnitt;
    assert!(nah(gleich.width(), vorher.width() * 1.15, 0.1));
    for _ in 0..40 {
        p.bild(16.0, taste(Key::Minus, Modifiers::NONE));
    }
    assert_eq!(bearbeitung(&p.z).zoom, 1.0);
}

#[test]
fn jeder_weg_zum_verschieben_endet_beim_selben_ausschnitt() {
    let um = vec2(-60.0, 40.0);
    type Weg = (&'static str, fn(Vec2) -> Programm);
    let wege: [Weg; 4] = [
        ("Maus", |um| {
            let mut p = offen_mit_zoom(2.0);
            ziehen(&mut p, MITTE, um);
            p
        }),
        ("Finger", |um| {
            let mut p = offen_mit_zoom(2.0);
            p.bild(500.0, finger(1, TouchPhase::Start, MITTE));
            for i in 1..=4 {
                let ort = MITTE + um * (i as f32 / 4.0);
                p.bild(16.0, finger(1, TouchPhase::Move, ort));
            }
            p.bild(16.0, finger(1, TouchPhase::End, MITTE + um));
            p.ruhen();
            p
        }),
        ("Doppeltippen und halten", |um| {
            let mut p = Programm::neu("aussuchen");
            p.tun(Befehl::ZoomSetzen(2.0));
            p.ruhen();
            doppeltippen_und_halten(&mut p, MITTE);
            halten_und_ziehen(&mut p, MITTE, um);
            p
        }),
        ("Tasten", |_| {
            let mut p = offen_mit_zoom(2.0);
            for _ in 0..3 {
                p.bild(16.0, taste(Key::ArrowLeft, Modifiers::SHIFT));
            }
            for _ in 0..2 {
                p.bild(16.0, taste(Key::ArrowDown, Modifiers::NONE));
            }
            p.ruhen();
            p
        }),
    ];
    let von = lage(&offen_mit_zoom(2.0)).ausschnitt;
    let mut mitten = Vec::new();
    for (name, weg) in wege {
        let p = weg(um);
        let ist = lage(&p).ausschnitt;
        let soll = von.translate(um);
        assert!(
            ist.min.distance(soll.min) < 0.1,
            "{name}: {ist} statt {soll}"
        );
        assert!(
            ist.max.distance(soll.max) < 0.1,
            "{name}: {ist} statt {soll}"
        );
        mitten.push(bearbeitung(&p.z).mitte);
        im_foto(&p);
    }
    for m in &mitten {
        assert!(nah(m[0], mitten[0][0], 1e-3) && nah(m[1], mitten[0][1], 1e-3));
    }
}

// ---------- Tasten ----------

#[test]
fn pfeile_allein_entscheiden_und_verschieben_nur_im_zuschnitt() {
    let mut p = offen_mit_zoom(2.0);
    let foto = p.aktuell();
    p.bild(16.0, taste(Key::ArrowRight, Modifiers::SHIFT));
    p.bild(16.0, taste(Key::ArrowUp, Modifiers::NONE));
    assert_eq!(p.aktuell(), foto, "verschoben, nicht entschieden");
    let mitte = bearbeitung(&p.z).mitte;
    assert!(mitte[0] > 0.5 && mitte[1] < 0.5, "{mitte:?}");
    p.bild(16.0, taste(Key::ArrowRight, Modifiers::NONE));
    assert_eq!(p.auswahl().entscheidung(&foto), Some(Entscheidung::Ja));

    let mut p = Programm::neu("aussuchen");
    p.tun(Befehl::ZoomSetzen(2.0));
    p.bild(16.0, taste(Key::ArrowUp, Modifiers::NONE));
    assert_eq!(bearbeitung(&p.z).mitte, [0.5; 2], "Zuschnitt ist zu");
}

#[test]
fn auch_kleine_schritte_kommen_von_der_mitte_weg() {
    // Achtfach vergrößert ist ein Schritt kleiner als das Einrasten beim Ziehen
    let mut p = offen_mit_zoom(8.0);
    let vorher = lage(&p).ausschnitt;
    p.bild(16.0, taste(Key::ArrowLeft, Modifiers::SHIFT));
    p.ruhen();
    let um = lage(&p).ausschnitt.min - vorher.min;
    assert!(nah(um.x, -20.0, 0.1) && nah(um.y, 0.0, 0.1), "{um:?}");
    p.bild(16.0, taste(Key::ArrowRight, Modifiers::SHIFT));
    assert!(nah(bearbeitung(&p.z).mitte[0], 0.5, 1e-4));
    // Am Rand ist Schluss
    for _ in 0..60 {
        p.bild(16.0, taste(Key::ArrowUp, Modifiers::NONE));
        im_foto(&p);
    }
    assert_eq!(bearbeitung(&p.z).mitte[1], 0.0);
}

#[test]
fn eigene_taste_geht_vor() {
    let mut p = offen_mit_zoom(2.0);
    let tasten = &mut p.z.einstellungen.tasten;
    tasten.insert("ganz".into(), vec!["↑".into()]);
    p.bild(16.0, taste(Key::ArrowUp, Modifiers::NONE));
    assert_eq!(bearbeitung(&p.z).lage, Lage::Ganz);
}

// ---------- Öffnen, schließen, greifen ----------

#[test]
fn doppeltippen_oeffnet_und_schliesst() {
    let mut p = Programm::neu("aussuchen");
    p.ruhen();
    doppeltippen(&mut p, MITTE);
    assert_eq!(p.z.werkzeug, Some(Werkzeug::Zuschnitt));
    assert_eq!(bearbeitung(&p.z).zoom, 1.0, "ohne Ziehen bleibt der Zoom");
    let crop = |p: &Programm| {
        let teile = aufgezeichnet(&p.ctx);
        teile.iter().filter(|m| m.teil == "crop").count()
    };
    assert_eq!(crop(&p), 3, "einer hinten, einer vorn und der Knopf");
    doppeltippen(&mut p, MITTE);
    assert_eq!(p.z.werkzeug, None);
    let l = lage(&p);
    assert_eq!(l.foto, l.ausschnitt);
}

#[test]
fn doppeltippen_und_halten_vergroessert_mindestens_auf_125() {
    let mut p = Programm::neu("aussuchen");
    p.ruhen();
    doppeltippen_und_halten(&mut p, MITTE);
    // In einem einzigen Bild weit gezogen: Es verschiebt trotzdem gleich mit
    let um = vec2(30.0, 0.0);
    p.bild(16.0, vec![Event::PointerMoved(MITTE + um)]);
    p.bild(16.0, vec![knopf(MITTE + um, false)]);
    p.ruhen();
    let b = bearbeitung(&p.z);
    assert_eq!(b.zoom, 1.25);
    let l = lage(&p);
    let weg = l.ausschnitt.center().x - l.foto.center().x;
    assert!(nah(weg, 30.0, 0.1), "{weg}");
    im_foto(&p);
}

#[test]
fn einstellung_vollansicht_oeffnet_keinen_zuschnitt() {
    let mut p = Programm::neu("aussuchen");
    p.z.einstellungen.bedienung.doppeltippen = Doppeltippen::Vollansicht;
    p.ruhen();
    doppeltippen(&mut p, MITTE);
    assert_eq!(p.z.werkzeug, None);
    assert!(p.z.vollansicht);
}

#[test]
fn ja_und_nein_gelten_auch_im_zuschnitt() {
    for bleibt in [true, false] {
        let mut p = offen_mit_zoom(2.0);
        p.z.einstellungen.bedienung.zuschnitt_offen_lassen = bleibt;
        let foto = p.aktuell();
        p.bild(16.0, taste(Key::ArrowRight, Modifiers::NONE));
        assert_eq!(p.auswahl().entscheidung(&foto), Some(Entscheidung::Ja));
        assert_eq!(p.z.werkzeug.is_some(), bleibt);
        assert_eq!(
            p.auswahl().fotos[&foto]
                .bearbeitung
                .as_ref()
                .map(|b| b.zoom),
            Some(2.0)
        );
        p.ruhen();
        // Das nächste Foto bringt seinen eigenen Ausschnitt mit
        let l = lage(&p);
        assert_eq!(l.foto != l.ausschnitt, bleibt, "{l:?}");
        assert_ne!(p.aktuell(), foto);
        im_foto(&p);
        let zweites = p.aktuell();
        p.bild(16.0, taste(Key::ArrowLeft, Modifiers::NONE));
        assert_eq!(p.auswahl().entscheidung(&zweites), Some(Entscheidung::Nein));
    }
}

#[test]
fn seitlich_wischen_nimmt_den_ausschnitt_mit() {
    let mut p = offen_mit_zoom(2.0);
    let vorher = p.lage("strichgriff").unwrap();
    p.bild(16.0, vec![rad(vec2(80.0, 0.0), Modifiers::NONE)]);
    p.bild(16.0, vec![]);
    let nachher = p.lage("strichgriff").unwrap();
    assert!(nah(nachher.min.x - vorher.min.x, 80.0, 0.1));
    let foto = p.aktuell();
    p.bild(16.0, vec![rad(vec2(150.0, 0.0), Modifiers::NONE)]);
    assert_eq!(p.auswahl().entscheidung(&foto), Some(Entscheidung::Ja));
}

#[test]
fn vorher_zeigt_das_ganze_foto_ohne_ecken() {
    let mut p = offen_mit_zoom(2.0);
    let ecke = lage(&p).ausschnitt.right_bottom();
    p.tun(Befehl::VorherZeigen(true));
    p.ruhen();
    let l = lage(&p);
    assert_eq!(l.foto, l.ausschnitt);
    assert!(linien(&p).is_empty());
    // Wo eben eine Ecke lag, ändert Ziehen den Zoom nicht
    ziehen(&mut p, ecke, vec2(-40.0, -30.0));
    assert_eq!(bearbeitung(&p.z).zoom, 2.0);
}

/// Vorher wanderte der Ausschnitt weiter, ohne dass man es sah.
#[test]
fn vorher_endet_sobald_sich_der_ausschnitt_aendert() {
    type Eingabe = (&'static str, fn(&mut Programm));
    let eingaben: [Eingabe; 6] = [
        ("Ziehen", |p| ziehen(p, MITTE, vec2(60.0, 30.0))),
        ("Mausrad", |p| {
            p.bild(16.0, vec![rad(vec2(0.0, 60.0), Modifiers::NONE)]);
        }),
        ("Pfeil hoch", |p| {
            p.bild(16.0, taste(Key::ArrowUp, Modifiers::NONE));
        }),
        ("+", |p| {
            p.bild(16.0, taste(Key::Plus, Modifiers::NONE));
        }),
        ("−", |p| {
            p.bild(16.0, taste(Key::Minus, Modifiers::NONE));
        }),
        ("0", |p| {
            p.bild(16.0, taste(Key::Num0, Modifiers::NONE));
        }),
    ];
    for (name, eingeben) in eingaben {
        let mut p = offen_mit_zoom(2.0);
        p.bild(16.0, taste(Key::O, Modifiers::NONE));
        p.ruhen();
        assert!(p.z.original && p.lage("vorh").is_some(), "{name}");
        let vorher = bearbeitung(&p.z);
        eingeben(&mut p);
        p.ruhen();
        assert_ne!(bearbeitung(&p.z), vorher, "{name} wirkt sofort");
        assert!(!p.z.original && p.lage("vorh").is_none(), "{name}");
        let l = lage(&p);
        assert_ne!(l.foto, l.ausschnitt, "{name}: der Rahmen ist wieder da");
    }
}

/// Mit Esc, erst „Vorher“, dann der Zuschnitt.
#[test]
fn esc_beendet_erst_vorher() {
    for offen in [true, false] {
        let mut p = Programm::neu("aussuchen");
        if offen {
            p.bild(16.0, taste(Key::Z, Modifiers::NONE));
        }
        p.bild(16.0, taste(Key::O, Modifiers::NONE));
        p.ruhen();
        assert!(p.lage("vorh").is_some());
        p.bild(16.0, taste(Key::Escape, Modifiers::NONE));
        p.ruhen();
        assert!(!p.z.original && p.lage("vorh").is_none());
        assert_eq!(p.z.werkzeug.is_some(), offen);
        p.bild(16.0, taste(Key::Escape, Modifiers::NONE));
        assert_eq!(p.z.werkzeug, None);
    }
}

/// Zurücksetzen und Zurücknehmen entscheiden nichts, auch nicht an einem behaltenen Foto.
#[test]
fn zuruecksetzen_und_strg_z_lassen_das_foto_liegen() {
    let mut p = Programm::neu("aussuchen");
    let foto = p.aktuell();
    p.tun(Befehl::Entscheiden(Entscheidung::Ja));
    p.tun(Befehl::FotoZeigen(foto.clone()));
    p.tun(Befehl::WerkzeugOeffnen(Werkzeug::Zuschnitt));
    p.tun(Befehl::ZoomSetzen(2.5));
    p.ruhen();
    p.z.einstellungen.aussehen.uebergaenge = Uebergaenge::Lebhaft;
    let vorher = bearbeitung(&p.z);
    for (key, modifiers, zurueck) in [
        (Key::Num0, Modifiers::NONE, false),
        (Key::Z, Modifiers::COMMAND, true),
        (Key::Num0, Modifiers::NONE, false),
        (Key::Backspace, Modifiers::NONE, true),
    ] {
        p.bild(16.0, taste(key, modifiers));
        assert_eq!(bearbeitung(&p.z) == vorher, zurueck, "{key:?}");
        for _ in 0..10 {
            p.bild(16.0, vec![]);
            assert_eq!(karte::gewischt(&p.ctx), 0.0, "{key:?}");
            assert!(p.lage("karte auf").is_some(), "{key:?}");
        }
        assert_eq!(p.aktuell(), foto);
        assert_eq!(p.z.werkzeug, Some(Werkzeug::Zuschnitt));
    }
}

#[test]
fn hilfslinien_drittel_und_raster() {
    let mut p = offen();
    for (art, anzahl) in [
        (LinienArt::Drittel, 4),
        (LinienArt::Raster, 10),
        (LinienArt::Aus, 0),
    ] {
        p.tun(Befehl::HilfslinieSetzen(Hilfslinie { art, drehung: 0 }));
        p.ruhen();
        let hell = lage(&p).ausschnitt.expand(1.0);
        let linien = linien(&p);
        assert_eq!(linien.len(), anzahl);
        assert!(linien.iter().all(|l| hell.contains_rect(l.lage)));
    }
}

/// Den Knopf „Eigenes“ prüft c29.rs. Das Maß steht in zuschnitt-eigenes-hell.
#[test]
fn eigenes_format_liegt_wie_in_der_vorlage() {
    let mut p = offen();
    p.tun(Befehl::FormSetzen(Some([7.0, 5.0])));
    p.ruhen();
    let soll = Rect::from_min_size(pos2(312.4, 108.0 - 32.0), vec2(655.2, 468.0));
    let ist = lage(&p).ausschnitt;
    assert!(
        ist.min.distance(soll.min) < 1.0 && ist.max.distance(soll.max) < 1.0,
        "{ist}"
    );
}

// ---------- Der Ausschnitt verlässt nie das Foto ----------

#[test]
fn ausschnitt_verlaesst_nie_das_foto() {
    let mut p = offen();
    let mut zufall = 7_u32;
    let mut zahl = |bis: u32| {
        zufall = zufall.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (zufall >> 16) % bis
    };
    for _ in 0..250 {
        let ort = pos2(zahl(1280) as f32, zahl(768) as f32);
        let r = lage(&p).ausschnitt;
        let ecke = [
            r.left_top(),
            r.right_top(),
            r.right_bottom(),
            r.left_bottom(),
        ];
        match zahl(8) {
            nr @ 0..=2 => {
                let von = if nr == 0 {
                    r.center()
                } else {
                    ecke[zahl(4) as usize]
                };
                p.bild(500.0, vec![Event::PointerMoved(von)]);
                p.bild(16.0, vec![knopf(von, true)]);
                for t in [0.3, 1.0] {
                    p.bild(16.0, vec![Event::PointerMoved(von + (ort - von) * t)]);
                    im_foto(&p);
                }
                p.bild(16.0, vec![knopf(ort, false)]);
            }
            3 => {
                let um = vec2(0.0, zahl(400) as f32 - 200.0);
                p.bild(200.0, vec![Event::PointerMoved(MITTE)]);
                p.bild(16.0, vec![rad(um, Modifiers::NONE)]);
            }
            4 => {
                let pfeil = [Key::ArrowUp, Key::ArrowDown][zahl(2) as usize];
                p.bild(16.0, taste(pfeil, Modifiers::NONE));
            }
            5 => drop(p.bild(16.0, taste(Key::R, Modifiers::NONE))),
            6 => drop(p.bild(16.0, taste(Key::H, Modifiers::NONE))),
            _ => p.tun(Befehl::BegradigenSetzen(zahl(90) as f32 - 45.0)),
        }
        // Auch unterwegs, während es sich noch bewegt
        for _ in 0..3 {
            p.bild(40.0, vec![]);
            im_foto(&p);
        }
        p.tun(Befehl::WerkzeugOeffnen(Werkzeug::Zuschnitt));
    }
}

// ---------- Zeiger, Namen, kleines Fenster ----------

/// Ein Bild in dieser Größe samt allem, was Windows davon erfährt.
fn ausgabe_von(p: &mut Programm, fenster: Rect, events: Vec<Event>) -> egui::PlatformOutput {
    p.ctx.enable_accesskit();
    p.ms += 16.0;
    let eingabe = RawInput {
        screen_rect: Some(fenster),
        time: Some(p.ms / 1000.0),
        events,
        ..Default::default()
    };
    let (f, z, bilder) = (&mut p.fenster, &p.z, &p.bilder);
    let mut befehle = Vec::new();
    let mut aus = p
        .ctx
        .run_ui(eingabe, |ui| befehle = f.zeichnen(ui, z, bilder));
    aus.textures_delta.clear();
    for befehl in befehle {
        p.tun(befehl);
    }
    aus.platform_output
}

#[test]
fn zeiger_zeigt_was_ziehen_bewirkt() {
    let mut p = offen_mit_zoom(2.0);
    let r = lage(&p).ausschnitt;
    for (ort, soll) in [
        (r.left_top(), CursorIcon::ResizeNwSe),
        (r.right_top() + vec2(10.0, -10.0), CursorIcon::ResizeNeSw),
        (r.right_bottom() - vec2(25.0, 25.0), CursorIcon::ResizeNwSe),
        (r.left_bottom(), CursorIcon::ResizeNeSw),
        (r.center(), CursorIcon::Move),
    ] {
        for _ in 0..2 {
            ausgabe_von(&mut p, programm::GROESSE, vec![Event::PointerMoved(ort)]);
        }
        let aus = ausgabe_von(&mut p, programm::GROESSE, vec![]);
        assert_eq!(aus.cursor_icon, soll, "{ort}");
    }
}

#[test]
fn ausschnitt_und_ecken_haben_namen() {
    let mut p = offen_mit_zoom(2.5);
    let aus = ausgabe_von(&mut p, programm::GROESSE, vec![]);
    let knoten: Vec<(accesskit::NodeId, accesskit::Node)> = aus.accesskit_update.unwrap().nodes;
    let name = |teil: &str| {
        let hier = knoten.iter().find(|(_, k)| k.author_id() == Some(teil));
        hier.and_then(|(_, k)| k.label().map(str::to_owned))
    };
    let ausschnitt = name("ausschnitt").unwrap();
    assert!(
        ausschnitt.starts_with("Ausschnitt, 2,5-fach"),
        "{ausschnitt}"
    );
    assert_eq!(name("ecke-nw").as_deref(), Some("Ecke links oben"));
    assert_eq!(name("ecke-so").as_deref(), Some("Ecke rechts unten"));
}

#[test]
fn im_kleinsten_fenster_geht_alles() {
    let mut p = offen();
    p.z.einstellungen.aussehen.uebergaenge = Uebergaenge::Aus;
    let klein = |p: &mut Programm, events| drop(ausgabe_von(p, KLEIN, events));
    for _ in 0..4 {
        klein(&mut p, vec![]);
    }
    let l = lage(&p);
    let leiste = p.lage("bar unten dock hoch").unwrap();
    assert!(KLEIN.contains_rect(l.foto) && !l.foto.intersects(leiste));
    // Achtfach vergrößert bleibt neben den Ecken Platz zum Verschieben
    p.tun(Befehl::ZoomSetzen(8.0));
    klein(&mut p, vec![]);
    let ort = lage(&p).ausschnitt.center();
    klein(&mut p, vec![Event::PointerMoved(ort)]);
    klein(&mut p, vec![knopf(ort, true)]);
    klein(&mut p, vec![Event::PointerMoved(ort + vec2(50.0, 20.0))]);
    klein(&mut p, vec![knopf(ort + vec2(50.0, 20.0), false)]);
    klein(&mut p, vec![]);
    assert_eq!(bearbeitung(&p.z).zoom, 8.0);
    let um = lage(&p).ausschnitt.center() - ort;
    assert!(nah(um.x, 50.0, 0.1) && nah(um.y, 20.0, 0.1), "{um:?}");
    im_foto(&p);
}

#[test]
fn rechte_maustaste_verschiebt_nichts() {
    let mut p = offen_mit_zoom(2.0);
    let rechts = |pressed| Event::PointerButton {
        pos: MITTE,
        button: PointerButton::Secondary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    p.bild(16.0, vec![rechts(true)]);
    p.bild(16.0, vec![Event::PointerMoved(MITTE + vec2(50.0, 0.0))]);
    p.bild(16.0, vec![rechts(false)]);
    assert_eq!(bearbeitung(&p.z).mitte, [0.5; 2]);
}

// ---------- Die Datei zeigt genau den hellen Teil ----------

type App = (Fenster, Zustand, Bilder);

/// Mittlere Abweichung je Farbwert zwischen dem Fenster ab `ort` und `soll` mal `hell`, ohne den
/// Rahmen am Rand und ohne die Winkel in den Ecken.
fn abweichung(fenster: &RgbImage, ort: (i32, i32), soll: &RgbImage) -> f32 {
    let (b, h) = soll.dimensions();
    let (mut summe, mut anzahl) = (0.0, 0.0);
    for (x, y, punkt) in soll.enumerate_pixels() {
        let rand = x.min(b - 1 - x).min(y).min(h - 1 - y);
        let in_ecke = x.min(b - 1 - x) < 30 && y.min(h - 1 - y) < 30;
        if rand < 6 || in_ecke {
            continue;
        }
        let ist = fenster.get_pixel((ort.0 + x as i32) as u32, (ort.1 + y as i32) as u32);
        for i in 0..3 {
            summe += (f32::from(ist[i]) - f32::from(punkt[i])).abs();
            anzahl += 1.0;
        }
    }
    summe / anzahl
}

#[test]
fn datei_zeigt_genau_den_hellen_teil() {
    let ohne = Hilfslinie {
        art: LinienArt::Aus,
        drehung: 0,
    };
    let quer = Bearbeitung {
        hilfslinie: ohne,
        ..Bearbeitung::default()
    };
    let faelle = [
        quer.clone(),
        Bearbeitung {
            zoom: 2.3,
            mitte: [0.15, 0.8],
            ..quer.clone()
        },
        Bearbeitung {
            lage: Lage::Hochkant,
            mitte: [0.7, 0.5],
            ..quer.clone()
        },
        Bearbeitung {
            drehung: 1,
            zoom: 1.5,
            mitte: [0.3, 0.9],
            ..quer.clone()
        },
        Bearbeitung {
            begradigen: -8.0,
            zoom: 1.4,
            mitte: [0.9, 0.2],
            ..quer
        },
    ];
    let nummer = 1;
    let foto = beispiel::foto(nummer);
    let groesse = (foto.breite, foto.hoehe);
    let kein_leser = |_: &[u8], _: u64| Err(bild::laden::Fremdfehler::KeinLeser);
    let geladen = bild::laden::laden(
        &beispiel::bilddatei(nummer),
        bild::laden::Bedarf::Voll,
        &kein_leser,
    )
    .unwrap();
    for (nr, b) in faelle.into_iter().enumerate() {
        let mut z = beispiel::ausgang("aussuchen").unwrap().zustand;
        z.einstellungen.aussehen.uebergaenge = Uebergaenge::Aus;
        for befehl in [
            Befehl::FotoZeigen(foto.id.clone()),
            Befehl::WerkzeugOeffnen(Werkzeug::Zuschnitt),
            Befehl::LageSetzen(b.lage),
            Befehl::Drehen(b.drehung as i8),
            Befehl::BegradigenSetzen(b.begradigen),
            Befehl::ZoomSetzen(b.zoom),
            Befehl::MitteSetzen(b.mitte),
            Befehl::HilfslinieSetzen(ohne),
        ] {
            let zeit = z.jetzt;
            drop(anwenden(&mut z, befehl, zeit));
        }
        assert_eq!(bearbeitung(&z), b, "Fall {nr}");
        let rahmen = z.aktiv().unwrap().rahmen.clone();
        let app: App = (Fenster::neu(false), z, Bilder::default());
        let mut fenster = Harness::builder()
            .with_size(programm::GROESSE.size())
            .with_context_setup(|ctx| oberflaeche::einrichten(ctx, Default::default()))
            .renderer(grafik::rechner())
            .build_ui_state(
                |ui, (fenster, z, bilder): &mut App| {
                    drop(fenster.zeichnen(ui, z, bilder));
                    if beispiel::nachladen(ui.ctx(), bilder) {
                        ui.ctx().request_repaint();
                    }
                },
                app,
            );
        fenster.run();
        assert!(fenster.state().2.da(&foto.id, Fassung::Klein));
        let karte::Lage {
            foto: ganz,
            ausschnitt,
        } = karte::lage(&fenster.ctx).unwrap();
        let gezeigt = image::DynamicImage::ImageRgba8(fenster.render().unwrap()).into_rgb8();
        assert_eq!(gezeigt.width(), 1280, "ein Punkt ist ein Pixel");

        // So wird das Bild gespeichert: rechnen, als JPEG packen. Danach wieder gelesen.
        let schnitt = zuschnitt::lage(groesse, &b, &rahmen);
        let datei = bild::rechnen::rechnen_aus(
            &geladen.bild,
            groesse,
            &b,
            &rahmen,
            ausgabe(&schnitt, groesse, &rahmen, false),
        );
        let packen = bild::schreiben::Packen {
            qualitaet: 95,
            hoechstens: None,
            aufnahme: foto.zeit,
        };
        let datei = bild::schreiben::packen(&datei, &packen).unwrap().daten;
        let datei = image::load_from_memory(&datei).unwrap().into_rgb8();
        let auf = |r: Rect| (r.width().round() as u32, r.height().round() as u32);
        let (breite, hoehe) = auf(ausschnitt);
        let datei = imageops::resize(&datei, breite, hoehe, imageops::FilterType::Triangle);
        let ort = (
            ausschnitt.min.x.round() as i32,
            ausschnitt.min.y.round() as i32,
        );
        let hier = abweichung(&gezeigt, ort, &datei);
        assert!(hier < 6.0, "Fall {nr}: {hier}");
        // Und zwar genau dieser Teil: Verschoben passt es schlechter
        for (x, y) in [(3, 0), (-3, 0), (0, 3), (0, -3)] {
            let daneben = abweichung(&gezeigt, (ort.0 + x, ort.1 + y), &datei);
            assert!(
                daneben > hier * 1.2,
                "Fall {nr}, {x} {y}: {daneben} und {hier}"
            );
        }

        // Daneben liegt dasselbe Foto, 62 % dunkler
        let alles = Bearbeitung {
            form: Some([3.0, 2.0]),
            lage: if schnitt.foto < 1.0 {
                Lage::Hochkant
            } else {
                Lage::Quer
            },
            zoom: 1.0,
            ..b
        };
        let alles = bild::rechnen::rechnen_aus(&geladen.bild, groesse, &alles, &rahmen, auf(ganz));
        let (mut summe, mut anzahl) = (0.0, 0.0);
        for (x, y, punkt) in alles.enumerate_pixels() {
            let ort = ganz.min + vec2(x as f32 + 0.5, y as f32 + 0.5);
            if ausschnitt.expand(3.0).contains(ort) || !ganz.shrink(3.0).contains(ort) {
                continue;
            }
            let ist = gezeigt.get_pixel(ort.x as u32, ort.y as u32);
            for i in 0..3 {
                summe += (f32::from(ist[i]) - f32::from(punkt[i]) * 0.38).abs();
                anzahl += 1.0;
            }
        }
        assert!(anzahl > 1000.0, "Fall {nr}");
        assert!(summe / anzahl < 4.0, "Fall {nr}: {}", summe / anzahl);
    }
}
