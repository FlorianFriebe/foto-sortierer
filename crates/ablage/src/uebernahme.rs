//! Liest den Stand des Bilderrahmen-Swipers, ohne ihn zu ändern (E45).
//!
//! Hier wird nur gelesen: keine Datei des Vorgängers, sein Zielordner und kein Foto wird
//! geschrieben, verschoben oder gelöscht. Was sich nicht lesen oder übertragen lässt, steht danach
//! in [`Uebernahme::rest`] und wird nicht geraten.

mod format;
mod lesen;
mod schutz;
mod umsetzen;

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use chrono::NaiveDateTime;
pub use kern::uebernahme::{Fund, Uebernahme};
pub(crate) use schutz::{gehoert_vorgaenger, ist_zielordner};

/// Fortschritt des Vorgängers, liegt in seinem Zielordner.
const FORTSCHRITT: &str = ".bilderrahmen_status.json";

/// Wo der Bilderrahmen-Swiper seine Dateien hat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quelle {
    /// Einstellungen, geschrieben von eframe
    einstellungen: PathBuf,
    /// Zweite Kopien des Fortschritts
    sicherung: PathBuf,
    /// Zielordner, solange dort keiner gewählt ist
    standardziel: PathBuf,
}

impl Quelle {
    /// Die Orte, an denen er auf diesem Rechner speichert.
    pub fn vorgabe() -> Option<Self> {
        let ordner = |name: &str| std::env::var_os(name).filter(|wert| !wert.is_empty());
        let [roaming, lokal, person] = ["APPDATA", "LOCALAPPDATA", "USERPROFILE"].map(ordner);
        let pfad = |wert: Option<OsString>| wert.map(PathBuf::from);
        Some(Self::in_ordnern(
            &pfad(roaming)?,
            &pfad(lokal)?,
            &pfad(person)?,
        ))
    }

    /// `roaming` und `lokal` sind die Ordner für Programmdaten, `person` ist der Benutzerordner.
    pub fn in_ordnern(roaming: &Path, lokal: &Path, person: &Path) -> Self {
        const NAME: &str = "Bilderrahmen-Swiper";
        Self {
            einstellungen: roaming.join(NAME).join("data").join("app.ron"),
            sicherung: lokal.join(NAME).join("sicherung"),
            standardziel: person.join("Pictures").join("Bilderrahmen"),
        }
    }
}

/// Merkt sich, wo der Vorgänger ablegt, solange das Programm läuft. Danach lehnt jede Ausgabe
/// diese Ordner ab, auch wenn der Fortschritt darin fehlt. Liest die Einstellungen und kann dauern.
pub fn zielordner_schuetzen(quelle: &Quelle) {
    schutz::merken(lesen::zielordner(quelle));
}

/// Zählt, was es zu übernehmen gibt. Leer, wenn der Vorgänger hier nie lief.
pub fn finden(quelle: &Quelle) -> Fund {
    match lesen::alles(quelle) {
        Ok(stand) => stand.map_or_else(Fund::default, |stand| umsetzen::zaehlen(&stand)),
        Err(grund) => Fund {
            unlesbar: vec![grund],
            ..Default::default()
        },
    }
}

/// Liest alles und übersetzt es. `masse` nennt Breite und Höhe eines Fotos, so wie es aufrecht
/// aussieht. `jetzt` gilt für Auswahlen ohne eigenen Zeitpunkt.
///
/// # Errors
/// Die Einstellungen lassen sich nicht lesen, vielleicht speichert er gerade. Ersatzweise gelesen
/// sähe alles anders aus als beim nächsten Mal, deshalb kommt dann nichts herüber.
pub fn uebernehmen(
    quelle: &Quelle,
    masse: &dyn Fn(&Path) -> Option<(u32, u32)>,
    jetzt: NaiveDateTime,
) -> Result<Uebernahme, String> {
    match lesen::alles(quelle)? {
        Some(stand) => Ok(umsetzen::umsetzen(stand, masse, jetzt)),
        None => Err("Der Stand des Bilderrahmen-Swipers ist nicht mehr da.".into()),
    }
}
