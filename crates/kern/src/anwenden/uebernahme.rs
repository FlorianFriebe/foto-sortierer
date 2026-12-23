//! Stand aus dem Bilderrahmen-Swiper.

use super::Lauf;
use crate::befehl::Befehl;

impl Lauf<'_> {
    pub(super) fn befehl_uebernahme(&mut self, befehl: Befehl) {
        match befehl {
            Befehl::VorgaengerUebernehmen => self.fehlt("Übernahme aus dem Bilderrahmen-Swiper"),
            _ => {}
        }
    }
}
