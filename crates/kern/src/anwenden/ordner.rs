//! Ordner der Auswahl.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::Lauf;
use super::ersetzen::vergleichbar;
use crate::auswahl::{AuswahlId, Entscheidung, FotoId, OrdnerWahl};
use crate::befehl::{Auftrag, Befehl, Hinweis};
use crate::namen::natuerlich;
use crate::verlauf::{Schritt, setzen};
use crate::zustand::{Anforderung, AnforderungStand, Ansicht, FotoInfo};

impl Lauf<'_> {
    pub(super) fn befehl_ordner(&mut self, befehl: Befehl) {
        match befehl {
            Befehl::OrdnerSuchen => self.auftrag(Auftrag::OrdnerSuchen),
            Befehl::OrdnerHinzufuegen(pfade) => {
                let neue = self.anfordern(pfade);
                if !neue.is_empty() {
                    self.auftrag(Auftrag::OrdnerKlaeren(neue));
                }
            }
            Befehl::OrdnerUmschalten(pfad) => {
                self.auswahl_und_bilder(|a| {
                    if let Some(o) = a.ordner.iter_mut().find(|o| o.pfad == pfad) {
                        o.gewaehlt = !o.gewaehlt;
                    }
                });
            }
            Befehl::NurDiesenStarten(pfad) => {
                self.auswahl_und_bilder(|a| {
                    for o in &mut a.ordner {
                        o.gewaehlt = o.pfad == pfad;
                    }
                });
                self.starten();
            }
            Befehl::OrdnerFotoZeigen { ordner, foto } => self.ordner_foto_zeigen(&ordner, &foto),
            Befehl::OrdnerExportieren(pfad) => {
                let mut fotos = self.im_ordner(&pfad, Some(Entscheidung::Ja));
                // Was durch Zeitraum oder Lage herausfiel, liegt auch nicht im Zielordner.
                if let Some(a) = self.z.aktiv() {
                    let raus = self.z.ausgeschlossen(a);
                    fotos.retain(|f| !raus.contains(f));
                }
                self.exportieren(fotos);
            }
            Befehl::NeinsNochmal(pfad) => {
                let fotos = self.im_ordner(&pfad, Some(Entscheidung::Nein));
                let anzahl = fotos.len();
                self.zuruecksetzen(pfad, &fotos);
                self.hinweis(Hinweis::WiederOffen(anzahl));
            }
            Befehl::GanzVonVorn(pfad) => {
                let fotos = self.im_ordner(&pfad, None);
                self.zuruecksetzen(pfad.clone(), &fotos);
                self.hinweis(Hinweis::VonVorn(OrdnerWahl::neu(pfad).name().into()));
            }
            Befehl::OrdnerEntfernen(pfad) => {
                self.auswahl_und_bilder(|a| a.ordner.retain(|o| o.pfad != pfad));
                self.hinweis(Hinweis::OrdnerAusListe(OrdnerWahl::neu(pfad).name().into()));
            }
            Befehl::Starten => self.starten(),
            _ => {}
        }
    }

    /// Lädt ein Foto für die große Vorschau, dazu seine Nachbarn zum Blättern. Kommt das zu spät,
    /// wird schon ausgesucht, und das geht vor.
    fn ordner_foto_zeigen(&mut self, ordner: &str, foto: &FotoId) {
        if !matches!(self.z.ansicht, Ansicht::Ordner | Ansicht::Aussuchen) {
            return;
        }
        let Some(fotos) = self.z.bestand.get(ordner) else {
            return;
        };
        let Some(hier) = fotos.iter().position(|f| f.id == *foto) else {
            return;
        };
        if self.z.ansicht == Ansicht::Aussuchen {
            // Beim Aussuchen kommt es nur dazu. Das Foto, das dran ist, bleibt das erste.
            let dran = self.aktuell();
            for id in dran.into_iter().chain([foto.clone()]) {
                self.auftrag(Auftrag::Laden(id));
            }
            return;
        }
        let anzahl = fotos.len();
        let reihe = [hier, (hier + 1) % anzahl, (hier + anzahl - 1) % anzahl];
        for id in reihe.map(|nr| fotos[nr].id.clone()) {
            self.auftrag(Auftrag::Laden(id));
        }
    }

    pub(super) fn starten(&mut self) {
        let leer = self.z.aktiv().is_none_or(|a| self.z.fotos(a).is_empty());
        if leer {
            return self.hinweis(Hinweis::KeineFotos);
        }
        if self.ohne_ziel() {
            return;
        }
        if self.entwurf_aufnehmen().is_none() {
            self.nach_vorn();
        }
        self.ansicht_leeren();
        self.z.ansicht = Ansicht::Aussuchen;
        self.auswahl_und_bilder(|_| {});
        self.foto_pruefen();
    }

    /// Fotos eines Ordners mit dieser Entscheidung, `None` nimmt alle entschiedenen.
    pub(super) fn im_ordner(&self, pfad: &str, entscheidung: Option<Entscheidung>) -> Vec<FotoId> {
        let (Some(a), Some(fotos)) = (self.z.aktiv(), self.z.bestand.get(pfad)) else {
            return Vec::new();
        };
        fotos
            .iter()
            .filter(|f| match a.entscheidung(&f.id) {
                None => false,
                e => entscheidung.is_none() || e == entscheidung,
            })
            .map(|f| f.id.clone())
            .collect()
    }

    pub(super) fn zuruecksetzen(&mut self, ordner: String, fotos: &[FotoId]) {
        if fotos.is_empty() {
            return;
        }
        self.auswahl_und_bilder(|a| {
            let vorher: Vec<_> = fotos.iter().map(|f| setzen(a, f, None, false)).collect();
            for v in &vorher {
                if v.entscheidung == Some(Entscheidung::Ja) {
                    a.fotos.entry(v.foto.clone()).or_default().bleibt = true;
                }
            }
            a.verlauf.push(Schritt::OrdnerZurueck { ordner, vorher });
        });
    }

    /// Merkt sich, in welcher Reihenfolge gewählt wurde. Zurück kommt, was davon noch zu klären ist.
    fn anfordern(&mut self, mut pfade: Vec<PathBuf>) -> Vec<PathBuf> {
        let Some(auswahl) = self.z.aktiv().map(|a| a.id.clone()) else {
            return Vec::new();
        };
        let alle = &mut self.z.angefordert;
        let unterwegs = alle.iter().filter(|x| x.auswahl == auswahl && !x.geklaert);
        let mut unterwegs: HashSet<_> = unterwegs.map(|x| vergleichbar(&x.pfad)).collect();
        pfade.retain(|pfad| {
            let pfad = pfad.to_string_lossy().into_owned();
            let neu = unterwegs.insert(vergleichbar(&pfad));
            if neu {
                alle.push(Anforderung {
                    auswahl: auswahl.clone(),
                    pfad,
                    geklaert: false,
                    stand: AnforderungStand::Laeuft,
                });
            }
            neu
        });
        pfade
    }

    /// Erst jetzt steht fest, welche Ordner gewählt sind. Jeder wird einmal gelesen, auch wenn viele
    /// Fotos daraus und er selbst dabei waren.
    pub(super) fn ordner_geklaert(&mut self, pfade: Vec<(PathBuf, PathBuf)>) {
        for (pfad, ordner) in pfade {
            let pfad = pfad.to_string_lossy();
            let name = ordner.to_string_lossy();
            if pfad != name {
                self.liste_berichtigen(&pfad, &name);
            }
            while let Some(nr) = {
                let mut alle = self.z.angefordert.iter();
                alle.position(|x| !x.geklaert && x.pfad == pfad)
            } {
                if let Some(auftrag) = self.anforderung_geklaert(nr, &ordner) {
                    self.auftrag(auftrag);
                }
            }
        }
    }

    /// Die Anforderung meint diesen Ordner. `None`: Er wird für ihre Auswahl schon gelesen.
    fn anforderung_geklaert(&mut self, nr: usize, ordner: &Path) -> Option<Auftrag> {
        let mut neu = self.z.angefordert.remove(nr);
        let mut auswahlen = self.z.auswahlen.iter().chain(&self.z.entwurf);
        let a = auswahlen.find(|a| a.id == neu.auswahl)?;
        let name = ordner.to_string_lossy();
        let gleich = |pfad: &str| vergleichbar(pfad) == vergleichbar(&name);
        let gelistet = a.ordner.iter().find(|o| gleich(&o.pfad));

        let alle = &mut self.z.angefordert;
        let mut derselbe = alle
            .iter_mut()
            .filter(|x| x.geklaert && x.auswahl == neu.auswahl && gleich(&x.pfad));
        if let Some(laeuft) = derselbe.find(|x| x.stand != AnforderungStand::Da) {
            if neu.stand != AnforderungStand::Uebernommen
                && laeuft.stand == AnforderungStand::Uebernommen
            {
                // Noch einmal gewählt, da ist auch eine Antwort fällig.
                laeuft.stand = AnforderungStand::Erneut;
            }
            return None;
        }
        // Windows unterscheidet Groß und Klein nicht. Es bleibt bei der Schreibweise der Liste.
        let pfad = gelistet.map_or_else(|| ordner.to_owned(), |o| PathBuf::from(&o.pfad));
        neu.pfad = pfad.to_string_lossy().into_owned();
        neu.geklaert = true;
        if neu.stand != AnforderungStand::Uebernommen {
            neu.stand = if gelistet.is_some() {
                AnforderungStand::Erneut
            } else {
                AnforderungStand::Laeuft
            };
        }
        let neu_fuer = Some(neu.auswahl.clone());
        let veraltet = |x: &Anforderung| {
            neu.stand == AnforderungStand::Laeuft
                && x.geklaert
                && x.auswahl == neu.auswahl
                && x.pfad == neu.pfad
        };
        let davor = alle[..nr].iter().filter(|x| veraltet(x)).count();
        alle.retain(|x| !veraltet(x));
        alle.insert(nr - davor, neu);
        Some(Auftrag::OrdnerLesen { pfad, neu_fuer })
    }

    /// Eine Auswahl wurde verlassen, bevor feststand, dass `pfad` eine Datei ist. In ihre Liste
    /// gehört der Ordner darum.
    fn liste_berichtigen(&mut self, pfad: &str, ordner: &str) {
        self.z.nicht_erreichbar.remove(pfad);
        let mut geaendert = Vec::new();
        for a in &mut self.z.auswahlen {
            if berichtigen(&mut a.ordner, pfad, ordner) {
                geaendert.push(a.id.clone());
            }
        }
        if let Some(a) = &mut self.z.entwurf {
            berichtigen(&mut a.ordner, pfad, ordner);
        }
        for id in geaendert {
            self.auftrag(Auftrag::StandSichern(id));
        }
    }

    /// Die aktive Auswahl wird verlassen. Was für sie noch gelesen wird, kommt schon jetzt in ihre
    /// Liste, sonst ginge es verloren. Ungeklärtes steht dort so, wie es gewählt wurde.
    pub(super) fn ordner_uebernehmen(&mut self) {
        let Some(a) = self.z.aktiv() else {
            return;
        };
        let id = a.id.clone();
        let gelistet: HashSet<_> = a.ordner.iter().map(|o| vergleichbar(&o.pfad)).collect();
        let mut offene = Vec::new();
        for x in &mut self.z.angefordert {
            if x.auswahl != id || x.stand != AnforderungStand::Laeuft {
                continue;
            }
            if gelistet.contains(&vergleichbar(&x.pfad)) {
                x.stand = AnforderungStand::Erneut;
            } else {
                x.stand = AnforderungStand::Uebernommen;
                offene.push(x.pfad.clone());
            }
        }
        self.einordnen(offene);
    }

    /// Trägt Ordner in die aktive Auswahl ein, jeden vor allen, die nach ihm gewählt wurden.
    fn einordnen(&mut self, pfade: Vec<String>) {
        let Some(a) = self.z.aktiv().filter(|_| !pfade.is_empty()) else {
            return;
        };
        let mut raenge: HashMap<String, usize> = HashMap::new();
        for (nr, x) in self.z.angefordert.iter().enumerate() {
            let zaehlt = matches!(
                x.stand,
                AnforderungStand::Da | AnforderungStand::Uebernommen
            );
            if zaehlt && x.auswahl == a.id {
                raenge.entry(x.pfad.clone()).or_insert(nr);
            }
        }
        self.auswahl(|a| {
            for pfad in pfade {
                let hier = raenge.get(&pfad);
                let spaeter = |o: &OrdnerWahl| hier.is_some() && raenge.get(&o.pfad) > hier;
                let stelle = a.ordner.iter().position(spaeter);
                let stelle = stelle.unwrap_or(a.ordner.len());
                a.ordner.insert(stelle, OrdnerWahl::neu(pfad));
            }
        });
    }

    /// Ein Ordner ist gelesen oder nicht erreichbar. Stand er schon vorher in der Liste, weil die
    /// Auswahl verlassen wurde, sagt das `true`. Ohne `fuer` gilt es für alle Auswahlen.
    pub(super) fn anforderung_erledigt(&mut self, pfad: &str, fuer: Option<&AuswahlId>) -> bool {
        let gemeint = |x: &Anforderung| {
            x.geklaert && x.pfad == pfad && fuer.is_none_or(|id| x.auswahl == *id)
        };
        let mut uebernommen = false;
        self.z.angefordert.retain_mut(|x| {
            if !gemeint(x) {
                return true;
            }
            uebernommen |= x.stand == AnforderungStand::Uebernommen;
            let zaehlt = matches!(x.stand, AnforderungStand::Laeuft | AnforderungStand::Da);
            x.stand = AnforderungStand::Da;
            zaehlt
        });
        uebernommen
    }

    /// Ist nichts mehr unterwegs, zählt auch die Reihenfolge nicht mehr.
    pub(super) fn anforderungen_aufraeumen(&mut self) {
        let alle = &mut self.z.angefordert;
        if alle.iter().all(|x| x.stand == AnforderungStand::Da) {
            alle.clear();
        }
    }

    /// Nimmt die Fotos eines Ordners auf. Was über eines schon ermittelt ist, gilt weiter, solange
    /// sich seine Datei nicht geändert hat.
    pub(super) fn in_den_bestand(&mut self, ordner: String, mut fotos: Vec<FotoInfo>) {
        if let Some(bisher) = self.z.bestand.get(&ordner) {
            let bisher: HashMap<_, _> = bisher.iter().map(|f| (&f.id, f)).collect();
            for foto in &mut fotos {
                if let Some(bekannt) = bisher.get(&foto.id)
                    && bekannt.geaendert == foto.geaendert
                {
                    foto.angaben_von(bekannt);
                }
            }
        }
        // Dasselbe Foto kann auch über einen anderen Ordner bekannt sein, mit altem Inhalt.
        let neue: HashMap<_, _> = fotos.iter().map(|f| (&f.id, f)).collect();
        for (_, andere) in self.z.bestand.iter_mut().filter(|(o, _)| **o != ordner) {
            let mut umsortieren = false;
            for foto in andere.iter_mut() {
                if let Some(neu) = neue.get(&foto.id)
                    && neu.geaendert != foto.geaendert
                {
                    foto.angaben_von(neu);
                    umsortieren = true;
                }
            }
            if umsortieren {
                sortieren(andere);
            }
        }
        sortieren(&mut fotos);
        self.z.bestand.insert(ordner, fotos);
    }

    pub(super) fn ordner_gelesen(
        &mut self,
        ordner: String,
        fotos: Vec<FotoInfo>,
        neu_fuer: Option<AuswahlId>,
    ) {
        let name = OrdnerWahl::neu(ordner.as_str()).name().to_owned();
        let fuer_aktive = neu_fuer.is_some() && self.z.aktiv().map(|a| &a.id) == neu_fuer.as_ref();
        if fuer_aktive && fotos.is_empty() {
            if let Some(bisher) = self.z.bestand.get_mut(&ordner) {
                // Er war schon gelesen und ist inzwischen leer.
                bisher.clear();
                self.auftrag(Auftrag::Auswerten(ordner));
            }
            return self.hinweis(Hinweis::OrdnerOhneFotos(name));
        }
        let anzahl = fotos.len();
        self.in_den_bestand(ordner.clone(), fotos);
        self.auftrag(Auftrag::Auswerten(ordner.clone()));
        if fuer_aktive {
            let schon_da = self
                .z
                .aktiv()
                .is_some_and(|a| a.ordner.iter().any(|o| o.pfad == ordner));
            if schon_da {
                return self.hinweis(Hinweis::OrdnerSchonDa(name));
            }
            self.einordnen(vec![ordner]);
            self.hinweis(Hinweis::OrdnerDabei {
                name,
                fotos: anzahl,
            });
        }
    }
}

/// Ersetzt `pfad` in der Liste durch den Ordner. Steht der schon darin, bleibt nur ein Eintrag, an
/// der vorderen Stelle. `false`: `pfad` kam nicht vor.
fn berichtigen(liste: &mut Vec<OrdnerWahl>, pfad: &str, ordner: &str) -> bool {
    let Some(nr) = liste.iter().position(|o| o.pfad == pfad) else {
        return false;
    };
    let gleich = |o: &OrdnerWahl| o.pfad != pfad && vergleichbar(&o.pfad) == vergleichbar(ordner);
    if let Some(da) = liste.iter().position(gleich) {
        let gewaehlt = liste[nr].gewaehlt;
        liste[da].gewaehlt |= gewaehlt;
        liste.swap(nr.min(da), da);
        liste.remove(nr.max(da));
    } else {
        ordner.clone_into(&mut liste[nr].pfad);
    }
    true
}

/// Fotos kommen nach Aufnahmezeit, bei gleicher Zeit nach dem Namen.
pub(super) fn sortieren(fotos: &mut [FotoInfo]) {
    fotos.sort_by(|a, b| {
        a.zeit
            .cmp(&b.zeit)
            .then_with(|| natuerlich(&a.name, &b.name))
    });
}
