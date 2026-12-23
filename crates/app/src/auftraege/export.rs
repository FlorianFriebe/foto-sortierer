//! Fertige Bilder an einen anderen Ort kopieren (D38).

use kern::auswahl::FotoId;

use super::Werkzeug;

pub fn exportieren(_fotos: &[FotoId], w: &mut Werkzeug<'_>) {
    w.fehlt("Exportieren");
}
