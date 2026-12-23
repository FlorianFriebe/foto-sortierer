//! Leiste für den Text (C32): fünf feste Spalten.

pub mod farbe;
pub mod hintergrund;
pub mod inhalt;
pub mod platz;
pub mod schrift;
pub mod stile;
pub mod textbox;

use egui::{Rect, Ui, pos2, vec2};

use crate::ansicht::{Blatt, an};

/// Linke Kante und Breite jeder Spalte im Werkzeugfeld
const SPALTEN: [(f32, f32); 5] = [
    (14.0, 236.0),
    (266.0, 152.0),
    (434.0, 160.0),
    (610.0, 152.0),
    (778.0, 96.0),
];
const OBEN: f32 = 12.0;

/// Platz: im Werkzeugfeld der unteren Leiste, 888 × 176.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let feld = ui.max_rect();
    let spalten = [
        inhalt::zeichnen,
        schrift::zeichnen,
        hintergrund::zeichnen,
        textbox::zeichnen,
        platz::zeichnen,
    ];
    for ((links, breite), spalte) in SPALTEN.into_iter().zip(spalten) {
        let ecke = feld.min + vec2(links, OBEN);
        let lage = Rect::from_min_max(ecke, pos2(ecke.x + breite, feld.bottom() - OBEN));
        an(ui, lage, blatt, spalte);
    }
}
