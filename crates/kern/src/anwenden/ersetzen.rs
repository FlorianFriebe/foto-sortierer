//! „Ordner suchen“: Ein Quellordner liegt jetzt woanders, alle Entscheidungen gelten dort weiter.
//!
//! Wiedererkannt wird ein Foto am Pfad innerhalb des Ordners, an Größe und Änderungszeit.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use super::Lauf;
use super::ordner::sortieren;
use super::start::{ohne_laufwerk, relativ_zu};
use crate::auswahl::{Auswahl, AuswahlId, Entscheidung, FotoId, FotoStand, OrdnerWahl};
use crate::befehl::{Auftrag, Befehl, Hinweis};
use crate::umzug::{bekannte, vertauschen};
use crate::verlauf::Schritt;
use crate::zustand::{Ansicht, Ersetzung, FotoInfo, StartSchritt, Zustand};

impl Lauf<'_> {
    pub(super) fn befehl_ersetzen(&mut self, befehl: Befehl) {
        match befehl {
            Befehl::OrdnerErsetzenSuchen { auswahl, alt } => {
                self.auftrag(Auftrag::OrdnerErsetzenSuchen { auswahl, alt });
            }
            Befehl::OrdnerErsetzen { auswahl, alt, neu } => self.ersatz_lesen(auswahl, alt, neu),
            _ => {}
        }
    }

    fn ersatz_lesen(&mut self, auswahl: AuswahlId, alt: String, neu: PathBuf) {
        if self.ersatz_moeglich(&auswahl, &alt, &neu.to_string_lossy()) {
            self.auftrag(Auftrag::OrdnerErsetzenLesen {
                pfad: neu,
                auswahl,
                alt,
            });
        }
    }

    /// Prüft, was ohne die Fotos schon feststeht, und meldet, warum es nicht geht.
    fn ersatz_moeglich(&mut self, id: &AuswahlId, alt: &str, neu: &str) -> bool {
        let Some(a) = self.z.auswahlen.iter().find(|a| a.id == *id) else {
            return false;
        };
        if !a.ordner.iter().any(|o| o.pfad == alt) {
            return false;
        }
        let gleich = |pfad: &str| vergleichbar(pfad) == vergleichbar(neu);
        let schon_da = a.ordner.iter().any(|o| o.pfad != alt && gleich(&o.pfad));
        if self.z.bestand.contains_key(alt) {
            // Während der Suche ist der alte Ordner wieder aufgetaucht.
            self.hinweis(Hinweis::WiederDa(1));
            return false;
        }
        if schon_da {
            let name = OrdnerWahl::neu(neu).name().into();
            self.hinweis(Hinweis::OrdnerSchonDa(name));
            return false;
        }
        if gleich(alt) {
            // Derselbe Ordner ist wieder da, da gibt es nichts umzustellen.
            self.auftrag(Auftrag::OrdnerLesen {
                pfad: PathBuf::from(alt),
                neu_fuer: None,
            });
            return false;
        }
        true
    }

    /// Der gewählte Ordner ist gelesen. Erst jetzt ändert sich etwas, und nur wenn er passt.
    pub(super) fn ersatz_gelesen(
        &mut self,
        id: AuswahlId,
        alt: String,
        neu: String,
        mut fotos: Vec<FotoInfo>,
    ) {
        if !self.ersatz_moeglich(&id, &alt, &neu) {
            return;
        }
        let name = OrdnerWahl::neu(neu.as_str()).name().to_owned();
        if fotos.is_empty() {
            return self.hinweis(Hinweis::OrdnerOhneFotos(name));
        }
        let Some((a_nr, nr)) = stelle(self.z, &id, &alt) else {
            return;
        };
        let umzug = Umzug::planen(self.z, &self.z.auswahlen[a_nr], nr, &neu, &fotos);
        // Ohne Entscheidungen kann auch nichts falsch zugeordnet werden.
        if umzug.gefunden == 0 && umzug.entschieden {
            return self.hinweis(Hinweis::OrdnerPasstNicht(name));
        }

        let offen = self.z.ansicht == Ansicht::Aussuchen
            && self.z.entwurf.is_none()
            && self.z.offen.as_ref() == Some(&id);
        let zu_sehen = self.z.aktuell().is_some_and(|f| self.z.foto(f).is_some());

        let jetzt = self.z.jetzt.uhr;
        let a = &mut self.z.auswahlen[a_nr];
        let nach = ohne_laufwerk(&neu);
        let mut schon_dort = bekannte(a);
        schon_dort.retain(|f| liegt_in(f.als_text(), &nach));
        umstellen(a, nr, &neu, &umzug.paare);
        a.geaendert = jetzt;

        // Liest eine andere Auswahl den Ordner schon, sind Maße und Aufnahmezeit bekannt. Ohne sie
        // hießen deren fertige Bilder bis zum Auswerten anders.
        let schon_gelesen = self.z.bestand.remove(&neu).unwrap_or_default();
        let mut bekannt: HashMap<_, _> = schon_gelesen
            .into_iter()
            .map(|f| (f.id.clone(), f))
            .collect();
        for foto in &mut fotos {
            if let Some(schon) = bekannt.remove(&foto.id) {
                *foto = schon;
            }
        }
        sortieren(&mut fotos);
        self.z.bestand.insert(neu.clone(), fotos);
        self.z.nicht_erreichbar.remove(&neu);
        let alt_fehler = self.z.nicht_erreichbar.get(&alt).cloned();
        self.vergessen_wenn_unbenutzt(&alt);
        self.z
            .start_verlauf
            .push(StartSchritt::OrdnerErsetzt(Box::new(Ersetzung {
                auswahl: id.clone(),
                alt,
                neu: neu.clone(),
                paare: umzug.paare,
                schon_dort,
                alt_fehler,
            })));
        self.auftrag(Auftrag::Auswerten(neu));
        self.auftrag(Auftrag::StandSofortSichern(id));
        self.hinweis(if umzug.gefunden == 0 {
            Hinweis::OrdnerUmgestellt(name)
        } else {
            Hinweis::OrdnerErsetzt {
                name,
                fehlend: umzug.fehlend,
                schon_entschieden: umzug.schon_entschieden,
            }
        });
        if offen && !zu_sehen {
            self.foto_pruefen();
        }
    }

    /// Nimmt nur das Ersetzen zurück. Was danach entschieden wurde, zieht mit zum alten Ordner um.
    pub(super) fn ersetzen_zuruecknehmen(&mut self, e: Ersetzung) {
        let Some((a_nr, nr)) = stelle(self.z, &e.auswahl, &e.neu) else {
            // Inzwischen aus der Liste genommen, da ist nichts mehr zurückzustellen.
            return self.hinweis(Hinweis::NichtsRueckgaengig);
        };
        if stelle(self.z, &e.auswahl, &e.alt).is_some() {
            return self.hinweis(Hinweis::NichtsRueckgaengig);
        }
        let (von, nach) = (ohne_laufwerk(&e.neu), ohne_laufwerk(&e.alt));
        let a = &self.z.auswahlen[a_nr];
        let andere = AndereOrdner::neu(self.z, a, nr);
        let mut paare = e.paare;
        let umgestellt: HashSet<_> = paare.iter().map(|(_, dort)| dort.clone()).collect();
        for foto in bekannte(a) {
            // Lag der alte Ordner im neuen, heißen Fotos darin schon richtig.
            let darin = liegt_in(&nach, &von) && liegt_in(foto.als_text(), &nach);
            let spaeter = !umgestellt.contains(&foto)
                && !e.schon_dort.contains(&foto)
                && !darin
                && !andere.vielleicht(&foto);
            if spaeter && let Some(frueher) = foto.umgezogen(&von, &nach) {
                paare.push((frueher, foto));
            }
        }

        let jetzt = self.z.jetzt.uhr;
        let a = &mut self.z.auswahlen[a_nr];
        umstellen(a, nr, &e.alt, &paare);
        a.geaendert = jetzt;
        self.vergessen_wenn_unbenutzt(&e.neu);
        if !self.z.bestand.contains_key(&e.alt) {
            match e.alt_fehler {
                Some(fehler) => {
                    self.z.nicht_erreichbar.insert(e.alt, fehler);
                }
                None => self.auftrag(Auftrag::OrdnerLesen {
                    pfad: PathBuf::from(e.alt),
                    neu_fuer: None,
                }),
            }
        }
        self.auftrag(Auftrag::StandSofortSichern(e.auswahl.clone()));
        // ersetzt auch einen Abgleich, der noch mit den anderen Kennungen wartet
        self.auftrag(Auftrag::Abgleichen(e.auswahl));
    }

    fn vergessen_wenn_unbenutzt(&mut self, pfad: &str) {
        let mut alle = self.z.auswahlen.iter().chain(&self.z.entwurf);
        if !alle.any(|a| a.ordner.iter().any(|o| o.pfad == pfad)) {
            self.z.bestand.remove(pfad);
            self.z.nicht_erreichbar.remove(pfad);
        }
    }
}

