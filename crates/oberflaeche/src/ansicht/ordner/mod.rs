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
/// Unter der Karte: Abstand 12, Summe 20,3, Abstand 8, Startknopf 56, Rand 16
const DARUNTER: f32 = 12.0 + 20.3 + 8.0 + 56.0 + 16.0;

/// Platz für die linke Seite und höchstens für die Karte.
fn plaetze(ganz: Rect) -> (Rect, Rect) {
    let oben = ganz.top() + OBEN;
    let karte = Rect::from_min_max(
        pos2(ganz.right() - RECHTS - KARTE, oben),
        pos2(ganz.right() - RECHTS, (ganz.bottom() - DARUNTER).max(oben)),
    );
    let links = Rect::from_min_max(
        ganz.min + vec2(LINKS, OBEN),
        pos2(karte.left() - LUECKE, ganz.bottom()),
    );
    (links, karte)
}

/// Platz: das ganze Fenster. Rollen und die Lage untereinander kommen mit B20.
///
/// Die Karte bleibt in ihrem Platz und wird nur so hoch wie ihr Inhalt. Summe und Startknopf
/// liegen unter der Fläche, die `an` für die Karte zurückgibt.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let (links, karte) = plaetze(ui.max_rect());
    an(ui, links, blatt, |ui, blatt| {
        kacheln::zeichnen(ui, blatt);
        zeitraum::zeichnen(ui, blatt);
    });
    an(ui, karte, blatt, karte::zeichnen);
}

#[cfg(test)]
mod tests {
    use egui::{Rect, pos2, vec2};

    use super::plaetze;

    /// Maße aus docs/design/zustaende. Dort zählt die Titelleiste mit 32 Punkten mit.
    #[test]
    fn unter_der_karte_bleibt_platz_fuer_summe_und_startknopf() {
        for (fenster, links, hoehe) in [
            // ordner-auswahl-klein: Die Karte füllt ihren Platz ganz aus
            (vec2(980.0, 620.0), 568.0, 399.7),
            // ordner-ablage-hell: ebenso, der höchste Reiter
            (vec2(1280.0, 800.0), 868.0, 579.7),
        ] {
            let ganz = Rect::from_min_max(pos2(0.0, 32.0), fenster.to_pos2());
            let (_, karte) = plaetze(ganz);
            assert_eq!(karte.min, pos2(links, 108.0));
            assert_eq!(karte.width(), 392.0);
            assert!((karte.height() - hoehe).abs() < 0.05, "{karte:?}");
        }
    }
}
