//! Startseite: anlegen, weitermachen, umbenennen, entfernen, rückgängig.

use std::path::PathBuf;

use super::Lauf;
use crate::auswahl::{Auswahl, AuswahlId, Entscheidung, FotoId};
use crate::befehl::{Auftrag, Befehl, Hinweis};
use crate::zustand::{Ansicht, StartSchritt};

impl Lauf<'_> {
    pub(super) fn befehl_start(&mut self, befehl: Befehl) {
        match befehl {
            Befehl::NeueAuswahl => self.neue_auswahl(),
            Befehl::Startseite => self.startseite(),
            Befehl::Weitermachen(id) => self.weitermachen(id),
            Befehl::Umbenennen(id, name) => self.umbenennen(&id, &name),
            Befehl::AuswahlEntfernen(id) => self.auswahl_entfernen(id),
            _ => {}
        }
    }

    pub(super) fn neue_auswahl(&mut self) {
        let uhr = self.z.jetzt.uhr;
        let grund = uhr.format("%Y%m%d-%H%M%S").to_string();
        let mut id = AuswahlId(grund.clone());
        let mut nr = 2;
        while self.z.auswahlen.iter().any(|a| a.id == id) {
            id = AuswahlId(format!("{grund}-{nr}"));
            nr += 1;
        }
        let mut neu = Auswahl::neu(id, uhr);
        if self.z.einstellungen.wie_zuletzt
            && let Some(letzte) = self.z.auswahlen.first()
        {
            neu.uebernehmen(letzte.vorgaben());
        }
        if neu.ablage.ort.is_empty() {
            neu.ablage.ort = self.z.einstellungen.zielordner.clone();
        }
        self.z.entwurf = Some(neu);
        self.z.ansicht = Ansicht::Ordner;
    }

    pub(super) fn startseite(&mut self) {
        if self.z.entwurf.take().is_none()
            && let Some((id, name)) = self.z.aktiv().map(|a| (a.id.clone(), a.name.clone()))
        {
            // auch die Lücken in den Nummern schließen, siehe Entscheidung 0008
            self.auswahl_und_bilder(|_| {});
            self.nach_vorn();
            self.auftrag(Auftrag::StandSofortSichern(id));
            self.hinweis(Hinweis::Pausiert(name));
        }
        self.ansicht_leeren();
        self.z.ansicht = Ansicht::Start;
    }

    pub(super) fn weitermachen(&mut self, id: AuswahlId) {
        if !self.z.auswahlen.iter().any(|a| a.id == id) {
            return;
        }
        self.z.entwurf = None;
        self.z.offen = Some(id);
        self.z.ansehen.mit_hinweis.clear();
        self.ansicht_leeren();
        self.z.ansicht = Ansicht::Aussuchen;
        self.fehlende_ordner_lesen();
        self.foto_pruefen();
    }

    pub(super) fn fehlende_ordner_lesen(&mut self) {
        let fehlende: Vec<_> = self
            .z
            .aktiv()
            .into_iter()
            .flat_map(|a| &a.ordner)
            .filter(|o| !self.z.bestand.contains_key(&o.pfad))
            .map(|o| PathBuf::from(&o.pfad))
            .collect();
        for pfad in fehlende {
            self.auftrag(Auftrag::OrdnerLesen {
                pfad,
                neu_fuer: None,
            });
        }
    }

    pub(super) fn umbenennen(&mut self, id: &AuswahlId, name: &str) {
        let name = name.trim();
        let Some(a) = self.z.auswahlen.iter_mut().find(|a| a.id == *id) else {
            return;
        };
        if name.is_empty() || a.name == name {
            return;
        }
        let vorher = std::mem::replace(&mut a.name, name.to_owned());
        self.z.start_verlauf.push(StartSchritt::Umbenannt {
            id: id.clone(),
            vorher,
        });
        self.auftrag(Auftrag::StandSichern(id.clone()));
        self.hinweis(Hinweis::Umbenannt(name.to_owned()));
    }

    pub(super) fn auswahl_entfernen(&mut self, id: AuswahlId) {
        let Some(stelle) = self.z.auswahlen.iter().position(|a| a.id == id) else {
            return;
        };
        let auswahl = self.z.auswahlen.remove(stelle);
        let name = auswahl.name.clone();
        let war_offen = self.z.offen.as_ref() == Some(&id);
        if war_offen {
            self.z.offen = None;
            self.z.ansicht = Ansicht::Start;
        }
        self.z.start_verlauf.push(StartSchritt::Entfernt {
            stelle,
            auswahl: Box::new(auswahl),
            war_offen,
        });
        self.auftrag(Auftrag::StandAblegen(id));
        self.hinweis(Hinweis::AuswahlEntfernt(name));
    }

    pub(super) fn start_rueckgaengig(&mut self) {
        let Some(schritt) = self.z.start_verlauf.pop() else {
            return self.hinweis(Hinweis::NichtsRueckgaengig);
        };
        match schritt {
            StartSchritt::Umbenannt { id, vorher } => {
                if let Some(a) = self.z.auswahlen.iter_mut().find(|a| a.id == id) {
                    a.name = vorher;
                    self.auftrag(Auftrag::StandSichern(id));
                }
            }
            StartSchritt::Entfernt {
                stelle,
                auswahl,
                war_offen,
            } => {
                let id = auswahl.id.clone();
                let abgleichen = auswahl
                    .fotos
                    .values()
                    .any(|f| f.datei.is_some() || f.entscheidung == Some(Entscheidung::Ja));
                let ort = stelle.min(self.z.auswahlen.len());
                self.z.auswahlen.insert(ort, *auswahl);
                if war_offen && self.z.offen.is_none() {
                    self.z.offen = Some(id.clone());
                }
                self.auftrag(Auftrag::StandSichern(id.clone()));
                if abgleichen {
                    self.auftrag(Auftrag::Abgleichen(id));
                }
                self.hinweis(Hinweis::WiederDa(1));
            }
            StartSchritt::OrdnerErsetzt(ersetzung) => self.ersetzen_zuruecknehmen(*ersetzung),
        }
    }
}

/// Normalisiert einen Ordnerpfad wie [`FotoId::neu`], ohne Laufwerksbuchstaben und Schlussstrich.
pub(super) fn ohne_laufwerk(pfad: &str) -> String {
    let ohne = match pfad.as_bytes() {
        [b, b':', ..] if b.is_ascii_alphabetic() => &pfad[2..],
        _ => pfad,
    };
    ohne.replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}

/// Zerlegt eine `FotoId` in den normalisierten Pfadteil und den Abdruck `groesse|geaendert`.
pub(super) fn foto_id_teile(id: &FotoId) -> Option<(&str, &str)> {
    let text = id.als_text();
    let (vor, _) = text.rsplit_once('|')?;
    let (pfad, _) = vor.rsplit_once('|')?;
    Some((pfad, &text[pfad.len() + 1..]))
}

pub(super) fn relativ_zu<'a>(foto_pfad: &'a str, ordner_norm: &str) -> Option<&'a str> {
    foto_pfad.strip_prefix(ordner_norm)?.strip_prefix('\\')
}