/// Wo die Auswahl und darin der Ordner stehen.
fn stelle(z: &Zustand, id: &AuswahlId, pfad: &str) -> Option<(usize, usize)> {
    let a_nr = z.auswahlen.iter().position(|a| a.id == *id)?;
    let ordner = &z.auswahlen[a_nr].ordner;
    Some((a_nr, ordner.iter().position(|o| o.pfad == pfad)?))
}

/// Trägt den anderen Ort ein und vertauscht die Kennungen.
fn umstellen(a: &mut Auswahl, nr: usize, pfad: &str, paare: &[(FotoId, FotoId)]) {
    let vorher = std::mem::replace(&mut a.ordner[nr].pfad, pfad.to_owned());
    vertauschen(a, paare);
    for schritt in &mut a.verlauf {
        if let Schritt::OrdnerZurueck { ordner, .. } = schritt
            && *ordner == vorher
        {
            pfad.clone_into(ordner);
        }
    }
}

/// Wie [`ohne_laufwerk`], aber mit Laufwerk.
fn vergleichbar(pfad: &str) -> String {
    let pfad = pfad.replace('/', "\\").to_lowercase();
    pfad.trim_end_matches('\\').to_owned()
}

fn liegt_in(pfad: &str, ordner: &str) -> bool {
    relativ_zu(pfad, ordner).is_some()
}

