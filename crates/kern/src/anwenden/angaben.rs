//! Angaben zur Auswahl: Rahmen, Zeitraum, Ablage.

use super::Lauf;
use crate::auswahl::{Ablauf, Phase, auswahl_name};
use crate::befehl::{Auftrag, Befehl, Hinweis};

impl Lauf<'_> {
    pub(super) fn befehl_angaben(&mut self, befehl: Befehl) {
        match befehl {
            Befehl::NameSetzen(name) => {
                if let Some(name) = auswahl_name(&name) {
                    self.auswahl(|a| a.name = name);
                }
            }
            Befehl::ZeitraumSetzen(mut zeitraum) => {
                zeitraum.begrenzen();
                self.auswahl_und_bilder(|a| a.zeitraum = zeitraum);
            }
            Befehl::SammelnSetzen(sammeln) => self.auswahl_und_bilder(|a| a.sammeln = sammeln),
            Befehl::RahmenSetzen(mut rahmen) => {
                rahmen.begrenzen();
                self.auswahl_und_bilder(|a| a.rahmen = rahmen);
            }
            Befehl::RahmenMerken(mut rahmen) => {
                rahmen.begrenzen();
                if rahmen.name.trim().is_empty() {
                    rahmen.name = format!("{} × {}", rahmen.breite, rahmen.hoehe);
                }
                let gemerkt = &mut self.z.einstellungen.rahmen;
                gemerkt.retain(|r| r.name != rahmen.name);
                gemerkt.push(rahmen.clone());
                self.einstellungen();
                self.hinweis(Hinweis::Gemerkt(rahmen.name.clone()));
                self.auswahl_und_bilder(|a| a.rahmen = rahmen);
            }
            Befehl::RahmenEntfernen(nr) => {
                let name = self.z.einstellungen.rahmen.get(nr).map(|r| r.name.clone());
                if let Some(name) = name {
                    self.z.einstellungen.rahmen.remove(nr);
                    self.einstellungen();
                    self.hinweis(Hinweis::RahmenEntfernt(name));
                }
            }
            Befehl::VolleAufloesung(an) => self.auswahl_und_bilder(|a| a.volle_aufloesung = an),
            Befehl::ZielmengeAn(an) => {
                self.auswahl(|a| a.ziel = an.then_some(a.ziel_zuletzt));
            }
            Befehl::ZielmengeSetzen(menge) => {
                let menge = menge.clamp(1, 9999);
                self.auswahl(|a| {
                    a.ziel_zuletzt = menge;
                    a.ziel = a.ziel.map(|_| menge);
                });
            }
            Befehl::AblaufSetzen(ablauf) => {
                self.auswahl(|a| {
                    a.ablauf = ablauf;
                    if ablauf == Ablauf::Zusammen {
                        a.phase = Phase::Aussuchen;
                    }
                });
            }
            Befehl::ZielordnerSuchen => self.auftrag(Auftrag::ZielordnerSuchen),
            Befehl::ZielordnerSetzen(ort) => self.auswahl_und_bilder(|a| a.ablage.ort = ort),
            Befehl::AblageSetzen(mut ablage) => {
                ablage.begrenzen();
                self.auswahl_und_bilder(|a| a.ablage = ablage);
            }
            _ => {}
        }
    }
}
