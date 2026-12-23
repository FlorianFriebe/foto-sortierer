//! Startseite: einen Quellordner wiederfinden, der verschoben oder umbenannt ist.

use kern::auswahl::AuswahlId;
use kern::befehl::Befehl;
use rfd::FileDialog;

use super::Werkzeug;

/// Fragt, wo der Quellordner `alt` dieser Auswahl jetzt liegt.
pub fn ersatz_suchen(auswahl: AuswahlId, alt: String, w: &Werkzeug<'_>) {
    w.rueckweg.im_hintergrund(move |weg| {
        let dialog = FileDialog::new().set_title(format!("Wo liegt jetzt {alt}?"));
        if let Some(neu) = dialog.pick_folder() {
            weg.befehl(Befehl::OrdnerErsetzen { auswahl, alt, neu });
        }
    });
}
