//! Angaben zur Auswahl: Rahmen, Zeitraum, Ablage.

use super::Lauf;
use crate::auswahl::{Ablauf, Phase, auswahl_name};
use crate::befehl::{Auftrag, Befehl, Hinweis};
use crate::zustand::Ansicht;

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
                // Angewählt war es für den Durchgang, der damit vielleicht endet
                self.z.angewaehlt = None;
            }
            Befehl::ZielordnerSuchen => self.auftrag(Auftrag::ZielordnerSuchen),
            Befehl::ZielordnerSetzen(ort) => self.auswahl_und_bilder(|a| a.ablage.ort = ort),
            Befehl::NochEinmalAblegen => {
                // Scheitert es wieder, kommt die Meldung zurück.
                self.z.ziel_gestoert.clear();
                self.auftrag(Auftrag::NochEinmalAblegen);
                self.zielordner_pruefen();
            }
            Befehl::AblageSetzen(mut ablage) => {
                ablage.begrenzen();
                self.auswahl_und_bilder(|a| a.ablage = ablage);
            }
            _ => {}
        }
    }

    /// Solange nichts abgelegt wird, fiele ein voller oder gesperrter Zielordner erst beim
    /// Aussuchen auf. Danach meldet das der Abgleich.
    pub(super) fn zielordner_pruefen(&mut self) {
        if let Some(a) = &self.z.entwurf
            && !a.ablage.ort.is_empty()
        {
            let (auswahl, ort) = (a.id.clone(), a.ablage.ort.clone());
            self.auftrag(Auftrag::ZielPruefen { auswahl, ort });
        }
    }

    /// Ohne Zielordner geht es nicht zum Aussuchen, sondern dorthin, wo er zu wählen ist.
    pub(super) fn ohne_ziel(&mut self) -> bool {
        let fehlt = self.z.aktiv().is_some_and(|a| a.ablage.ort.is_empty());
        if fehlt {
            if self.z.ansicht != Ansicht::Ordner {
                self.ansicht_leeren();
                self.z.ansicht = Ansicht::Ordner;
            }
            self.hinweis(Hinweis::ZielordnerFehlt);
        }
        fehlt
    }
}
