//! Startseite: anlegen, weitermachen, umbenennen.

use std::path::PathBuf;

use super::Lauf;
use crate::auswahl::{Auswahl, AuswahlId};
use crate::befehl::{Auftrag, Befehl, Hinweis};
use crate::zustand::Ansicht;

impl Lauf<'_> {
    pub(super) fn befehl_start(&mut self, befehl: Befehl) {
        match befehl {
            Befehl::NeueAuswahl => self.neue_auswahl(),
            Befehl::Startseite => self.startseite(),
            Befehl::Weitermachen(id) => self.weitermachen(id),
            Befehl::Umbenennen(id, name) => self.umbenennen(&id, &name),
            Befehl::AuswahlEntfernen(id) => {
                self.z.auswahlen.retain(|a| a.id != id);
                if self.z.offen.as_ref() == Some(&id) {
                    self.z.offen = None;
                    self.z.ansicht = Ansicht::Start;
                }
                self.auftrag(Auftrag::StandAblegen(id));
            }
            _ => {}
        }
    }

    pub(super) fn neue_auswahl(&mut self) {
        let uhr = self.z.jetzt.uhr;
        let grund = uhr.format("%Y%m%d-%H%M%S").to_string();
        let mut id = AuswahlId(grund.clone());
        let mut nr = 2;
        while self.z.auswahlen.iter().any(|a| a.id == id) {
            id = AuswahlId(format!("{grund}-{nr}"));
            nr += 1;
        }
        let mut neu = Auswahl::neu(id, uhr);
        if self.z.einstellungen.wie_zuletzt
            && let Some(letzte) = self.z.auswahlen.first()
        {
            neu.uebernehmen(letzte.vorgaben());
        }
        if neu.ablage.ort.is_empty() {
            neu.ablage.ort = self.z.einstellungen.zielordner.clone();
        }
        self.z.entwurf = Some(neu);
        self.z.ansicht = Ansicht::Ordner;
    }

    pub(super) fn startseite(&mut self) {
        if self.z.entwurf.take().is_none()
            && let Some(name) = self.z.aktiv().map(|a| a.name.clone())
        {
            // auch die Lücken in den Nummern schließen, siehe Entscheidung 0008
            self.auswahl_und_bilder(|_| {});
            self.nach_vorn();
            self.hinweis(Hinweis::Pausiert(name));
        }
        self.ansicht_leeren();
        self.z.ansicht = Ansicht::Start;
    }

    pub(super) fn weitermachen(&mut self, id: AuswahlId) {
        if !self.z.auswahlen.iter().any(|a| a.id == id) {
            return;
        }
        self.z.entwurf = None;
        self.z.offen = Some(id);
        self.z.ansehen.mit_hinweis.clear();
        self.ansicht_leeren();
        self.z.ansicht = Ansicht::Aussuchen;
        self.fehlende_ordner_lesen();
        self.foto_pruefen();
    }

    pub(super) fn fehlende_ordner_lesen(&mut self) {
        let fehlende: Vec<_> = self
            .z
            .aktiv()
            .into_iter()
            .flat_map(|a| &a.ordner)
            .filter(|o| !self.z.bestand.contains_key(&o.pfad))
            .map(|o| PathBuf::from(&o.pfad))
            .collect();
        for pfad in fehlende {
            self.auftrag(Auftrag::OrdnerLesen {
                pfad,
                neu_fuer: None,
            });
        }
    }

    pub(super) fn umbenennen(&mut self, id: &AuswahlId, name: &str) {
        let name = name.trim();
        if let Some(a) = self.z.auswahlen.iter_mut().find(|a| a.id == *id)
            && !name.is_empty()
        {
            a.name = name.to_owned();
            self.auftrag(Auftrag::StandSichern(id.clone()));
        }
    }
}
