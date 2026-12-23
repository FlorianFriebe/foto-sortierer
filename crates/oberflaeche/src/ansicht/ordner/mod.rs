//! Ordner und Angaben zur Auswahl (B20): links Kacheln und Zeitraum, rechts Karte und Summe.

pub mod ablage;
pub mod auswahl;
pub mod kacheln;
pub mod karte;
pub mod qualitaet;
pub mod rahmen;
pub mod vorlage;
pub mod zeitraum;

use egui::{Rect, Ui, pos2, vec2};

use crate::ansicht::{Blatt, an};

const OBEN: f32 = 76.0;
const LINKS: f32 = 32.0;
const RECHTS: f32 = 20.0;
const LUECKE: f32 = 34.0;
/// Breite der Karte
const KARTE: f32 = 392.0;

/// Platz: das ganze Fenster. Rollen und die Lage untereinander kommen mit B20.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let ganz = ui.max_rect();
    let karte = Rect::from_min_max(
        pos2(ganz.right() - RECHTS - KARTE, ganz.top() + OBEN),
        ganz.max,
    );
    let links = Rect::from_min_max(
        ganz.min + vec2(LINKS, OBEN),
        pos2(karte.left() - LUECKE, ganz.bottom()),
    );
    an(ui, links, blatt, |ui, blatt| {
        kacheln::zeichnen(ui, blatt);
        zeitraum::zeichnen(ui, blatt);
    });
    an(ui, karte, blatt, karte::zeichnen);
}
