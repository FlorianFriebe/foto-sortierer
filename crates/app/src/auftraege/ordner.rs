//! Ordner aussuchen und im Explorer zeigen.

use std::path::Path;

use kern::befehl::{Befehl, Hinweis};
use rfd::FileDialog;

use super::Werkzeug;

/// Fotoordner aussuchen, auch mehrere zugleich (S1).
pub fn suchen(w: &Werkzeug<'_>) {
    w.rueckweg.im_hintergrund(|weg| {
        let dialog = FileDialog::new().set_title("Ordner mit Fotos wählen");
        if let Some(ordner) = dialog.pick_folders() {
            weg.befehl(Befehl::OrdnerHinzufuegen(ordner));
        }
    });
}

/// Zielordner aussuchen (N6). Der Dialog beginnt dort, wo die Bilder bisher hinkommen.
pub fn ziel_suchen(w: &Werkzeug<'_>) {
    let bisher = w.z.aktiv().map(|a| a.ablage.ort.clone());
    w.rueckweg.im_hintergrund(|weg| {
        let mut dialog = FileDialog::new().set_title("Ordner für die fertigen Bilder wählen");
        if let Some(bisher) = bisher.filter(|b| !b.is_empty()) {
            dialog = dialog.set_directory(bisher);
        }
        if let Some(ordner) = dialog.pick_folder() {
            let ordner = ordner.to_string_lossy().into_owned();
            weg.befehl(Befehl::ZielordnerSetzen(ordner));
        }
    });
}

/// Zeigt einen Ordner im Explorer (S54).
pub fn oeffnen(pfad: &str, w: &mut Werkzeug<'_>) {
    if let Err(fehler) = system::oeffnen::ordner(Path::new(pfad)) {
        w.hinweise
            .push(Hinweis::Fehler(format!("{pfad}: {fehler}")));
    }
}
