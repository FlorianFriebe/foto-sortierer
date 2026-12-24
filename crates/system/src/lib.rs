//! Alles, was nur Windows kann, hinter Schnittstellen.
#![allow(unsafe_code)] // Aufrufe von Windows gehen nicht ohne

pub mod absturz;
pub mod aufzeichnung;
pub mod fenster;
pub mod gesichter;
pub mod melden;
pub mod oeffnen;
pub mod platz;
pub mod radmeldung;
pub mod ton;
pub mod touchpad;
pub mod umbenennen;
pub mod update;
pub mod verknuepfung;
pub mod wach;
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
