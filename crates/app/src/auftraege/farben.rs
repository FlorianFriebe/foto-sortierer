//! Farben des Fotos, das gerade dran ist, für die Farbauswahl (C34).

use bild::hauptfarben::hauptfarben;
use kern::zustand::{Werkzeug, Zustand};
use oberflaeche::bilder::Bilder;

use super::foto::als_foto;
use crate::arbeiter::Arbeiter;

/// Einmal je Bild, vor dem Zeichnen. Gerechnet wird je Foto nur einmal aus dem Vorschaubild, das
/// dauert unter einer Millisekunde.
pub fn vorbereiten(z: &Zustand, arbeiter: &Arbeiter, bilder: &mut Bilder) {
    if z.werkzeug != Some(Werkzeug::Text) {
        return;
    }
    let Some(foto) = z.aktuell().filter(|foto| bilder.farben(foto).is_none()) else {
        return;
    };
    if let Some(Ok(vorschau)) = arbeiter.vorschaubild(foto)
        && let Some(bild) = als_foto(vorschau)
    {
        bilder.farben_setzen(foto, hauptfarben(&bild));
    }
}
