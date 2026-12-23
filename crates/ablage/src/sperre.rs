//! Hält fest, dass das Programm nur einmal läuft. Zwei würden sich den Stand überschreiben.

use std::fs::{self, File, TryLockError};
use std::io;

use crate::orte::Orte;
use crate::stand::datei;

/// Gilt, solange der Wert lebt. Windows gibt die Sperre auch nach einem Absturz frei.
#[derive(Debug)]
pub struct Sperre {
    _datei: File,
}

#[derive(Debug)]
pub enum Start {
    Frei(Sperre),
    /// Das Programm läuft schon, unter dieser Prozessnummer. `None`: es startet gerade erst.
    Laeuft(Option<u32>),
}

pub fn sperren(orte: &Orte) -> io::Result<Start> {
    let sperre = datei::zum_sperren(&orte.sperre())?;
    match sperre.try_lock() {
        Ok(()) => {
            datei::kurz_schreiben(&orte.laeuft(), &std::process::id().to_string())?;
            Ok(Start::Frei(Sperre { _datei: sperre }))
        }
        Err(TryLockError::WouldBlock) => {
            let nummer = fs::read_to_string(orte.laeuft()).ok();
            Ok(Start::Laeuft(nummer.and_then(|n| n.trim().parse().ok())))
        }
        Err(TryLockError::Error(e)) => Err(e),
    }
}
