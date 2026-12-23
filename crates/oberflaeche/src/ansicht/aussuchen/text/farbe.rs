//! Farbauswahl (C34). Schrift und Hintergrund öffnen sie in einem Aufklappfeld am linken Rand.

use egui::Ui;
use kern::auswahl::Farbe;

use crate::ansicht::Blatt;

/// Inhalt des Aufklappfelds. Zurück kommt die neue Farbe, sobald sie sich ändert.
pub fn waehlen(_ui: &mut Ui, _blatt: &mut Blatt<'_>, _farbe: Farbe) -> Option<Farbe> {
    None
}
