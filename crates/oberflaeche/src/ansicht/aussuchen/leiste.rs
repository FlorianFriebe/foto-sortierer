//! Untere Leiste mit dem offenen Werkzeug (B25).

use egui::Ui;
use kern::zustand::Werkzeug;

use super::{anpassen, text, zuschnitt};
use crate::ansicht::Blatt;

/// Höchstens so breit, auch im großen Fenster
pub const BREITE: f32 = 904.0;

/// Höhe mit dem offenen Werkzeug.
pub const fn hoehe(werkzeug: Option<Werkzeug>) -> f32 {
    match werkzeug {
        None => 70.0,
        Some(Werkzeug::Zuschnitt | Werkzeug::Anpassen) => 196.0,
        Some(Werkzeug::Text) => 254.0,
    }
}

/// Platz: unten, höchstens 904 breit. Ein Werkzeug öffnet sich darin über den Knöpfen.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    match blatt.z.werkzeug {
        // In der Vollansicht wird ohne Leiste zugeschnitten
        Some(Werkzeug::Zuschnitt) if blatt.z.vollansicht => {}
        Some(Werkzeug::Zuschnitt) => zuschnitt::zeichnen(ui, blatt),
        Some(Werkzeug::Anpassen) => anpassen::zeichnen(ui, blatt),
        Some(Werkzeug::Text) => text::zeichnen(ui, blatt),
        None => {}
    }
}