/// Liegt einer der beiden Ordner im anderen, oder sind sie gleich?
fn ein_baum(a: &str, b: &str) -> bool {
    let (a, b) = (vergleichbar(a), vergleichbar(b));
    a == b || liegt_in(&a, &b) || liegt_in(&b, &a)
}

/// Die übrigen Ordner einer Auswahl. Ein Foto kann auch in einem von ihnen liegen, denn die
/// Kennung nennt kein Laufwerk.
struct AndereOrdner<'a>(Vec<(String, Option<HashSet<&'a FotoId>>, bool)>);

impl<'a> AndereOrdner<'a> {
    fn neu(z: &'a Zustand, a: &Auswahl, nr: usize) -> Self {
        let dieser = &a.ordner[nr].pfad;
        // Wo ein Ordner fehlt, gibt es weder etwas darin noch ihn in einem anderen.
        let fehlt = z.nicht_erreichbar.get(dieser).is_some_and(|f| f.fehlt);
        let andere = a.ordner.iter().enumerate().filter(|(i, _)| *i != nr);
        Self(
            andere
                .map(|(_, o)| {
                    let fotos = z.bestand.get(&o.pfad);
                    let fotos = fotos.map(|f| f.iter().map(|f| &f.id).collect());
                    let leer = fehlt && ein_baum(&o.pfad, dieser);
                    (ohne_laufwerk(&o.pfad), fotos, leer)
                })
                .collect(),
        )
    }

