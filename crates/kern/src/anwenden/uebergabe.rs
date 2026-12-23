//! Übergabe an Foto-Collage.

use super::Lauf;
use crate::befehl::Befehl;

impl Lauf<'_> {
    pub(super) fn befehl_uebergabe(&mut self, befehl: Befehl) {
        match befehl {
            Befehl::AnCollageGeben => self.fehlt("Übergabe an Foto-Collage"),
            _ => {}
        }
    }
}
