//! Ausschnitt auf dem Foto: Was du im Programm ziehst, zeigt die fertige Datei.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod programm;

use eframe::egui::{Key, Modifiers, PointerButton, vec2};
use kern::zustand::Werkzeug;
use programm::{FOTO, Test, gezeigter_teil, nah};

#[test]
fn gezogener_ausschnitt_kommt_in_die_datei_und_bleibt_bei_zurueck() {
    let mut t = Test::mit_messfotos("c28");
    let originale = t.originale();

    // Doppeltippen öffnet, das Rad vergrößert, Ziehen verschiebt.
    t.klick_auf(FOTO);
    t.klick_auf(FOTO);
    t.ruhen();
    let von_allein = t.heller_teil();
    t.schuss("offen");
    for _ in 0..3 {
        t.rad(FOTO, vec2(0.0, 1.0), Modifiers::NONE);
    }
    t.ruhen();
    let um = vec2(90.0, -40.0);
    t.ziehen(FOTO, um);
    t.knopf(FOTO + um, PointerButton::Primary, false);
    t.ruhen();
    t.schuss("gezogen");
    let hell = t.heller_teil();
    let breite = |teil: [f32; 4]| teil[2] - teil[0];
    assert!(breite(hell) < 0.9 * breite(von_allein), "{hell:?}");
    let bearbeitet = t.bearbeitung();
    assert!(bearbeitet.mitte[0] > 0.55 && bearbeitet.mitte[1] < 0.45);

    // Gesichert ist es schon vor der Entscheidung.
    t.neu_starten();
    assert_eq!(t.bearbeitung(), bearbeitet);
    let datei = t.ja_ergibt(None);
    nah(&gezeigter_teil(&datei), &hell, 0.01);

    // Zurück nimmt nur das Ja zurück, auch nach einem Neustart. Danach geht es dort weiter.
    t.neu_starten();
    t.ja_zuruecknehmen(&bearbeitet);
    t.taste(Key::Z);
    assert_eq!(t.z().werkzeug, Some(Werkzeug::Zuschnitt));
    nah(&t.heller_teil(), &hell, 0.002);
    t.taste(Key::Plus);
    t.taste(Key::Plus);
    let enger = t.heller_teil();
    assert!(breite(enger) < 0.9 * breite(hell), "{enger:?}");
    let datei = t.ja_ergibt(Some(&datei));
    nah(&gezeigter_teil(&datei), &enger, 0.01);
    assert_eq!(t.originale(), originale);
}
