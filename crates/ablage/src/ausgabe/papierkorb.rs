//! `.papierkorb` im Zielordner: Entferntes liegt dort 14 Tage und kommt mit Rückgängig zurück.

use std::fs;
use std::io;

use kern::auswahl::AuswahlId;

use super::ziel::Ziel;
use super::{Fehler, Papierkorb};

const ORDNER: &str = ".papierkorb/";
const TAGE: i64 = 14;

pub(super) fn liegt_darin(pfad: &str) -> bool {
    pfad.starts_with(ORDNER)
}

impl Ziel<'_> {
    /// Merkt vor, eine eigene Datei in den Papierkorb zu legen.
    pub(super) fn wegwerfen(&mut self, pfad: &str, jetzt: i64) -> Result<(), Fehler> {
        let name = pfad.rsplit('/').next().unwrap_or(pfad);
        let ort = self.freier_name(&format!("{ORDNER}{name}"))?;
        self.vormerken(pfad, &ort);
        if let Some(eintrag) = self.eintrag(&ort) {
            eintrag.entfernt = Some(jetzt);
        }
        Ok(())
    }

    pub(super) fn im_papierkorb(&self, auswahl: &AuswahlId) -> Papierkorb {
        self.alle()
            .filter(|(pfad, d)| {
                liegt_darin(pfad)
                    && d.auswahl == *auswahl
                    && d.von.is_none()
                    && d.entfernt.is_some()
                    && !d.rezept.is_empty()
                    && self.kennt_inhalt(pfad)
            })
            .map(|(pfad, d)| ((d.foto.clone(), d.rezept.clone()), pfad.clone()))
            .collect()
    }

    /// Entfernt endgültig, was länger als 14 Tage darin liegt. Nur Dateien, die laut Liste vom
    /// Programm selbst stammen.
    pub(super) fn papierkorb_leeren(&mut self, jetzt: i64) -> Result<(), Fehler> {
        let alte: Vec<_> = self
            .alle()
            .filter(|(pfad, d)| {
                liegt_darin(pfad)
                    && d.von.is_none()
                    && !d.rezept.is_empty()
                    && d.entfernt
                        .is_some_and(|w| jetzt.saturating_sub(w) > TAGE * 24 * 3600)
            })
            .map(|(pfad, _)| pfad.clone())
            .collect();
        for pfad in alte {
            (self.halt)().map_err(|e| Fehler::aus(&self.wurzel, e))?;
            if self.kennt_inhalt(&pfad) && self.unveraendert(&pfad)? {
                let ort = self.wurzel.join(&pfad);
                match fs::remove_file(&ort) {
                    Err(e) if e.kind() != io::ErrorKind::NotFound => {
                        return Err(Fehler::aus(&ort, e));
                    }
                    _ => {}
                }
            }
            self.vergessen(&pfad);
        }
        Ok(())
    }
}
