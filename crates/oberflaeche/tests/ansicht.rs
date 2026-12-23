//! Der Platz, den ein Teil einer Ansicht bekommt und meldet.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod programm;

use egui::{RawInput, Rect, Sense, pos2, vec2};
use oberflaeche::ansicht::{Blatt, an};
use programm::{GROESSE, Programm};

#[test]
fn an_gibt_die_belegte_flaeche_zurueck() {
    let mut p = Programm::neu("ordner-auswahl");
    let platz = Rect::from_min_size(pos2(868.0, 76.0), vec2(392.0, 500.0));
    let eingabe = RawInput {
        screen_rect: Some(GROESSE),
        ..Default::default()
    };
    let mut belegt = Vec::new();
    let mut aus = p.ctx.run_ui(eingabe, |ui| {
        let mut blatt = Blatt::neu(&p.z, &p.bilder, &mut p.fenster.fluege);
        // nach Inhalt, nichts, höher als der Platz
        for hoehe in [Some(120.0), None, Some(600.0)] {
            let lage = an(ui, platz, &mut blatt, |ui, _| {
                if let Some(hoehe) = hoehe {
                    ui.allocate_exact_size(vec2(392.0, hoehe), Sense::hover());
                }
            });
            belegt.push(lage);
        }
    });
    aus.textures_delta.clear();
    let erwartet = [(392.0, 120.0), (0.0, 0.0), (392.0, 600.0)]
        .map(|(breite, hoehe)| Rect::from_min_size(platz.min, vec2(breite, hoehe)));
    assert_eq!(belegt, erwartet);
}
