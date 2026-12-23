//! Im Zielordner liegt ein anderer Stand als erwartet: Welcher gilt?

use std::path::Path;

use super::Lauf;
use crate::auswahl::{Auswahl, Entscheidung};
use crate::befehl::{Auftrag, Hinweis};
use crate::zustand::Ansicht;

impl Lauf<'_> {
    pub(super) fn stand_im_ziel(&mut self, dort: Auswahl, sicherung: &Path, abweichend: bool) {
        let id = dort.id.clone();
        let Some(a) = self.z.auswahlen.iter_mut().find(|a| a.id == id) else {
            return;
        };
        let ort = sicherung.display();
        if a.enthaelt(&dort) {
            // schon geklärt
        } else if abweichend {
            zusammenfuehren(a, dort);
            let text = format!(
                "Im Zielordner lag ein anderer Stand von „{}“. Es gilt der von hier, der andere \
                 liegt als Sicherung in {ort}.",
                a.name
            );
            self.hinweis(Hinweis::Fehler(text));
        } else if dort.enthaelt(a) {
            let text = format!(
                "Im Zielordner lag ein neuerer Stand von „{}“, mit dem geht es weiter. Der ältere \
                 liegt als Sicherung in {ort}.",
                dort.name
            );
            *a = dort;
            let infos: Vec<_> = self.z.bestand.values().flatten().cloned().collect();
            self.fruehes_ja_festhalten(infos.iter());
            self.hinweis(Hinweis::Fehler(text));
            if self.z.offen.as_ref() == Some(&id) && self.z.entwurf.is_none() {
                self.neu_zeigen();
            }
        }
        // Wurde hier gerade noch etwas entschieden, hebt der nächste Versuch den anderen auf.
        // Der neue Abgleich ersetzt zuerst einen wartenden, der den anderen Stand noch nicht kennt.
        self.auftrag(Auftrag::Abgleichen(id.clone()));
        self.auftrag(Auftrag::StandSofortSichern(id));
    }

    /// Die offene Auswahl ist eine andere geworden.
    fn neu_zeigen(&mut self) {
        if self.z.ansicht == Ansicht::Start {
            return;
        }
        self.ansicht_leeren();
        self.fehlende_ordner_lesen();
        if self.z.ansicht == Ansicht::Aussuchen {
            self.foto_pruefen();
        }
    }
}

/// Der eigene Stand gilt weiter und kennt danach auch den anderen. Was nur dort ein Ja ist, bleibt
/// hier offen, sein fertiges Bild bleibt so lange liegen.
fn zusammenfuehren(a: &mut Auswahl, dort: Auswahl) {
    a.herkunft_festhalten();
    let mut herkunft = dort.clone();
    herkunft.herkunft_festhalten();
    for (lauf, folge) in herkunft.herkunft {
        let hier = a.herkunft.entry(lauf).or_default();
        *hier = folge.max(*hier);
    }
    a.folge = a.folge.max(dort.folge);
    for (foto, stand) in dort.fotos {
        if stand.entscheidung != Some(Entscheidung::Ja) && !stand.bleibt {
            continue;
        }
        let hier = a.fotos.entry(foto).or_default();
        if hier.entscheidung.is_none() {
            hier.bleibt = true;
            hier.datei = hier.datei.take().or(stand.datei);
            hier.im_ziel = hier.im_ziel.take().or(stand.im_ziel);
        }
    }
}
