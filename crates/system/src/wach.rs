//! Hält den Bildschirm an, solange die Diashow läuft (D39).

/// Gilt für den Faden, der [`Wach::halten`] aufruft. Endet er, gibt Windows den Bildschirm frei.
#[derive(Debug, Default)]
pub struct Wach {
    an: bool,
}

impl Wach {
    /// Ruft Windows nur, wenn sich etwas ändert.
    pub fn halten(&mut self, an: bool) {
        if self.an != an {
            self.an = an;
            melden(an);
        }
    }
}

impl Drop for Wach {
    fn drop(&mut self) {
        self.halten(false);
    }
}

#[cfg(windows)]
fn melden(an: bool) {
    use windows::Win32::System::Power::{
        ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState,
    };
    let was = if an {
        ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED
    } else {
        ES_CONTINUOUS
    };
    // SAFETY: setzt nur, was dieser Faden von Windows verlangt
    unsafe { SetThreadExecutionState(was) };
}

#[cfg(not(windows))]
fn melden(_: bool) {}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use windows::Win32::System::Power::{
        ES_CONTINUOUS, ES_DISPLAY_REQUIRED, SetThreadExecutionState,
    };

    /// Der Aufruf gibt zurück, was vorher galt.
    fn bildschirm_an() -> bool {
        // SAFETY: setzt nur, was dieser Faden von Windows verlangt
        let vorher = unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
        vorher.contains(ES_DISPLAY_REQUIRED)
    }

    #[test]
    fn bildschirm_bleibt_nur_waehrend_der_diashow_an() {
        let mut wach = Wach::default();
        wach.halten(true);
        assert!(bildschirm_an());
        let mut wach = Wach::default();
        wach.halten(true);
        wach.halten(false);
        assert!(!bildschirm_an());
        wach.halten(true);
        drop(wach);
        assert!(!bildschirm_an());
    }
}
