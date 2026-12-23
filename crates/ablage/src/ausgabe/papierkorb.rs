//! `.papierkorb` im Zielordner: Entferntes liegt dort 14 Tage und kommt mit Rückgängig zurück.

use std::fs;
use std::io;

use kern::auswahl::AuswahlId;
use kern::namen::eindeutig;

use super::ziel::Ziel;
use super::{Fehler, Papierkorb};

const ORDNER: &str = ".papierkorb/";
const TAGE: i64 = 14;

pub(super) fn liegt_darin(pfad: &str) -> bool {
    pfad.starts_with(ORDNER)
}

impl Ziel<'_> {
    /// Merkt vor, eine eigene Datei in den Papierkorb zu legen.
    pub(super) fn wegwerfen(&mut self, pfad: &str, jetzt: i64) {
        let name = pfad.rsplit('/').next().unwrap_or(pfad);
        let name = name.strip_suffix(".jpg").unwrap_or(name);
        let ort = |name: &str| format!("{ORDNER}{name}.jpg");
        // Lässt sich ein Ort nicht prüfen, meldet das spätestens das Verschieben.
        let frei = eindeutig(name, |name| {
            let ort = ort(name);
            self.kennt(&ort) || self.wurzel.join(&ort).try_exists().unwrap_or(false)
        });
        // Nur was wirklich unverändert ist, darf Rückgängig später wiederbringen.
        let unveraendert = self.unveraendert(pfad);
        let ort = ort(&frei);
        self.vormerken(pfad, &ort);
        if let Some(eintrag) = self.eintrag(&ort) {
            eintrag.entfernt = Some(jetzt);
            if !unveraendert {
                eintrag.rezept.clear();
            }
        }
        if !unveraendert {
            self.abdruck_erneuern(&ort);
        }
    }

    pub(super) fn im_papierkorb(&self, auswahl: &AuswahlId) -> Papierkorb {
        self.alle()
            .filter(|(pfad, d)| {
                liegt_darin(pfad)
                    && d.auswahl == *auswahl
                    && d.von.is_none()
                    && !d.rezept.is_empty()
                    && self.unveraendert(pfad)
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
                    && d.entfernt.is_some_and(|w| jetzt - w > TAGE * 24 * 3600)
            })
            .map(|(pfad, _)| pfad.clone())
            .collect();
        for pfad in alte {
            if self.unveraendert(&pfad) {
                (self.halt)().map_err(|e| Fehler::aus(&self.wurzel, e))?;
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
