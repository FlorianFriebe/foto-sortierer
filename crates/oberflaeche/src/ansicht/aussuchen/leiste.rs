//! Untere Leiste mit dem offenen Werkzeug (B25).

use egui::Ui;
use kern::zustand::Werkzeug;

use super::{anpassen, text, zuschnitt};
use crate::ansicht::Blatt;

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
