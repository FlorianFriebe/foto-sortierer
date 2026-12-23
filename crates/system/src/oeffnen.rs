//! Zeigt Ordner im Explorer.

use std::io;
use std::path::Path;
use std::process::Command;

pub fn ordner(pfad: &Path) -> io::Result<()> {
    if !pfad.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "Der Ordner ist nicht da.",
        ));
    }
    let programm = if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    Command::new(programm).arg(pfad).spawn().map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fehlender_ordner_wird_gemeldet() {
        let fehler = ordner(Path::new("gibt es nicht")).unwrap_err();
        assert_eq!(fehler.kind(), io::ErrorKind::NotFound);
    }
}
