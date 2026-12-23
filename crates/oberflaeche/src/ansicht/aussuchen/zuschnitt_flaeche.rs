//! Ausschnitt auf dem Foto (C28).

use egui::{Pos2, Rect, Ui};

use crate::ansicht::Blatt;

/// Platz: das Foto auf der Bühne.
pub fn zeichnen(_ui: &mut Ui, _blatt: &mut Blatt<'_>) {}

/// Ob an dieser Stelle eine Griffecke des Ausschnitts liegt. Ziehen und Zoomen macht die Karte.
pub fn griff(_ausschnitt: Rect, _ort: Pos2) -> bool {
    false
}
