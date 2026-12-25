//! Bereich „Über das Programm“ (E44).

use egui::Ui;

use super::zeilen::eigene;
use crate::ansicht::Blatt;

/// Platz: rechts neben der Navigation, rollt.
pub fn zeichnen(ui: &mut Ui, _blatt: &mut Blatt<'_>) {
    let text = "Hier findest du bald Updates, die Verknüpfung und Hilfe bei Problemen.";
    eigene(ui, "Kommt noch", text, |_| {});
}
