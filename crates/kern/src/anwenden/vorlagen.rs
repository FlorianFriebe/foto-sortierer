//! Vorlagen.

use super::{Lauf, entfernen};
use crate::auswahl::Auswahl;
use crate::befehl::{Befehl, Hinweis};
use crate::einstellungen::Vorlage;

impl Lauf<'_> {
    pub(super) fn befehl_vorlagen(&mut self, befehl: Befehl) {
        match befehl {
            Befehl::VorlageMerken(name) => self.vorlage_merken(name),
            Befehl::VorlageAnwenden(nr) => {
                if let Some(vorlage) = self.z.einstellungen.vorlagen.get(nr) {
                    let vorgaben = vorlage.vorgaben.clone();
                    self.auswahl_und_bilder(|a| a.uebernehmen(vorgaben));
                }
            }
            Befehl::VorlageEntfernen(nr) => {
                if entfernen(&mut self.z.einstellungen.vorlagen, nr) {
                    self.einstellungen();
                }
            }
            _ => {}
        }
    }

    pub(super) fn vorlage_merken(&mut self, name: String) {
        let Some(vorgaben) = self.z.aktiv().map(Auswahl::vorgaben) else {
            return;
        };
        let name = match name.trim() {
            "" => format!("Vorlage {}", self.z.einstellungen.vorlagen.len() + 1),
            name => name.to_owned(),
        };
        let vorlagen = &mut self.z.einstellungen.vorlagen;
        vorlagen.retain(|v| v.name != name);
        vorlagen.push(Vorlage {
            name: name.clone(),
            vorgaben,
        });
        self.einstellungen();
        self.hinweis(Hinweis::Gemerkt(name));
    }
}
