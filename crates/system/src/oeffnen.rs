//! Zeigt Ordner im Explorer, öffnet Dateien und Seiten im Internet.

use std::ffi::OsStr;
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

/// Öffnet eine Datei mit dem Programm, das Windows dafür vorsieht.
pub fn datei(pfad: &Path) -> io::Result<()> {
    if !pfad.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "Die Datei ist nicht da.",
        ));
    }
    mit_windows(pfad.as_os_str())
}

/// Öffnet eine Seite im Browser. Nur `https`, damit hier nie ein Programm startet.
pub fn seite(adresse: &str) -> io::Result<()> {
    if !adresse.starts_with("https://") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Das ist keine sichere Adresse.",
        ));
    }
    mit_windows(OsStr::new(adresse))
}

#[cfg(windows)]
fn mit_windows(was: &OsStr) -> io::Result<()> {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{HSTRING, PCWSTR, w};

    let was = HSTRING::from(was);
    // SAFETY: Alle Texte leben länger als der Aufruf.
    let antwort = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &was,
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    // Bis 32 ist es eine Fehlernummer, so ist es dort beschrieben.
    match antwort.0 as usize {
        nr @ 0..=32 => Err(io::Error::from_raw_os_error(nr as i32)),
        _ => Ok(()),
    }
}

#[cfg(not(windows))]
fn mit_windows(was: &OsStr) -> io::Result<()> {
    Command::new("xdg-open").arg(was).spawn().map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fehlender_ordner_wird_gemeldet() {
        let fehler = ordner(Path::new("gibt es nicht")).unwrap_err();
        assert_eq!(fehler.kind(), io::ErrorKind::NotFound);
        let fehler = datei(Path::new("gibt es nicht")).unwrap_err();
        assert_eq!(fehler.kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn nur_sichere_seiten_gehen_auf() {
        for adresse in ["http://example.org", "file:///C:/x.exe", "calc.exe", ""] {
            let fehler = seite(adresse).unwrap_err();
            assert_eq!(fehler.kind(), io::ErrorKind::InvalidInput, "{adresse}");
        }
    }
}
