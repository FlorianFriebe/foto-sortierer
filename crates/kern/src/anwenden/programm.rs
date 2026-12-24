//! Einstellungen und alles rund ums Programm.

use super::Lauf;
use crate::befehl::{Auftrag, Befehl};
use crate::zustand::{Ansicht, Zustand};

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
            Befehl::VerknuepfungAnlegen
            | Befehl::UpdateSuchen
            | Befehl::UpdateLaden
            | Befehl::ProblemMelden
            | Befehl::ProtokollOeffnen => self.aussen(befehl),
            _ => {}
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
