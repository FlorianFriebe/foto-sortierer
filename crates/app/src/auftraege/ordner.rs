//! Ordner aussuchen und im Explorer zeigen.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use ablage::ausgabe::probe;
use kern::auswahl::AuswahlId;
use kern::befehl::{Befehl, Hinweis, Meldung};
use rfd::FileDialog;

use super::Werkzeug;

/// Solange er lebt, geht kein zweiter Dialog auf, zum Beispiel bei einem Doppelklick.
pub(super) struct Offen(&'static AtomicBool);

impl Offen {
    pub(super) fn neu(offen: &'static AtomicBool) -> Option<Self> {
        (!offen.swap(true, Ordering::AcqRel)).then_some(Self(offen))
    }
}

impl Drop for Offen {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

pub(super) static DIALOG: AtomicBool = AtomicBool::new(false);

/// Fotoordner aussuchen, auch mehrere zugleich (S1).
pub fn suchen(w: &Werkzeug<'_>) {
    let Some(offen) = Offen::neu(&DIALOG) else {
        return;
    };
    w.rueckweg.im_hintergrund(move |weg| {
        let _offen = offen;
        let dialog = FileDialog::new().set_title("Ordner mit Fotos wählen");
        if let Some(ordner) = dialog.pick_folders() {
            weg.befehl(Befehl::OrdnerHinzufuegen(ordner));
        }
    });
}

/// Zielordner der Auswahl aussuchen (N6). Der Dialog beginnt dort, wo die Bilder bisher hinkommen.
pub fn ziel_suchen(w: &Werkzeug<'_>) {
    let bisher = w.z.aktiv().map(|a| a.ablage.ort.clone());
    ziel_waehlen(w, bisher, Befehl::ZielordnerSetzen);
}

/// Zielordner für neue Auswahlen (N27).
pub fn vorgabe_suchen(w: &Werkzeug<'_>) {
    let bisher = w.z.einstellungen.zielordner.clone();
    ziel_waehlen(w, Some(bisher), Befehl::VorgabeZielordnerSetzen);
}

fn ziel_waehlen(w: &Werkzeug<'_>, bisher: Option<String>, gewaehlt: fn(String) -> Befehl) {
    let Some(offen) = Offen::neu(&DIALOG) else {
        return;
    };
    w.rueckweg.im_hintergrund(move |weg| {
        let _offen = offen;
        let mut dialog = FileDialog::new().set_title("Ordner für die fertigen Bilder wählen");
        if let Some(bisher) = bisher.filter(|b| !b.is_empty()) {
            dialog = dialog.set_directory(bisher);
        }
        if let Some(ordner) = dialog.pick_folder() {
            let ordner = ordner.to_string_lossy().into_owned();
            weg.befehl(gewaehlt(ordner));
        }
    });
}

/// Sagt gleich nach der Wahl, wenn der Zielordner voll, gesperrt oder nicht da ist.
pub fn ziel_pruefen(auswahl: AuswahlId, ort: String, w: &Werkzeug<'_>) {
    w.rueckweg.im_hintergrund(move |weg| {
        if let Err(fehler) = probe::pruefen(Path::new(&ort), &system::platz::frei) {
            weg.befehl(Befehl::Gemeldet(Meldung::ZielGestoert {
                auswahl,
                ort,
                grund: Some(fehler.to_string()),
            }));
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

#[test]
fn nur_ein_dialog_zur_zeit() {
    static PROBE: AtomicBool = AtomicBool::new(false);
    let erster = Offen::neu(&PROBE);
    assert!(erster.is_some());
    assert!(Offen::neu(&PROBE).is_none());
    drop(erster);
    assert!(Offen::neu(&PROBE).is_some());
}
