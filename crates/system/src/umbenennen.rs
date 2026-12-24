//! Umbenennen, ohne je etwas zu ersetzen.

use std::io;
use std::path::Path;

/// Gibt es `nach` schon, bleibt beides, wie es ist, und der Fehler ist `AlreadyExists`. Geht nur
/// innerhalb eines Datenträgers.
#[cfg(windows)]
pub fn ohne_ersetzen(von: &Path, nach: &Path) -> io::Result<()> {
    use windows::Win32::Foundation::WIN32_ERROR;
    use windows::Win32::Storage::FileSystem::{MOVE_FILE_FLAGS, MoveFileExW};
    use windows::core::HSTRING;

    // `std::fs::rename` ersetzt eine vorhandene Datei. Ohne Angabe lässt Windows das bleiben, auch
    // auf Speicherkarten.
    // SAFETY: Beide Pfade leben länger als der Aufruf
    unsafe {
        MoveFileExW(
            &HSTRING::from(von),
            &HSTRING::from(nach),
            MOVE_FILE_FLAGS(0),
        )
    }
    .map_err(|e| match WIN32_ERROR::from_error(&e) {
        Some(nr) => io::Error::from_raw_os_error(nr.0.cast_signed()),
        None => io::Error::other(e),
    })
}

#[cfg(not(windows))]
#[allow(clippy::disallowed_methods)] // entfernt nur den alten Namen, die Datei bleibt
pub fn ohne_ersetzen(von: &Path, nach: &Path) -> io::Result<()> {
    std::fs::hard_link(von, nach)?;
    std::fs::remove_file(von)
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)] // schreibt nur in einen Ordner, der danach verschwindet
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn vorhandenes_bleibt() {
        let ordner = std::env::temp_dir().join(format!("umbenennen-{}", std::process::id()));
        fs::create_dir_all(&ordner).unwrap();
        let (a, b, c) = (ordner.join("ä"), ordner.join("b"), ordner.join("c"));
        fs::write(&a, "a").unwrap();
        fs::write(&b, "b").unwrap();
        let fehler = ohne_ersetzen(&a, &b).unwrap_err();
        assert_eq!(fehler.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&a).unwrap(), b"a");
        assert_eq!(fs::read(&b).unwrap(), b"b");
        ohne_ersetzen(&a, &c).unwrap();
        assert!(!a.exists());
        assert_eq!(fs::read(&c).unwrap(), b"a");
        let fehler = ohne_ersetzen(&a, &ordner.join("d")).unwrap_err();
        assert_eq!(fehler.kind(), io::ErrorKind::NotFound);
        fs::remove_dir_all(&ordner).unwrap();
    }
}
