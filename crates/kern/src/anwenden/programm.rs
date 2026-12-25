//! Einstellungen und alles rund ums Programm.

use super::Lauf;
use crate::befehl::{Auftrag, Befehl, Hinweis, Meldung};
use crate::einstellungen::Updates;
use crate::version::Version;
use crate::zustand::{Ansicht, Update, Zustand};

impl Lauf<'_> {
    pub(super) fn befehl_programm(&mut self, befehl: Befehl) {
        match befehl {
            Befehl::EinstellungenOeffnen(bereich) => self.z.einstellungen_offen = Some(bereich),
            Befehl::EinstellungenSetzen(neu) => {
                let schlau = |z: &Zustand| {
                    let b = &z.einstellungen.bedienung;
                    (b.schlauer_ausschnitt, b.gesichter_schuetzen)
                };
                let vorher = schlau(self.z);
                self.z.einstellungen = *neu;
                self.einstellungen();
                if schlau(self.z) != vorher {
                    self.neu_vorschlagen();
                }
            }
            Befehl::Schriftgroesse(schritte) => {
                let groesse = &mut self.z.einstellungen.aussehen.schriftgroesse;
                *groesse = match schritte {
                    0 => 100,
                    n => (i32::from(*groesse) + i32::from(n) * 10).clamp(80, 140) as u8,
                };
                self.einstellungen();
            }
            Befehl::VorschauleisteUmschalten => {
                let leiste = &mut self.z.einstellungen.aussehen.vorschauleiste;
                *leiste = !*leiste;
                self.einstellungen();
            }
            Befehl::VollbildUmschalten => {
                self.z.vollbild = !self.z.vollbild;
                self.z.ansehen.vollbild_an = false;
                self.auftrag(Auftrag::Vollbild(self.z.vollbild));
            }
            Befehl::FensterMerken(groesse) => {
                if self.z.einstellungen.fenster != groesse {
                    self.z.einstellungen.fenster = groesse;
                    self.einstellungen();
                }
            }
            Befehl::EinfuehrungZeigen(an) => {
                self.z.einstellungen.einfuehrung_gesehen = !an;
                self.einstellungen();
            }
            Befehl::UpdateTaeglichSuchen => {
                self.z.rundum.update = self.bekanntes_update();
                if self.z.einstellungen.updates.gesucht != Some(self.z.jetzt.uhr.date()) {
                    self.aussen(befehl);
                }
            }
            Befehl::UpdateSuchen => {
                if matches!(self.z.rundum.update, Update::Nichts | Update::Gefunden(_)) {
                    self.z.rundum.update = Update::Sucht;
                    self.aussen(befehl);
                }
            }
            Befehl::UpdateLaden => match self.z.rundum.update {
                Update::Gefunden(version) => {
                    self.z.rundum.update = Update::Laedt(version, 0);
                    self.aussen(befehl);
                }
                Update::Nichts | Update::Sucht => self.aussen(befehl),
                Update::Laedt(..) | Update::Bereit(_) => {}
            },
            Befehl::UpdateSpaeter => self.z.rundum.update_spaeter = true,
            Befehl::NeuStarten => {
                if matches!(self.z.rundum.update, Update::Bereit(_)) {
                    self.aussen(befehl);
                }
            }
            Befehl::ProblemMelden => {
                self.z.rundum.absturz = false;
                self.aussen(befehl);
            }
            Befehl::MeldungOeffnen(_) => {
                self.z.rundum.bericht = None;
                self.aussen(befehl);
            }
            Befehl::AbsturzGelesen => self.z.rundum.absturz = false,
            Befehl::VerknuepfungAnlegen | Befehl::ProtokollOeffnen => self.aussen(befehl),
            _ => {}
        }
    }

    pub(super) fn rundum_gemeldet(&mut self, meldung: Meldung) {
        match meldung {
            Meldung::UpdateGesucht(gefunden) => {
                let gefunden = gefunden.filter(|v| *v > Version::laufende());
                let updates = Updates {
                    gesucht: Some(self.z.jetzt.uhr.date()),
                    gefunden: gefunden.map(|v| v.to_string()),
                };
                if self.z.einstellungen.updates != updates {
                    self.z.einstellungen.updates = updates;
                    self.einstellungen();
                }
                let bisher = self.z.rundum.update;
                self.z.rundum.update = match (bisher, gefunden) {
                    (Update::Bereit(_), _) => return,
                    (Update::Laedt(_, prozent), Some(v)) => Update::Laedt(v, prozent),
                    (_, Some(v)) => Update::Gefunden(v),
                    (_, None) => Update::Nichts,
                };
                if gefunden.is_none() && matches!(bisher, Update::Sucht | Update::Laedt(..)) {
                    self.hinweis(Hinweis::KeinUpdate(Version::laufende()));
                }
            }
            Meldung::UpdateLaedt(prozent) => {
                if let Update::Laedt(version, _) = self.z.rundum.update {
                    self.z.rundum.update = Update::Laedt(version, prozent.min(100));
                }
            }
            Meldung::UpdateBereit(version) => {
                self.z.rundum.update = Update::Bereit(version);
                self.z.rundum.update_spaeter = false;
            }
            Meldung::UpdateGescheitert(grund) => {
                self.z.rundum.update = self.bekanntes_update();
                self.hinweis(Hinweis::UpdateGescheitert(grund));
            }
            Meldung::VerknuepfungAngelegt => self.hinweis(Hinweis::VerknuepfungAngelegt),
            Meldung::Abgestuerzt => self.z.rundum.absturz = true,
            Meldung::BerichtFertig(text) => {
                // Wer inzwischen beim Aussuchen ist, wird nicht unterbrochen
                if self.z.einstellungen_offen.is_some() || self.z.ansicht == Ansicht::Start {
                    self.z.rundum.bericht = Some(text);
                }
            }
            _ => {}
        }
    }

    /// Was die letzte Suche gefunden hat, solange es noch neuer ist als dieses Programm.
    fn bekanntes_update(&self) -> Update {
        let gefunden = self.z.einstellungen.updates.gefunden.as_deref();
        match gefunden.and_then(Version::lesen) {
            Some(v) if v > Version::laufende() => Update::Gefunden(v),
            _ => Update::Nichts,
        }
    }

    /// Bisher vorgeschlagene Ausschnitte gelten nicht mehr. Für das Foto, das zu sehen ist, und das
    /// nächste kommen gleich neue. Was behalten oder selbst zugeschnitten ist, bleibt, wie es war.
    fn neu_vorschlagen(&mut self) {
        for info in self.z.bestand.values_mut().flatten() {
            info.vorschlag = None;
        }
        if !self.z.einstellungen.bedienung.schlauer_ausschnitt {
            // Darauf wartet jetzt kein frühes Ja mehr
            let infos: Vec<_> = self.z.bestand.values().flatten().cloned().collect();
            self.fruehes_ja_festhalten(infos.iter());
        }
        if self.z.ansicht == Ansicht::Aussuchen
            && let Some(foto) = self.aktuell()
        {
            self.laden(foto);
        }
    }
}
