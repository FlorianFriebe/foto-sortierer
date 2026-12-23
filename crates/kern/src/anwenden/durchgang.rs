//! Zweiter Durchgang zum Zuschneiden.

use super::Lauf;
use crate::auswahl::Phase;
use crate::befehl::{Befehl, Hinweis};
use crate::zustand::{Ansicht, Werkzeug};

impl Lauf<'_> {
    pub(super) fn befehl_durchgang(&mut self, befehl: Befehl) {
        match befehl {
            Befehl::ZweiterDurchgang => self.zweiter_durchgang(),
            Befehl::ZweiterDurchgangBeenden => self.zweiter_durchgang_beenden(),
            _ => {}
        }
    }

    pub(super) fn im_zweiten_durchgang(&self) -> bool {
        self.z
            .aktiv()
            .is_some_and(|a| a.phase == Phase::Zuschneiden)
    }

    pub(super) fn zweiter_durchgang(&mut self) {
        if self.z.entwurf.is_some() || self.ja_zahl() == 0 {
            return self.hinweis(Hinweis::KeineFotos);
        }
        self.ansicht_leeren();
        self.z.ansicht = Ansicht::Aussuchen;
        self.auswahl(|a| {
            a.phase = Phase::Zuschneiden;
            for stand in a.fotos.values_mut() {
                stand.zugeschnitten = false;
            }
        });
        let erstes = self.erstes_offenes();
        self.zeigen(erstes);
        self.werkzeug(Some(Werkzeug::Zuschnitt));
    }

    pub(super) fn zweiter_durchgang_beenden(&mut self) {
        if !self.im_zweiten_durchgang() {
            return;
        }
        self.z.werkzeug = None;
        self.auswahl(|a| a.phase = Phase::Aussuchen);
        let erstes = self.erstes_offenes();
        self.zeigen(erstes);
    }
}
