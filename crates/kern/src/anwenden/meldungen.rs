//! Was die Arbeiter melden.

use super::Lauf;
use super::ordner::sortieren;
use crate::auswahl::Entscheidung;
use crate::befehl::{Auftrag, Hinweis, Meldung};

impl Lauf<'_> {
    pub(super) fn gemeldet(&mut self, meldung: Meldung) {
        match meldung {
            Meldung::OrdnerGelesen {
                ordner,
                fotos,
                neu_fuer,
            } => self.ordner_gelesen(ordner, fotos, neu_fuer),
            Meldung::FotoAusgewertet(info) => {
                if let Some(foto) = self
                    .z
                    .bestand
                    .values_mut()
                    .flatten()
                    .find(|f| f.id == info.id)
                {
                    let umsortieren = foto.zeit != info.zeit;
                    let id = info.id.clone();
                    *foto = info;
                    if umsortieren
                        && let Some(fotos) = self
                            .z
                            .bestand
                            .values_mut()
                            .find(|fotos| fotos.iter().any(|f| f.id == id))
                    {
                        sortieren(fotos);
                    }
                }
            }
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
                        let stand = a.fotos.entry(foto).or_default();
                        stand.datei = None;
                        if stand.entscheidung == Some(Entscheidung::Ja) {
                            stand.entscheidung = Some(Entscheidung::Nein);
                            stand.zugeschnitten = false;
                        }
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
}
