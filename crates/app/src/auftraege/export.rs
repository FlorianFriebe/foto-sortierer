//! Fertige Bilder an einen anderen Ort kopieren (D38).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use ablage::ausgabe::export::{self, Export};
use kern::auswahl::{AuswahlId, FotoId};
use kern::befehl::{Befehl, Meldung};
use rfd::FileDialog;

use super::Werkzeug;
use super::ordner::{DIALOG, Offen};

/// So oft wird nachgesehen, ob der Zielordner fertig ist.
const WARTEN: Duration = Duration::from_millis(150);

/// Es läuft höchstens ein Export, dafür sorgt `kern`.
static ABBRECHEN: AtomicBool = AtomicBool::new(false);

/// Ordner aussuchen, in den die Bilder sollen (S6, S52).
pub fn exportieren(fotos: Vec<FotoId>, w: &Werkzeug<'_>) {
    let (Some(offen), Some(auswahl)) = (Offen::neu(&DIALOG), w.z.aktiv()) else {
        return;
    };
    let auswahl = auswahl.id.clone();
    w.rueckweg.im_hintergrund(move |weg| {
        let _offen = offen;
        let dialog = FileDialog::new().set_title("Ordner für den Export wählen");
        if let Some(ort) = dialog.pick_folder() {
            weg.befehl(Befehl::ExportierenNach {
                auswahl,
                fotos,
                ort,
            });
        }
    });
}

/// Wartet, bis der Zielordner auf dem neuesten Stand ist, und kopiert dann.
pub fn schreiben(
    auswahl: &AuswahlId,
    fotos: &[FotoId],
    ort: PathBuf,
    bereit: bool,
    w: &Werkzeug<'_>,
) {
    let arbeitet = w.arbeiter.gleicht_ab(auswahl);
    if arbeitet || !bereit {
        // Auch ohne Arbeit eine Runde: Was eben erst fertig wurde, kennt der Stand noch nicht.
        w.rueckweg.im_hintergrund(move |weg| {
            if arbeitet {
                std::thread::sleep(WARTEN);
            }
            let bereit = !arbeitet;
            weg.befehl(Befehl::Gemeldet(Meldung::ExportWartet { bereit }));
        });
        return;
    }
    let a = w.z.auswahlen.iter().find(|a| a.id == *auswahl);
    let aus = a.map_or_else(PathBuf::new, |a| PathBuf::from(&a.ablage.ort));
    let datei = |foto| a.and_then(|a| a.fotos.get(foto)?.datei.clone());
    let dateien: Vec<_> = fotos.iter().map(datei).collect();
    ABBRECHEN.store(false, Ordering::Release);
    w.rueckweg.im_hintergrund(move |weg| {
        weg.befehl(Befehl::Gemeldet(Meldung::ExportLaeuft(0)));
        let ergebnis = kopieren(&dateien, &aus, &ort, &|n| {
            weg.befehl(Befehl::Gemeldet(Meldung::ExportLaeuft(n)));
        });
        weg.befehl(Befehl::Gemeldet(Meldung::ExportFertig {
            bilder: ergebnis.kopiert,
            fehlend: ergebnis.fehlend,
            abgebrochen: ergebnis.abgebrochen,
            fehler: ergebnis.fehler.map(|f| f.to_string()),
        }));
    });
}

fn kopieren(
    dateien: &[Option<String>],
    aus: &Path,
    nach: &Path,
    fertig: &dyn Fn(usize),
) -> export::Ergebnis {
    let export = Export {
        aus,
        nach,
        frei: &system::platz::frei,
        weiter: &|| !ABBRECHEN.load(Ordering::Acquire),
        fertig,
    };
    export::exportieren(dateien, &export)
}

/// Hört nach dem Bild auf, das gerade kopiert wird.
pub fn abbrechen() {
    ABBRECHEN.store(true, Ordering::Release);
}
