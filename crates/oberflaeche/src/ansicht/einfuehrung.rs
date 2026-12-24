//! Einführung beim ersten Start (E42).

use egui::Ui;
use kern::zustand::Zustand;

use crate::ansicht::Blatt;

/// Bis E42 ist hier nichts zu sehen. Dann darf sie auch nichts sperren.
const GEBAUT: bool = false;

/// Liegt sie gerade über allem? Dann wirken die Gesten am Foto nicht.
pub fn offen(z: &Zustand) -> bool {
    GEBAUT && !z.einstellungen.einfuehrung_gesehen
}

/// Platz: das ganze Fenster.
pub fn zeichnen(_ui: &mut Ui, _blatt: &mut Blatt<'_>) {}
