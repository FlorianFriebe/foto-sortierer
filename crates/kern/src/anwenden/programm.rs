//! Einstellungen und alles rund ums Programm.

use super::Lauf;
use crate::befehl::{Auftrag, Befehl};

impl Lauf<'_> {
    pub(super) fn befehl_programm(&mut self, befehl: Befehl) {
        match befehl {
            Befehl::EinstellungenOeffnen(bereich) => self.z.einstellungen_offen = Some(bereich),
            Befehl::EinstellungenSetzen(neu) => {
                self.z.einstellungen = *neu;
                self.einstellungen();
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
            Befehl::VerknuepfungAnlegen => self.fehlt("Verknüpfung anlegen"),
            Befehl::UpdateSuchen | Befehl::UpdateLaden => self.fehlt("Updates"),
            Befehl::ProblemMelden => self.fehlt("Problem melden"),
            Befehl::ProtokollOeffnen => self.fehlt("Protokoll öffnen"),
            _ => {}
        }
    }
}
