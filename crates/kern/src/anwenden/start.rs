//! Startseite: anlegen, weitermachen, umbenennen, entfernen, rückgängig.

use std::path::PathBuf;

use super::Lauf;
use crate::auswahl::{Auswahl, AuswahlId, Entscheidung, FotoId, auswahl_name};
use crate::befehl::{Auftrag, Befehl, Hinweis};
use crate::zustand::{Ansicht, StartSchritt, Zeit, zufall};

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
        self.entwurf_behalten();
        self.z.entwurf = Some(self.frischer_entwurf());
        self.z.ansicht = Ansicht::Ordner;
        self.zielordner_pruefen();
    }

    /// Womit eine neue Auswahl beginnt. „Wie zuletzt“ meint die letzte eigene: Rahmen und Zielordner
    /// einer Collage gelten nur für sie.
    pub(super) fn frischer_entwurf(&self) -> Auswahl {
        let mut neu = Auswahl::neu(neue_kennung(self.z.jetzt), self.z.jetzt.uhr);
        let mut eigene = self.z.auswahlen.iter().filter(|a| a.uebergabe.is_none());
        if self.z.einstellungen.wie_zuletzt
            && let Some(letzte) = eigene.next()
        {
            neu.uebernehmen(letzte.vorgaben());
        }
        if neu.ablage.ort.is_empty() {
            neu.ablage.ort = self.z.einstellungen.zielordner.clone();
        }
        neu
    }

    /// Macht aus dem Entwurf eine Auswahl wie jede andere. Ohne Ordner ist nichts vorbereitet, dann
    /// verschwindet er. Eine Übergabe hat ihn schon eingerichtet, er bleibt.
    pub(super) fn entwurf_aufnehmen(&mut self) -> Option<AuswahlId> {
        let leer = |a: &mut Auswahl| a.ordner.is_empty() && a.uebergabe.is_none();
        if self.z.entwurf.take_if(leer).is_some() {
            return None;
        }
        self.entwurf_eintragen()
    }

    pub(super) fn entwurf_eintragen(&mut self) -> Option<AuswahlId> {
        let mut neu = self.z.entwurf.take()?;
        let id = neu.id.clone();
        neu.geaendert = self.z.jetzt.uhr;
        if self.z.alles_gelesen(&neu) {
            neu.aktuell = self.z.naechstes(&neu, None);
        }
        self.z.offen = Some(id.clone());
        self.z.auswahlen.insert(0, neu);
        Some(id)
    }

    /// Bevor etwas anderes an die Stelle des Entwurfs tritt.
    fn entwurf_behalten(&mut self) {
        self.ordner_uebernehmen();
        if let Some(id) = self.entwurf_aufnehmen() {
            let name = self.z.auswahlen[0].name.clone();
            self.auftrag(Auftrag::StandSofortSichern(id));
            self.hinweis(Hinweis::Pausiert(name));
        }
    }

    pub(super) fn startseite(&mut self) {
        self.ordner_uebernehmen();
        let verworfen = self.z.entwurf.is_some() && self.entwurf_aufnehmen().is_none();
        if !verworfen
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
        self.entwurf_behalten();
        self.z.offen = Some(id);
        self.z.ansehen.mit_hinweis.clear();
        self.ansicht_leeren();
        self.z.ansicht = Ansicht::Aussuchen;
        self.fehlende_ordner_lesen();
        if self.nur_vorbereitet() {
            // Seit dem Merken kann sich die Reihenfolge geändert haben, etwa durch Aufnahmezeiten.
            self.auswahl(|a| a.aktuell = None);
            if self.z.aktiv().is_some_and(|a| self.z.fotos(a).is_empty()) {
                self.z.ansicht = Ansicht::Ordner;
                return self.hinweis(Hinweis::KeineFotos);
            }
        }
        if !self.ohne_ziel() {
            self.foto_pruefen();
            self.vergleich_fortsetzen();
        }
    }

    /// Die offene Auswahl war noch nie beim Aussuchen, und alle ihre Fotos sind bekannt.
    fn nur_vorbereitet(&self) -> bool {
        self.z.aktiv().is_some_and(|a| {
            a.dauer_ms == 0 && a.fotos.is_empty() && a.verlauf.is_empty() && self.z.alles_gelesen(a)
        })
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
        let Some(name) = auswahl_name(name) else {
            return;
        };
        let Some(a) = self.z.auswahlen.iter_mut().find(|a| a.id == *id) else {
            return;
        };
        if a.name == name {
            return;
        }
        let vorher = std::mem::replace(&mut a.name, name.clone());
        self.z.start_verlauf.push(StartSchritt::Umbenannt {
            id: id.clone(),
            vorher,
        });
        self.auftrag(Auftrag::StandSichern(id.clone()));
        self.hinweis(Hinweis::Umbenannt(name));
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

/// Eine Kennung, die es noch nie gab: der Zeitpunkt und eine Zufallszahl.
///
/// Der Zeitpunkt allein genügt nicht. Die Uhr lässt sich zurückstellen, und eine frühere Kennung
/// steckt noch in vielem, das `kern` nicht sieht: entfernte Auswahlen im eigenen Papierkorb,
/// unlesbare Stände, fertige Bilder im Zielordner und Ordner, die gerade gelesen werden.
///
/// Zuletzt gleichzeitig geänderte Auswahlen ordnet das Laden nach der Kennung. Mit `ms` stehen sie
/// auch dann so, wie sie angelegt wurden.
pub(super) fn neue_kennung(jetzt: Zeit) -> AuswahlId {
    let tag = jetzt.uhr.format("%Y%m%d-%H%M%S");
    AuswahlId(format!("{tag}-{:010}-{:016x}", jetzt.ms, zufall()))
}

/// Normalisiert einen Ordnerpfad wie [`FotoId::neu`], ohne Laufwerksbuchstaben und Schlussstrich.
pub(crate) fn ohne_laufwerk(pfad: &str) -> String {
    let ohne = match pfad.as_bytes() {
        [b, b':', ..] if b.is_ascii_alphabetic() => &pfad[2..],
        _ => pfad,
    };
    ohne.replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}

/// Zerlegt eine `FotoId` in den normalisierten Pfadteil und den Abdruck `groesse|geaendert`.
pub(crate) fn foto_id_teile(id: &FotoId) -> Option<(&str, &str)> {
    let text = id.als_text();
    let (vor, _) = text.rsplit_once('|')?;
    let (pfad, _) = vor.rsplit_once('|')?;
    Some((pfad, &text[pfad.len() + 1..]))
}

pub(crate) fn relativ_zu<'a>(foto_pfad: &'a str, ordner_norm: &str) -> Option<&'a str> {
    foto_pfad.strip_prefix(ordner_norm)?.strip_prefix('\\')
}
