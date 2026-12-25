//! Verknüpfungen im Startmenü und auf dem Desktop (G8).
//!
//! Die `.exe` liegt nach dem Herunterladen irgendwo, oft in „Downloads“. Damit eine Verknüpfung
//! nicht ins Leere zeigt, kommt das Programm vorher an seinen festen Platz.
#![allow(clippy::disallowed_methods)] // eigene Dateien, nie ein Foto

use std::io;
use std::path::{Path, PathBuf};

use crate::update::{self, DATEI};

const ORDNER: &str = "Foto-Sortierer";
const NAME: &str = "Foto-Sortierer.lnk";

/// Wohin Programm und Verknüpfungen kommen.
#[derive(Clone, Debug)]
pub struct Ziele {
    /// Ordner, in dem jedes Programm seinen eigenen hat
    pub programme: PathBuf,
    /// Je einer für Startmenü und Desktop
    pub verknuepfungen: Vec<PathBuf>,
}

impl Ziele {
    /// Die Ordner dieses Benutzers, auch wenn sein Desktop in OneDrive liegt.
    #[cfg(windows)]
    pub fn von_windows() -> io::Result<Self> {
        use windows::Win32::UI::Shell::{
            FOLDERID_Desktop, FOLDERID_Programs, FOLDERID_UserProgramFiles,
        };
        Ok(Self {
            programme: hier::ordner(&FOLDERID_UserProgramFiles)?,
            verknuepfungen: vec![
                hier::ordner(&FOLDERID_Programs)?,
                hier::ordner(&FOLDERID_Desktop)?,
            ],
        })
    }

    #[cfg(not(windows))]
    pub fn von_windows() -> io::Result<Self> {
        Err(io::ErrorKind::Unsupported.into())
    }

    fn programm(&self) -> PathBuf {
        self.programme.join(ORDNER).join(DATEI)
    }
}

/// Legt das Programm an seinen festen Platz und zeigt mit jeder Verknüpfung dorthin.
pub fn anlegen(exe: &Path, ziele: &Ziele) -> io::Result<()> {
    let programm = ziele.programm();
    if let Some(ordner) = programm.parent() {
        std::fs::create_dir_all(ordner)?;
    }
    let echt = |p: &Path| p.canonicalize().ok();
    // Läuft es schon von dort, ist nichts zu kopieren
    if echt(exe) != echt(&programm) || !programm.exists() {
        update::ablegen(exe, &programm)?;
    }
    for ordner in &ziele.verknuepfungen {
        hier::schreiben(&programm, &ordner.join(NAME))?;
    }
    Ok(())
}

#[cfg(not(windows))]
mod hier {
    use std::io;
    use std::path::Path;

    pub fn schreiben(_programm: &Path, _datei: &Path) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }
}

#[cfg(windows)]
mod hier {
    use std::ffi::OsString;
    use std::io;
    use std::os::windows::ffi::OsStringExt;
    use std::path::{Path, PathBuf};

    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoTaskMemFree, CoUninitialize, IPersistFile,
    };
    use windows::Win32::UI::Shell::{
        IShellLinkW, KF_FLAG_DEFAULT, SHGetKnownFolderPath, ShellLink,
    };
    use windows::core::{GUID, HSTRING, Interface, w};

    pub fn ordner(welcher: &GUID) -> io::Result<PathBuf> {
        // SAFETY: Der Text gehört danach uns und wird genau einmal freigegeben.
        unsafe {
            let text = SHGetKnownFolderPath(welcher, KF_FLAG_DEFAULT, None)?;
            let pfad = PathBuf::from(OsString::from_wide(text.as_wide()));
            CoTaskMemFree(Some(text.0.cast()));
            Ok(pfad)
        }
    }

    /// Hält COM für diesen Faden offen.
    pub(super) struct Com(bool);

    impl Com {
        pub fn neu() -> Self {
            // SAFETY: Jeder Erfolg wird in `drop` genau einmal zurückgenommen.
            Self(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
        }
    }

    impl Drop for Com {
        fn drop(&mut self) {
            if self.0 {
                // SAFETY: gehört zum Erfolg in `neu`, auf demselben Faden
                unsafe { CoUninitialize() };
            }
        }
    }

    pub fn schreiben(programm: &Path, datei: &Path) -> io::Result<()> {
        let _com = Com::neu();
        let ziel = HSTRING::from(programm);
        // SAFETY: COM ist offen, alle Texte leben länger als die Aufrufe.
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(&ziel)?;
            link.SetIconLocation(&ziel, 0)?;
            link.SetDescription(w!("Fotos für den digitalen Bilderrahmen aussuchen"))?;
            if let Some(ordner) = programm.parent() {
                link.SetWorkingDirectory(&HSTRING::from(ordner))?;
            }
            link.cast::<IPersistFile>()?
                .Save(&HSTRING::from(datei), true)?;
        }
        Ok(())
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::ffi::OsString;
    use std::fs;
    use std::os::windows::ffi::OsStringExt;
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, STGM_READ,
    };
    use windows::Win32::UI::Shell::{IShellLinkW, SLGP_RAWPATH, ShellLink};
    use windows::core::{HSTRING, Interface};

    #[allow(clippy::unwrap_used)]
    fn zeigt_auf(datei: &Path) -> PathBuf {
        let _com = hier::Com::neu();
        let mut platz = [0; 1024];
        // SAFETY: Windows schreibt höchstens so viel, wie Platz ist.
        unsafe {
            let link: IShellLinkW =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            let datei = HSTRING::from(datei);
            link.cast::<IPersistFile>()
                .unwrap()
                .Load(&datei, STGM_READ)
                .unwrap();
            let raw = SLGP_RAWPATH.0 as u32;
            link.GetPath(&mut platz, std::ptr::null_mut(), raw).unwrap();
        }
        let ende = platz.iter().position(|z| *z == 0).unwrap();
        OsString::from_wide(&platz[..ende]).into()
    }

    /// Alles in einem Testordner, nie im echten Startmenü oder auf dem echten Desktop.
    #[test]
    fn verknuepfungen_zeigen_auf_den_festen_platz() {
        let ordner = tempfile::tempdir().unwrap();
        let wurzel = ordner.path().canonicalize().unwrap();
        // Ohne \\?\ davor, so wie Windows Pfade sonst nennt
        let wurzel = PathBuf::from(wurzel.to_str().unwrap().trim_start_matches(r"\\?\"));
        let ziele = Ziele {
            programme: wurzel.join("Programme für Jörg"),
            verknuepfungen: vec![wurzel.join("Startmenü"), wurzel.join("Desktop")],
        };
        for ort in &ziele.verknuepfungen {
            fs::create_dir_all(ort).unwrap();
        }
        let exe = wurzel.join("Downloads.exe");
        for inhalt in ["eins", "zwei"] {
            fs::write(&exe, inhalt).unwrap();
            anlegen(&exe, &ziele).unwrap();
            assert_eq!(fs::read(ziele.programm()).unwrap(), inhalt.as_bytes());
            for ort in &ziele.verknuepfungen {
                assert_eq!(zeigt_auf(&ort.join(NAME)), ziele.programm());
                assert_eq!(fs::read_dir(ort).unwrap().count(), 1);
            }
        }
        // Von dort gestartet bleibt es einfach liegen
        anlegen(&ziele.programm(), &ziele).unwrap();
        assert_eq!(fs::read(ziele.programm()).unwrap(), b"zwei");
        assert!(exe.exists());
    }
}
