//! Fertige Bilder ansehen (D38): Zeilen je Ordner, darunter die Leiste.

pub mod diashow;
pub mod export;
pub mod gross;
pub mod markieren;

use egui::Ui;

use crate::ansicht::Blatt;

/// Platz: das ganze Fenster.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    if !blatt.z.ansehen.markiert.is_empty() {
        markieren::zeichnen(ui, blatt);
    }
    export::zeichnen(ui, blatt);
}
