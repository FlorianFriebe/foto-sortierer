//! Startseite: einen Quellordner wiederfinden, der verschoben oder umbenannt ist.

use kern::auswahl::AuswahlId;
use kern::befehl::Befehl;
use rfd::FileDialog;

use super::Werkzeug;
use super::ordner::{DIALOG, Offen};

/// Fragt, wo der Quellordner `alt` dieser Auswahl jetzt liegt.
pub fn ersatz_suchen(auswahl: AuswahlId, alt: String, w: &Werkzeug<'_>) {
    let Some(offen) = Offen::neu(&DIALOG) else {
        return;
    };
    w.rueckweg.im_hintergrund(move |weg| {
        let _offen = offen;
        let dialog = FileDialog::new().set_title(format!("Wo liegt jetzt {alt}?"));
        if let Some(neu) = dialog.pick_folder() {
            weg.befehl(Befehl::OrdnerErsetzen { auswahl, alt, neu });
        }
    });
}
