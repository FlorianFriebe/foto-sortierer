//! Alles, was nur Windows kann, hinter Schnittstellen.
#![allow(unsafe_code)] // Aufrufe von Windows gehen nicht ohne

pub mod aufzeichnung;
pub mod fenster;
pub mod gesichter;
pub mod platz;
pub mod radmeldung;
pub mod wic;

/// Beim Suchen nach Ordnern fragt Windows sonst nach einem Datenträger für leere Kartenleser.
/// Einmal beim Start aufrufen.
pub fn ohne_laufwerksdialoge() {
    #[cfg(windows)]
    {
        use windows::Win32::System::Diagnostics::Debug::{SEM_FAILCRITICALERRORS, SetErrorMode};
        // SAFETY: setzt nur eine Einstellung dieses Prozesses
        unsafe { SetErrorMode(SEM_FAILCRITICALERRORS) };
    }
}