    /// Liegt das Foto nachweislich dort? Dann gehört seine Entscheidung dorthin.
    fn sicher(&self, foto: &FotoId) -> bool {
        let mut gelesen = self.0.iter().filter_map(|(_, fotos, _)| fotos.as_ref());
        gelesen.any(|fotos| fotos.contains(foto))
    }

    /// Könnte das Foto auch dort liegen? Ist der Ordner noch nicht gelesen, heißt das ja.
    fn vielleicht(&self, foto: &FotoId) -> bool {
        self.0.iter().any(|(ort, fotos, leer)| {
            liegt_in(foto.als_text(), ort)
                && match fotos {
                    Some(fotos) => fotos.contains(foto),
                    None => !leer,
                }
        })
    }
}

#[derive(Debug, Default)]
struct Umzug {
    /// alte und neue Kennung
    paare: Vec<(FotoId, FotoId)>,
    /// Im alten Ordner ist etwas entschieden, oder es lässt sich nicht ausschließen
    entschieden: bool,
    /// entschiedene Fotos, die im neuen Ordner liegen
    gefunden: usize,
    /// entschiedene Fotos, die dort fehlen
    fehlend: usize,
    /// dort schon anders entschieden, das gilt weiter
    schon_entschieden: usize,
}

impl Umzug {
    fn planen(z: &Zustand, a: &Auswahl, nr: usize, neu: &str, fotos: &[FotoInfo]) -> Self {
        let (von, nach) = (ohne_laufwerk(&a.ordner[nr].pfad), ohne_laufwerk(neu));
        let da: HashSet<_> = fotos.iter().map(|f| &f.id).collect();
        let andere = AndereOrdner::neu(z, a, nr);
        let mut umzug = Self::default();
        for foto in bekannte(a) {
            // Umfasst der alte Ordner den neuen, etwa ein ganzer Datenträger, gehört ein Foto
            // im neuen zu diesem und beweist nichts.
            let im_neuen = liegt_in(&nach, &von) && liegt_in(foto.als_text(), &nach);
            if !liegt_in(foto.als_text(), &von) {
                continue;
            }
            let stand = a.fotos.get(&foto);
            // Nach „Ganz von vorn“ erinnert noch das fertige Bild an die Entscheidung.
            let zaehlt = stand.is_some_and(|s| s.entscheidung.is_some() || s.bleibt);
            umzug.entschieden |= zaehlt && !andere.sicher(&foto);
            if im_neuen {
                continue;
            }
            let zaehlt = usize::from(zaehlt);
            if da.contains(&foto) {
                // nur ein anderes Laufwerk, die Kennung ist dieselbe
                umzug.gefunden += zaehlt;
                continue;
            }
            let woanders = andere.vielleicht(&foto);
            let Some(dort) = foto.umgezogen(&von, &nach).filter(|d| da.contains(d)) else {
                umzug.fehlend += if woanders { 0 } else { zaehlt };
                continue;
            };
            umzug.gefunden += zaehlt;
            if woanders {
                // Dort gehört die Entscheidung weiter zum Foto am alten Ort.
                continue;
            }
            if hat_vorrang(stand, a.fotos.get(&dort)) {
                umzug.paare.push((foto, dort));
            } else {
                umzug.schon_entschieden += zaehlt;
            }
        }
        umzug
    }
}

/// Gilt der mitgebrachte Stand? Was am neuen Ort schon entschieden ist, geht sonst vor.
fn hat_vorrang(bringt: Option<&FotoStand>, dort: Option<&FotoStand>) -> bool {
    let Some(dort) = dort else {
        return true;
    };
    let Some(bringt) = bringt else {
        return false;
    };
    match (bringt.entscheidung, dort.entscheidung) {
        (Some(_), None) => true,
        // Sonst käme das fertige Bild ein zweites Mal in den Zielordner.
        (Some(Entscheidung::Ja), Some(Entscheidung::Ja)) => {
            bringt.datei.is_some() && dort.datei.is_none()
        }
        _ => false,
    }
}
