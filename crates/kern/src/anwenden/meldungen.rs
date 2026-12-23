//! Was die Arbeiter melden.

use std::collections::HashMap;

use super::Lauf;
use super::ordner::sortieren;
use crate::auswahl::Entscheidung;
use crate::befehl::{Auftrag, Hinweis, Meldung};
use crate::zustand::{Ansicht, FotoInfo, OrdnerFehler};

impl Lauf<'_> {
    pub(super) fn gemeldet(&mut self, meldung: Meldung) {
        match meldung {
            Meldung::OrdnerGelesen {
                ordner,
                fotos,
                neu_fuer,
            } => {
                self.z.nicht_erreichbar.remove(&ordner);
                self.ordner_gelesen(ordner, fotos, neu_fuer);
            }
            Meldung::OrdnerNichtErreichbar {
                ordner,
                fehlt,
                grund,
            } => {
                self.z.nicht_erreichbar.insert(
                    ordner,
                    OrdnerFehler {
                        fehlt,
                        grund: grund.clone(),
                    },
                );
                if !fehlt || self.z.ansicht != Ansicht::Start {
                    self.hinweis(Hinweis::Fehler(grund));
                }
            }
            Meldung::OrdnerFuerErsatzGelesen {
                auswahl,
                alt,
                ordner,
                fotos,
            } => self.ordner_ersetzen(auswahl, alt, ordner, fotos),
            Meldung::FotoAusgewertet(info) => self.ausgewertet(vec![info]),
            Meldung::FotosAusgewertet(infos) => self.ausgewertet(infos),
            Meldung::HorizontGefunden { foto, grad: None } => {
                if self.aktuell() == Some(foto) {
                    self.hinweis(Hinweis::KeinHorizont);
                }
            }
            Meldung::HorizontGefunden {
                foto,
                grad: Some(grad),
            } => {
                if self.aktuell() == Some(foto) {
                    self.begradigen(grad);
                }
            }
            Meldung::Abgelegt {
                auswahl,
                foto,
                datei,
            } => {
                if let Some(a) = self.z.auswahlen.iter_mut().find(|a| a.id == auswahl) {
                    a.fotos.entry(foto.clone()).or_default().datei = datei;
                    a.aufraeumen(&foto);
                    self.auftrag(Auftrag::StandSichern(auswahl));
                }
            }
            Meldung::ImZielGeloescht { auswahl, fotos } => {
                if let Some(a) = self.z.auswahlen.iter_mut().find(|a| a.id == auswahl) {
                    for foto in fotos {
                        // Kam die Meldung doppelt, ist inzwischen vielleicht neu entschieden.
                        let Some(stand) = a.fotos.get_mut(&foto).filter(|f| f.datei.is_some())
                        else {
                            continue;
                        };
                        stand.datei = None;
                        stand.bleibt = false;
                        if stand.entscheidung == Some(Entscheidung::Ja) {
                            stand.entscheidung = Some(Entscheidung::Nein);
                            stand.zugeschnitten = false;
                        }
                        a.aufraeumen(&foto);
                    }
                    self.auftrag(Auftrag::StandSichern(auswahl));
                }
            }
            Meldung::BilderMitHinweis(fotos) => {
                self.z.ansehen.mit_hinweis = fotos.into_iter().collect();
            }
            Meldung::Fehler(text) => self.hinweis(Hinweis::Fehler(text)),
        }
    }

    fn ausgewertet(&mut self, infos: Vec<FotoInfo>) {
        let infos: HashMap<_, _> = infos.into_iter().map(|i| (i.id.clone(), i)).collect();
        for fotos in self.z.bestand.values_mut() {
            let mut umsortieren = false;
            for foto in fotos.iter_mut() {
                if let Some(info) = infos.get(&foto.id) {
                    umsortieren |= foto.zeit != info.zeit;
                    foto.clone_from(info);
                }
            }
            if umsortieren {
                sortieren(fotos);
            }
        }
    }
}
