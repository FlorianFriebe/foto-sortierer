//! Stand aus dem Bilderrahmen-Swiper.

use super::Lauf;
use crate::befehl::Befehl;

impl Lauf<'_> {
    pub(super) fn befehl_uebernahme(&mut self, befehl: Befehl) {
        if befehl == Befehl::VorgaengerUebernehmen {
            self.aussen(befehl);
        }
    }
}
