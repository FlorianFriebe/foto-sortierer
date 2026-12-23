//! Einstellungen des ganzen Programms laden und sichern.

use std::io;

use kern::einstellungen::Einstellungen;

use crate::orte::Orte;
use crate::stand::datei::{self, Fehler, Gelesen};

pub(crate) fn laden(orte: &Orte) -> Result<Gelesen<Einstellungen>, Fehler> {
    let mut gelesen = datei::lesen(&orte.einstellungen())?;
    if let Gelesen::Da(e) | Gelesen::Vorige(e) = &mut gelesen {
        Einstellungen::begrenzen(e);
    }
    Ok(gelesen)
}

pub(crate) fn sichern(orte: &Orte, einstellungen: &Einstellungen) -> io::Result<()> {
    let json = serde_json::to_vec_pretty(einstellungen)?;
    datei::schreiben(&orte.einstellungen(), &json)
}
