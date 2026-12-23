//! Hilfslinien im Ausschnitt. Drittel und Raster (C28), die übrigen Arten und Lagen folgen (C29).

use egui::{Color32, Rect, Ui, epaint::RectShape, vec2};
use kern::auswahl::LinienArt;

use super::karte;
use crate::{
    ansicht::Blatt,
    kennung::{Merkmal, melden},
};

/// Platz: der helle Ausschnitt.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let z = blatt.z;
    let (Some(g), Some((auswahl, foto))) =
        (karte::gezeichnet(ui.ctx()), z.aktiv().zip(z.aktuell()))
    else {
        return;
    };
    let felder = match z.bearbeitung(auswahl, foto).hilfslinie.art {
        LinienArt::Drittel if !z.original => 3,
        LinienArt::Raster if !z.original => 6,
        _ => return,
    };
    let farbe = Color32::from_white_alpha(0x73);
    let platz = g.ausschnitt;
    for i in 1..felder {
        let weg = platz.size() * (i as f32 / felder as f32);
        for linie in [
            Rect::from_min_size(platz.min + vec2(weg.x, 0.0), vec2(1.0, platz.height())),
            Rect::from_min_size(platz.min + vec2(0.0, weg.y), vec2(platz.width(), 1.0)),
        ] {
            let form = RectShape::filled(linie, 0.0, farbe.gamma_multiply(g.deckkraft));
            ui.painter().add(g.rechteck(form));
            melden(ui.ctx(), || Merkmal::neu("strichgriff", linie).grund(farbe));
        }
    }
}
