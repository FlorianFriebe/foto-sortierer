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

use egui::{Rect, Ui, pos2, vec2};
use kern::zustand::{Werkzeug, Zustand};

use crate::ansicht::{Blatt, an};

/// Abstand der Leisten zueinander und zum Rand
const LUFT: f32 = 14.0;

/// Wo die Teile liegen. Sie hängen nur vom Fenster und vom Zustand ab, nicht voneinander.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flaechen {
    /// Platz für das Foto. Es liegt in der Mitte und füllt ihn, ohne seine Form zu ändern.
    pub foto: Rect,
    /// Griff und Vorschauleiste, ganze Breite
    pub vorschau: Rect,
    /// untere Leiste
    pub leiste: Rect,
}

impl Flaechen {
    pub fn neu(z: &Zustand, fenster: Rect) -> Self {
        let breite = leiste::BREITE.min(fenster.width() - 2.0 * LUFT);
        let unten = fenster.bottom() - LUFT;
        let leiste = Rect::from_min_max(
            pos2(
                fenster.center().x - breite / 2.0,
                unten - leiste::hoehe(z.werkzeug),
            ),
            pos2(fenster.center().x + breite / 2.0, unten),
        );
        let aussehen = &z.einstellungen.aussehen;
        let streifen = if z.werkzeug.is_some() || z.vollansicht {
            0.0
        } else if aussehen.vorschauleiste {
            aussehen.vorschau_hoehe + 36.0
        } else {
            18.0
        };
        let vorschau = Rect::from_min_max(
            pos2(fenster.left(), leiste.top() - LUFT - streifen),
            pos2(fenster.right(), leiste.top()),
        );
        let foto = if z.vollansicht && matches!(z.werkzeug, None | Some(Werkzeug::Zuschnitt)) {
            fenster.shrink(LUFT)
        } else {
            let oben = if z.vollansicht { LUFT } else { 76.0 };
            Rect::from_min_max(
                fenster.min + vec2(36.0, oben),
                pos2(fenster.right() - 36.0, vorschau.top()),
            )
        };
        Self {
            foto,
            vorschau,
            leiste,
        }
    }
}

/// Platz: das ganze Fenster.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let ganz = ui.max_rect();
    karte::wechsel(ui, blatt);
    if blatt.z.aktuell().is_none() {
        return abschluss::zeichnen(ui, blatt);
    }
    let flaechen = Flaechen::neu(blatt.z, ganz);
    an(ui, flaechen.foto, blatt, karte::zeichnen);
    if let Some(karte) = karte::lage(ui.ctx()) {
        // Auch danach noch, bis der dunkle Rand ausgeblendet ist
        an(ui, karte.foto, blatt, zuschnitt_flaeche::zeichnen);
        if blatt.z.werkzeug == Some(Werkzeug::Zuschnitt) {
            an(ui, karte.ausschnitt, blatt, hilfslinien::zeichnen);
            an(ui, karte.foto, blatt, horizont::zeichnen);
        }
    }
    if blatt.z.werkzeug == Some(Werkzeug::Text) {
        an(ui, flaechen.foto, blatt, text::platz::ziehen);
    }
    if blatt.z.vollansicht {
        voll::zeichnen(ui, blatt);
    } else {
        an(ui, flaechen.foto, blatt, hinweise::zeichnen);
        if blatt.z.werkzeug.is_none() {
            an(ui, flaechen.vorschau, blatt, vorschau::zeichnen);
        }
    }
    an(ui, flaechen.leiste, blatt, leiste::zeichnen);
}
