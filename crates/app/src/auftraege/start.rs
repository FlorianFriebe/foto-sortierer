//! Aufträge der Startseite: fehlenden Quellordner für eine Auswahl neu suchen.

use kern::auswahl::AuswahlId;
use kern::befehl::Befehl;
use rfd::FileDialog;

use super::Werkzeug;

/// Sucht einen Ordner, der den fehlenden Quellordner `alt` in `auswahl` ersetzt.
pub fn ordner_ersetzen_suchen(auswahl: AuswahlId, alt: String, w: &Werkzeug<'_>) {
    w.rueckweg.im_hintergrund(move |weg| {
        let dialog = FileDialog::new().set_title("Fehlenden Ordner suchen");
        if let Some(neu) = dialog.pick_folder() {
            weg.befehl(Befehl::OrdnerErsetzen { auswahl, alt, neu });
        }
    });
}
