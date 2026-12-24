//! B21 im Ordnerfenster, mit echten Maus- und Tastaturereignissen und den Namen aus AccessKit.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

#[path = "referenz/beispiel.rs"]
#[allow(dead_code, reason = "nicht jede Prüfung braucht alles")]
mod beispiel;

use chrono::NaiveDate;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use kern::{
    anwenden,
    auswahl::{Zeitraum, ZeitraumArt},
    zustand::{Ansicht, Dabei, Zustand},
};
use oberflaeche::{
    bilder::Bilder,
    kennung::{aufgezeichnet, aufzeichnen},
    rahmen::Fenster,
};

type Probe = Harness<'static, Zustand>;

fn probe() -> Probe {
    let mut fenster = Fenster::neu(false);
    let mut bilder = Bilder::default();
    let z = beispiel::ausgang("ordner-auswahl").unwrap().zustand;
    let mut p = Harness::builder()
        .with_size([1280.0, 768.0])
        .with_step_dt(0.05)
        .with_max_steps(80)
        .with_context_setup(|ctx| {
            oberflaeche::einrichten(ctx, Default::default());
            aufzeichnen(ctx);
        })
        .build_ui_state(
            move |ui, z: &mut Zustand| {
                for befehl in fenster.zeichnen(ui, z, &bilder) {
                    drop(anwenden(z, befehl, z.jetzt));
                    ui.ctx().request_repaint();
                }
                if beispiel::nachladen(ui.ctx(), &mut bilder) {
                    ui.ctx().request_repaint();
                }
            },
            z,
        );
    p.run();
    p
}

fn zeit(p: &Probe) -> Zeitraum {
    assert_eq!(p.state().ansicht, Ansicht::Ordner);
    p.state().aktiv().unwrap().zeitraum
}

fn sichtbar(p: &Probe, text: &str) {
    let texte: Vec<_> = aufgezeichnet(&p.ctx)
        .into_iter()
        .filter_map(|m| m.text.map(|t| t.text))
        .collect();
    assert!(
        texte.iter().any(|t| t.contains(text)),
        "„{text}“ fehlt in {texte:?}"
    );
}

fn klick(p: &mut Probe, name: &str) {
    p.get_by_label(name).click();
    p.run();
}

fn taste(p: &mut Probe, key: Key) {
    p.key_press(key);
    p.run();
}

const JULI: &str = "Juli 2025, 6 Fotos";
const SEPTEMBER: &str = "September 2025, 2 Fotos";

#[test]
fn drei_monate_in_beiden_richtungen_und_einzelner_monat() {
    let mut p = probe();
    for (von, bis) in [(JULI, SEPTEMBER), (SEPTEMBER, JULI)] {
        let start = p.get_by_label(von).rect().center();
        let ende = p.get_by_label(bis).rect().center();
        let maus = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        p.hover_at(start);
        p.event(maus(start, true));
        p.step();
        p.hover_at(ende);
        p.step();
        assert_eq!(zeit(&p).art, ZeitraumArt::Alle);
        p.event(maus(ende, false));
        p.run();
        assert_eq!(zeit(&p).art, ZeitraumArt::Eigener);
        assert_eq!(zeit(&p).von, NaiveDate::from_ymd_opt(2025, 7, 1));
        assert_eq!(zeit(&p).bis, NaiveDate::from_ymd_opt(2025, 9, 30));
        sichtbar(&p, "8 von 11 Fotos");
        sichtbar(&p, "2 von 3 Fotos im Zeitraum");
        sichtbar(&p, "3 Ordner, 8 Fotos im Zeitraum");
        klick(&mut p, "Alle");
    }
    klick(&mut p, JULI);
    assert_eq!(zeit(&p).art, ZeitraumArt::Monat);
    sichtbar(&p, "6 von 11 Fotos");
    sichtbar(&p, "3 Ordner, 6 Fotos im Zeitraum");
}

