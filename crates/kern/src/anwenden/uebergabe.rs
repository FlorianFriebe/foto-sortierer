//! Übergabe an Foto-Collage.

use super::Lauf;
use crate::befehl::Befehl;

impl Lauf<'_> {
    pub(super) fn befehl_uebergabe(&mut self, befehl: Befehl) {
        if befehl == Befehl::AnCollageGeben {
            self.aussen(befehl);
        }
    }
}
