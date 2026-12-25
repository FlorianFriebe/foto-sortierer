//! Zweiter Durchgang zum Zuschneiden.

use super::Lauf;
use crate::auswahl::{FotoId, Phase};
use crate::befehl::{Befehl, Hinweis};
use crate::kontrolle::noch_zuzuschneiden;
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
        // Nach einer Pause geht es mit den übrigen weiter. Sind alle durch, beginnt es von vorn.
        let a = self.z.aktiv();
        let von_vorn = a.is_some_and(|a| noch_zuzuschneiden(self.z, a) == 0);
        self.auswahl(|a| {
            a.phase = Phase::Zuschneiden;
            if von_vorn {
                a.fotos.values_mut().for_each(|f| f.zugeschnitten = false);
            }
        });
        let erstes = self.erstes_offenes();
        self.zeigen(erstes);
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

    /// Im zweiten Durchgang ist bei jedem Foto gleich der Zuschnitt offen, auch nach einer Pause.
    /// Wer gerade den Text oder das Licht offen hat, behält das.
    pub(super) fn zuschnitt_bereitlegen(&mut self) {
        if self.im_zweiten_durchgang() && self.z.werkzeug.is_none() {
            self.werkzeug(Some(Werkzeug::Zuschnitt));
        }
    }

    /// Kamen seit dem ersten Durchgang Fotos dazu, geht es mit ihnen weiter, sobald alles
    /// zugeschnitten ist. Sonst wären sie nie an der Reihe.
    pub(super) fn neue_fotos_aussuchen(&mut self) -> Option<FotoId> {
        if !self.im_zweiten_durchgang() {
            return None;
        }
        let a = self.z.aktiv()?;
        let fotos = self.z.fotos(a);
        let neues = fotos.iter().find(|f| a.entscheidung(&f.id).is_none());
        let neues = neues.map(|f| f.id.clone())?;
        self.auswahl(|a| a.phase = Phase::Aussuchen);
        self.z.werkzeug = None;
        Some(neues)
    }
}
