//! Schreibt die Aufzeichnung der Touchpad-Probe (`probe.exe`) neben das Programm.
#![allow(clippy::disallowed_methods)] // eigene, neue Datei, nie ein Foto

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Legt die Aufzeichnung neben das Programm. Geht das nicht, in den Ordner für Temporäres.
/// Eine vorhandene Datei wird nie überschrieben.
pub fn ablegen(name: &str, inhalt: &str) -> io::Result<PathBuf> {
    let neben = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_owned));
    let mut fehler = io::Error::other("kein Ordner zum Ablegen");
    for ordner in neben.into_iter().chain([std::env::temp_dir()]) {
        match ablegen_in(&ordner, name, inhalt) {
            Ok(pfad) => return Ok(pfad),
            Err(e) => fehler = e,
        }
    }
    Err(fehler)
}

fn ablegen_in(ordner: &Path, name: &str, inhalt: &str) -> io::Result<PathBuf> {
    for nr in 1.. {
        let datei = if nr == 1 {
            format!("{name}.txt")
        } else {
            format!("{name} ({nr}).txt")
        };
        let pfad = ordner.join(datei);
        match std::fs::File::create_new(&pfad) {
            Ok(mut f) => {
                f.write_all(inhalt.as_bytes())?;
                return Ok(pfad);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::other("kein freier Name"))
}

/// Zeigt die Datei markiert im Explorer.
pub fn zeigen(pfad: &Path) -> io::Result<()> {
    let mut befehl = Command::new("explorer.exe");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        befehl.raw_arg(format!("/select,\"{}\"", pfad.display()));
    }
    #[cfg(not(windows))]
    befehl.arg(pfad);
    befehl.spawn().map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vorhandene_aufzeichnung_bleibt_stehen() {
        let ordner = tempfile::tempdir().unwrap();
        let erste = ablegen_in(ordner.path(), "Probe", "eins").unwrap();
        let zweite = ablegen_in(ordner.path(), "Probe", "zwei").unwrap();
        assert_ne!(erste, zweite);
        assert_eq!(std::fs::read_to_string(erste).unwrap(), "eins");
        assert_eq!(std::fs::read_to_string(zweite).unwrap(), "zwei");
    }
}
