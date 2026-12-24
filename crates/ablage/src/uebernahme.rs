//! Liest den Stand des Bilderrahmen-Swipers, ohne ihn zu ändern (E45).
//!
//! Hier wird nur gelesen: keine Datei des Vorgängers, sein Zielordner und kein Foto wird
//! geschrieben, verschoben oder gelöscht. Was sich nicht lesen oder übertragen lässt, steht danach
//! in [`Uebernahme::rest`] und wird nicht geraten.

mod format;
mod lesen;
mod umsetzen;

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use chrono::NaiveDateTime;
pub use kern::uebernahme::{Fund, Uebernahme};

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

/// Liegt hier der Fortschritt des Vorgängers? Dann ist es sein Zielordner.
pub(crate) fn ist_zielordner(ordner: &Path) -> bool {
    ordner.join(FORTSCHRITT).is_file()
}

/// Legt der Vorgänger hier ab? Seine fertigen Bilder liegen in „Quer“ und „Hochkant“ darin.
pub(crate) fn gehoert_vorgaenger(ordner: &Path) -> bool {
    let unter = |name: &str| {
        ordner
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case(name))
    };
    let darueber = || ordner.parent().is_some_and(ist_zielordner);
    ist_zielordner(ordner) || (unter("Quer") || unter("Hochkant")) && darueber()
}

/// Zählt, was es zu übernehmen gibt. Leer, wenn der Vorgänger hier nie lief.
pub fn finden(quelle: &Quelle) -> Fund {
    lesen::alles(quelle).map_or_else(Fund::default, |stand| umsetzen::zaehlen(&stand))
}

/// Liest alles und übersetzt es. `masse` nennt Breite und Höhe eines Fotos, so wie es aufrecht
/// aussieht. `jetzt` gilt für Auswahlen ohne eigenen Zeitpunkt.
pub fn uebernehmen(
    quelle: &Quelle,
    masse: &dyn Fn(&Path) -> Option<(u32, u32)>,
    jetzt: NaiveDateTime,
) -> Uebernahme {
    match lesen::alles(quelle) {
        Some(stand) => umsetzen::umsetzen(stand, masse, jetzt),
        None => Uebernahme {
            auswahlen: Vec::new(),
            einstellungen: Default::default(),
            rest: vec!["Der Stand des Bilderrahmen-Swipers ist nicht mehr da.".into()],
        },
    }
}
