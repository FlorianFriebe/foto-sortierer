//! Licht und Übertragen auf andere Fotos.

use super::Lauf;
use crate::auswahl::{Bearbeitung, FotoId, OrdnerWahl};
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

    /// Ändert andere Fotos in einem Schritt, der sich zurücknehmen lässt.
    pub(super) fn uebertragen(&mut self, fotos: &[FotoId], aendern: impl Fn(&mut Bearbeitung)) {
        let Some(a) = self.z.aktiv() else {
            return;
        };
        let neu: Vec<_> = fotos
            .iter()
            .map(|foto| {
                let mut b = self.z.bearbeitung(a, foto);
                aendern(&mut b);
                (foto.clone(), b)
            })
            .collect();
        self.auswahl_und_bilder(|a| {
            let vorher = neu
                .into_iter()
                .map(|(foto, b)| {
                    let stand = a.fotos.entry(foto.clone()).or_default();
                    (foto, stand.bearbeitung.replace(b))
                })
                .collect();
            a.verlauf.push(Schritt::Uebertragen { vorher });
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
        let von = self.z.bearbeitung(a, &foto);
        self.uebertragen(&fotos, |b| {
            b.licht = von.licht;
            b.zoom = von.zoom;
            b.mitte = von.mitte;
            b.begradigen = von.begradigen;
            b.form = von.form;
            b.lage = von.lage;
        });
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
        let licht = self.z.bearbeitung(a, &foto).licht;
        if !fotos.is_empty() {
            self.uebertragen(&fotos, |b| b.licht = licht);
        }
        self.hinweis(Hinweis::LichtFuerOrdner {
            fotos: fotos.len(),
            ordner: OrdnerWahl::neu(ordner).name().into(),
        });
    }
}