#[test]
fn ohne_datum_nur_unter_alle_und_ueberschneidungen_nur_einmal() {
    let mut p = probe();
    let ordner = p.state().aktiv().unwrap().ordner.clone();
    let fotos = p.state_mut().bestand.get_mut(&ordner[0].pfad).unwrap();
    fotos[0].aufnahme_bekannt = false;
    let ohne = fotos[0].id.clone();
    let doppelt = fotos[1].clone();
    p.state_mut()
        .bestand
        .get_mut(&ordner[1].pfad)
        .unwrap()
        .push(doppelt);
    p.run();
    sichtbar(&p, "11 von 11 Fotos");
    sichtbar(&p, "3 Ordner, 11 Fotos");
    klick(&mut p, "Juli 2025, 5 Fotos");
    sichtbar(&p, "5 von 11 Fotos");
    sichtbar(&p, "5 von 6 Fotos im Zeitraum");
    sichtbar(&p, "3 Ordner, 5 Fotos im Zeitraum");
    sichtbar(&p, "1 Foto ohne Aufnahmedatum");
    let z = p.state();
    assert_eq!(z.dabei(z.aktiv().unwrap(), &ohne), Dabei::Nein);
    klick(&mut p, "Alle");
    let z = p.state();
    assert_eq!(z.dabei(z.aktiv().unwrap(), &ohne), Dabei::Ja);
}

#[test]
fn jahre_und_monate_mit_der_tastatur() {
    let mut p = probe();
    p.get_by_label("Letztes Jahr").focus();
    p.run();
    taste(&mut p, Key::Enter);
    sichtbar(&p, "9 von 11 Fotos");
    taste(&mut p, Key::Tab);
    taste(&mut p, Key::Space);
    assert_eq!(zeit(&p).art, ZeitraumArt::Jahr);
    taste(&mut p, Key::Tab);
    taste(&mut p, Key::Tab);
    taste(&mut p, Key::Tab);
    taste(&mut p, Key::Enter);
    taste(&mut p, Key::Home);
    taste(&mut p, Key::Enter);
    assert_eq!(zeit(&p).jahr, 2024);
    sichtbar(&p, "2 von 11 Fotos");
    p.get_by_label("Monat").focus();
    p.run();
    taste(&mut p, Key::Enter);
    taste(&mut p, Key::Tab);
    taste(&mut p, Key::Tab);
    assert!(
        p.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Monat")
            .is_focused()
    );
    taste(&mut p, Key::Enter);
    taste(&mut p, Key::ArrowDown);
    taste(&mut p, Key::Enter);
    assert_eq!(zeit(&p).monat, 8);
    sichtbar(&p, "1 von 11 Fotos");
}

#[test]
fn eigene_daten_tippen_und_beide_kalender_bedienen() {
    let mut p = probe();
    klick(&mut p, "Eigener");
    klick(&mut p, "Von");
    p.key_press_modifiers(Modifiers::COMMAND, Key::A);
    p.event(Event::Text("13.07.2025".into()));
    taste(&mut p, Key::Enter);
    assert_eq!(zeit(&p).von, NaiveDate::from_ymd_opt(2025, 7, 13));
    klick(&mut p, "Kalender für Bis");
    klick(&mut p, "Voriger Monat");
    klick(&mut p, "14. Juli 2025");
    assert_eq!(zeit(&p).bis, NaiveDate::from_ymd_opt(2025, 7, 14));
    sichtbar(&p, "4 von 11 Fotos");
    p.get_by_label("Kalender für Von").focus();
    p.run();
    taste(&mut p, Key::Enter);
    taste(&mut p, Key::ArrowRight);
    taste(&mut p, Key::Enter);
    assert_eq!(zeit(&p).von, zeit(&p).bis);
    sichtbar(&p, "3 von 11 Fotos");
}

#[test]
fn klein_und_viele_jahre_bis_zur_letzten_saeule() {
    let mut p = probe();
    let pfad = p.state().aktiv().unwrap().ordner[1].pfad.clone();
    p.state_mut().bestand.get_mut(&pfad).unwrap()[0].zeit =
        NaiveDate::from_ymd_opt(1980, 1, 1).unwrap().into();
    let klein = vec2(980.0, 588.0);
    p.set_size(klein);
    p.run();
    p.get_by_label("Aus welcher Zeit?").focus();
    p.run();
    assert!(p.get_by_label("Alle").is_focused());
    p.get_by_label("Januar 1980, 1 Foto").focus();
    p.run();
    assert!(p.get_by_label("Januar 1980, 1 Foto").is_focused());
    taste(&mut p, Key::End);
    assert!(p.get_by_label("Dezember 2025, 1 Foto").is_focused());
    taste(&mut p, Key::Enter);
    assert_eq!((zeit(&p).jahr, zeit(&p).monat), (2025, 12));
    let ende = p.get_by_label("Dezember 2025, 1 Foto").rect();
    assert!(ende.width() >= 20.0);
    let bild = Rect::from_min_size(Pos2::ZERO, klein);
    assert!(bild.contains_rect(ende), "{ende:?}");
    assert!(bild.contains_rect(p.get_by_label("Aussuchen starten").rect()));
    klick(&mut p, "Eigener");
    klick(&mut p, "Kalender für Bis");
    for name in [
        "Von",
        "Bis",
        "Voriger Monat",
        "Nächster Monat",
        "31. August 2025",
    ] {
        assert!(bild.contains_rect(p.get_by_label(name).rect()), "{name}");
    }
    taste(&mut p, Key::Escape);
    assert!(p.query_by_label("Voriger Monat").is_none());
}

