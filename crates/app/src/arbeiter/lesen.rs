//! Ordner lesen: was zuerst zu klären ist, und welches Ergebnis das neueste ist.

use std::collections::HashMap;
use std::io;
use std::path::PathBuf;

use ablage::suche::Fund;
use kern::auswahl::AuswahlId;
use kern::zustand::Zustand;

use super::ordner_wurzel;
use super::schlange::{Arbeit, Schlange, Stufe};

/// Sieht nach, was jemand gewählt hat, jeden Datenträger für sich. Fehlt ein Netzlaufwerk, hält es
/// die anderen nicht auf.
pub(super) fn klaeren(schlange: &Schlange, pfade: Vec<PathBuf>) {
    let mut nach_wurzel: Vec<(String, Vec<PathBuf>)> = Vec::new();
    for pfad in pfade {
        let wurzel = ordner_wurzel(&pfad.to_string_lossy());
        match nach_wurzel.iter_mut().find(|(w, _)| *w == wurzel) {
            Some((_, liste)) => liste.push(pfad),
            None => nach_wurzel.push((wurzel, vec![pfad])),
        }
    }
    for (_, pfade) in nach_wurzel {
        schlange.einreihen(Stufe::Gleich, Arbeit::Klaeren(pfade));
    }
}

/// Die laufenden Nummern der neuesten Ergebnisse je Ordner. Zwischen dem Ende einer Arbeit und
/// ihrem Ergebnis kann eine spätere sie überholen. Dann zählt das ältere nicht mehr.
#[derive(Default)]
pub(super) struct Neueste {
    gelesen: HashMap<String, u64>,
    bereit: HashMap<String, u64>,
}

impl Neueste {
    /// Setzt für ein überholtes Ergebnis ein, was inzwischen bekannt ist. Eine Auswahl, die darauf
    /// wartet, bekommt ihren Ordner trotzdem. `None`: Darauf wartet niemand mehr.
    pub fn lesen(
        &mut self,
        z: &Zustand,
        nr: u64,
        pfad: &std::path::Path,
        neu_fuer: Option<&AuswahlId>,
        fund: io::Result<Fund>,
    ) -> Option<io::Result<Fund>> {
        if matches!(&fund, Err(e) if e.kind() == io::ErrorKind::Interrupted) {
            return Some(fund);
        }
        let ordner = fund.as_ref().map_or(pfad, |f| &f.ordner).to_owned();
        let name = ordner.to_string_lossy().into_owned();
        let bestand = z.bestand.get(&name);
        // Ein abgelehnter Ersatz hat nichts hinterlassen, dann gilt auch das ältere noch.
        let hinterlassen = bestand.is_some() || z.nicht_erreichbar.contains_key(&name);
        if neuer(&mut self.gelesen, name, nr) || !hinterlassen {
            return Some(fund);
        }
        neu_fuer?;
        let verschlossen = Vec::new();
        bestand.map(|fotos| {
            Ok(Fund {
                ordner,
                fotos: fotos.clone(),
                verschlossen,
            })
        })
    }

    pub fn bereit(&mut self, ordner: &str, nr: u64) -> bool {
        neuer(&mut self.bereit, ordner.to_owned(), nr)
    }
}

/// Merkt sich die Nummer, wenn sie die höchste ist.
fn neuer(nummern: &mut HashMap<String, u64>, ordner: String, nr: u64) -> bool {
    let bisher = nummern.entry(ordner).or_default();
    let neuer = nr >= *bisher;
    *bisher = nr.max(*bisher);
    neuer
}
