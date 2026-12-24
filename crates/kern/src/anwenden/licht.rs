//! Licht und Übertragen auf andere Fotos.

use super::Lauf;
use crate::auswahl::{FotoId, OrdnerWahl};
use crate::befehl::{Befehl, Hinweis};
use crate::verlauf::Schritt;

impl Lauf<'_> {
    pub(super) fn befehl_licht(&mut self, befehl: Befehl) {
        match befehl {
            Befehl::AutomatischUmschalten => {
                let mut an = None;
                self.bearbeiten(|b| {
                    b.licht.automatisch = !b.licht.automatisch;
                    an = Some(b.licht.automatisch);
                });
                if let Some(an) = an {
                    self.hinweis(Hinweis::Automatisch(an));
                }
            }
            Befehl::LichtSetzen(mut licht) => {
                licht.begrenzen();
                self.bearbeiten(|b| b.licht = licht);
            }
            Befehl::VorherZeigen(an) => {
                self.z.original = an && self.aktuell().is_some();
            }
            Befehl::AufAehnlicheUebertragen => self.auf_aehnliche(),
            Befehl::LichtAufOrdner => self.licht_auf_ordner(),
            _ => {}
        }
    }

    /// Überträgt Licht auf andere Fotos, mit `zuschnitt` auch den Ausschnitt, in einem Schritt, der
    /// sich zurücknehmen lässt. Wo noch der Vorschlag für das Foto gilt, bleibt es dabei, solange
    /// auch am Ausschnitt von `von` nichts geändert ist.
    fn uebertragen(&mut self, fotos: &[FotoId], von: &FotoId, zuschnitt: bool) {
        let Some(a) = self.z.aktiv() else {
            return;
        };
        let offen = |foto| {
            let stand = a.fotos.get(foto);
            stand.and_then(|s| s.zugeschnitten_als()).is_none()
        };
        let mut werte = self.z.bearbeitung(a, von);
        let neu: Vec<_> = fotos
            .iter()
            .map(|foto| {
                let mut b = self.z.bearbeitung(a, foto);
                b.licht = werte.licht;
                let bleibt_offen = offen(foto) && (!zuschnitt || offen(von));
                if bleibt_offen {
                    b.zuschnitt_offen_lassen();
                } else if zuschnitt {
                    b.zuschnitt_von(&werte);
                }
                (foto.clone(), b)
            })
            .collect();
        werte.zuschnitt_offen = !zuschnitt;
        self.auswahl_und_bilder(|a| {
            let vorher = neu
                .into_iter()
                .map(|(foto, b)| {
                    let stand = a.fotos.entry(foto.clone()).or_default();
                    (foto, stand.bearbeitung.replace(b))
                })
                .collect();
            a.verlauf.push(Schritt::Uebertragen {
                vorher,
                werte: Some(Box::new(werte)),
            });
        });
    }

    pub(super) fn auf_aehnliche(&mut self) {
        let (Some(foto), Some(a)) = (self.aktuell(), self.z.aktiv()) else {
            return;
        };
        let mut fotos = self.z.aehnliche(a, &foto);
        fotos.retain(|f| *f != foto);
        if fotos.is_empty() {
            return self.hinweis(Hinweis::KeineAehnlichen);
        }
        self.uebertragen(&fotos, &foto, true);
        self.hinweis(Hinweis::Uebertragen(fotos.len()));
    }

    pub(super) fn licht_auf_ordner(&mut self) {
        let (Some(foto), Some(a)) = (self.aktuell(), self.z.aktiv()) else {
            return;
        };
        let Some(ordner) = self.z.ordner_von(&foto).map(str::to_owned) else {
            return;
        };
        let im_ordner = self.z.ids_im_ordner(&ordner);
        let fotos: Vec<_> = self
            .z
            .fotos(a)
            .into_iter()
            .map(|f| f.id.clone())
            .filter(|id| *id != foto && im_ordner.contains(id))
            .collect();
        if !fotos.is_empty() {
            self.uebertragen(&fotos, &foto, false);
        }
        self.hinweis(Hinweis::LichtFuerOrdner {
            fotos: fotos.len(),
            ordner: OrdnerWahl::neu(ordner).name().into(),
        });
    }
}