#[test]
fn ohne_aufnahmedaten_bleibt_alle_erreichbar() {
    let mut p = probe();
    for foto in p.state_mut().bestand.values_mut().flatten() {
        foto.aufnahme_bekannt = false;
    }
    p.run();
    klick(&mut p, "Letztes Jahr");
    sichtbar(&p, "0 von 11 Fotos");
    sichtbar(&p, "11 Fotos ohne Aufnahmedatum");
    sichtbar(&p, "3 Ordner, 0 Fotos im Zeitraum");
    assert!(p.query_by_label(JULI).is_none());
    klick(&mut p, "Alle");
    sichtbar(&p, "3 Ordner, 11 Fotos");
}

#[test]
fn ungueltiger_tag_offene_grenze_und_schaltjahr() {
    let mut p = probe();
    klick(&mut p, "Eigener");
    let vorher = zeit(&p);
    klick(&mut p, "Bis");
    p.key_press_modifiers(Modifiers::COMMAND, Key::A);
    p.event(Event::Text("31.02.2025".into()));
    taste(&mut p, Key::Enter);
    assert_eq!(zeit(&p), vorher);
    klick(&mut p, "Bis");
    p.key_press_modifiers(Modifiers::COMMAND, Key::A);
    taste(&mut p, Key::Backspace);
    taste(&mut p, Key::Tab);
    assert_eq!(zeit(&p).bis, None);
    sichtbar(&p, "9 von 11 Fotos");
    klick(&mut p, "Von");
    p.key_press_modifiers(Modifiers::COMMAND, Key::A);
    p.event(Event::Text("29.02.2024".into()));
    taste(&mut p, Key::Enter);
    assert_eq!(zeit(&p).von, NaiveDate::from_ymd_opt(2024, 2, 29));
    klick(&mut p, "Kalender für Von");
    taste(&mut p, Key::ArrowRight);
    taste(&mut p, Key::Space);
    assert_eq!(zeit(&p).von, NaiveDate::from_ymd_opt(2024, 3, 1));
}

#[test]
fn listen_mit_maus_und_leerer_monat_per_taste() {
    use egui::accesskit::Role;
    let mut p = probe();
    klick(&mut p, "Monat");
    p.get_by_role_and_label(Role::ComboBox, "Monat").click();
    p.run();
    klick(&mut p, "September");
    sichtbar(&p, "2 von 11 Fotos");
    p.get_by_role_and_label(Role::ComboBox, "Jahr").click();
    p.run();
    klick(&mut p, "2024");
    sichtbar(&p, "0 von 11 Fotos");
    p.get_by_label("August 2024, 1 Foto").focus();
    p.run();
    taste(&mut p, Key::ArrowRight);
    taste(&mut p, Key::Space);
    assert_eq!((zeit(&p).jahr, zeit(&p).monat), (2024, 9));
    taste(&mut p, Key::ArrowLeft);
    taste(&mut p, Key::Enter);
    sichtbar(&p, "1 von 11 Fotos");
    // Eine Tab-Station für die ganze Reihe, auch wenn sie viele Jahre umfasst.
    taste(&mut p, Key::Tab);
    assert!(p.get_by_label("Auswahl").is_focused());
}

#[test]
fn mit_umschalt_ueber_drei_monate() {
    let mut p = probe();
    p.get_by_label(SEPTEMBER).focus();
    p.run();
    for _ in 0..2 {
        p.key_press_modifiers(Modifiers::SHIFT, Key::ArrowLeft);
        p.run();
    }
    assert_eq!(zeit(&p).art, ZeitraumArt::Eigener);
    assert_eq!(zeit(&p).von, NaiveDate::from_ymd_opt(2025, 7, 1));
    assert_eq!(zeit(&p).bis, NaiveDate::from_ymd_opt(2025, 9, 30));
    sichtbar(&p, "8 von 11 Fotos");
}
