//! Aussuchen (B24): das Foto auf der Bühne, darum herum Leisten und Hinweise.

pub mod abschluss;
pub mod anpassen;
pub mod hilfslinien;
pub mod hinweise;
pub mod horizont;
pub mod karte;
pub mod kopf;
pub mod leiste;
pub mod ordnerliste;
pub mod text;
pub mod voll;
pub mod vorschau;
pub mod zuschnitt;
pub mod zuschnitt_flaeche;

use egui::Ui;
use kern::zustand::Werkzeug;

use crate::ansicht::Blatt;

/// Platz: das ganze Fenster. Die Lage der Teile zueinander kommt mit B24 und B25.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    if blatt.z.aktuell().is_none() {
        return abschluss::zeichnen(ui, blatt);
    }
    karte::zeichnen(ui, blatt);
    if blatt.z.werkzeug == Some(Werkzeug::Zuschnitt) {
        zuschnitt_flaeche::zeichnen(ui, blatt);
        hilfslinien::zeichnen(ui, blatt);
        horizont::zeichnen(ui, blatt);
    }
    if blatt.z.vollansicht {
        voll::zeichnen(ui, blatt);
    } else {
        hinweise::zeichnen(ui, blatt);
        vorschau::zeichnen(ui, blatt);
    }
    leiste::zeichnen(ui, blatt);
}
