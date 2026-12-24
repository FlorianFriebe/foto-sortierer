//! Bereich „Neue Auswahlen“ (E43).

use egui::Ui;

use super::zeilen::eigene;
use crate::ansicht::Blatt;

/// Platz: rechts neben der Navigation, rollt.
pub fn zeichnen(ui: &mut Ui, _blatt: &mut Blatt<'_>) {
    let text = "Hier stellst du bald ein, womit neue Auswahlen beginnen.";
    eigene(ui, "Kommt noch", text, |_| {});
}
