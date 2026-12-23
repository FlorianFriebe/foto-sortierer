//! Zwei Fäden schreiben. Der eine sichert Stand und Einstellungen im eigenen Ordner und wartet nie
//! auf ein Bild oder den Zielordner. Der andere macht alles im Zielordner: fertige Bilder und die
//! Kopie des Stands. Beide nehmen immer das Neueste, auch wenn sehr schnell entschieden wird.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use ablage::ausgabe::{self, Bild, Umgebung, abgleichen};
use ablage::stand::{Ablage, Fremd, Was, datei::Fehler};
use kern::auswahl::{Auswahl, AuswahlId};
use kern::einstellungen::Einstellungen;

use super::werkstatt::Werkstatt;
use super::{Bote, Ergebnis};

/// Beim Ziehen an einem Regler wird erst gespeichert, wenn er kurz steht …
const RUHE: Duration = Duration::from_millis(300);
/// … spätestens aber nach dieser Zeit.
const SPAETESTENS: Duration = Duration::from_secs(2);
/// So oft kommt die Kopie des Stands höchstens in den Zielordner, das schont Speicherkarten.
const KOPIE: Duration = Duration::from_secs(30);

/// Stand einer Auswahl, dem ihr Zielordner entsprechen soll.
pub(super) struct Abgleich {
    pub auswahl: Auswahl,
    pub bilder: Vec<Bild>,
    pub neu_zaehlen: bool,
    /// Manche Aufnahmezeit kommt noch. Durchgezählt wird erst danach, sonst stimmt die Reihenfolge
    /// nicht.
    pub zeiten_fehlen: bool,
}

struct Wartend {
    abgleich: Abgleich,
    zuerst: Instant,
    ab: Instant,
}

/// Wer im Hintergrund schreibt.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Faden {
    /// nur im eigenen Ordner
    Stand,
    /// nur im Zielordner
    Ziel,
}

/// Was sich ein Faden von einem Posten zum nächsten merkt.
#[derive(Default)]
struct Merker {
    /// Auswahlen, die noch durchgezählt werden
    nachzaehlen: BTreeSet<AuswahlId>,
    /// Kopien, für die es den Zielordner noch nicht gab. Beim ersten Mal legt ihn der Abgleich an.
    ohne_ziel: BTreeMap<AuswahlId, Box<Auswahl>>,
    /// Zuletzt aufgehobene Stände und wo sie liegen. Bis die Oberfläche geantwortet hat, kann
    /// derselbe noch einmal auffallen.
    aufgehoben: BTreeMap<AuswahlId, (Box<Auswahl>, PathBuf)>,
}

enum Posten {
    Einstellungen(Box<Einstellungen>),
    Auswahl(Box<Auswahl>),
    Ablegen(AuswahlId),
    Abgleich(Box<Abgleich>),
    Kopie(Box<Auswahl>),
}

#[derive(Default)]
struct Fach {
    einstellungen: Option<Box<Einstellungen>>,
    auswahlen: BTreeMap<AuswahlId, Box<Auswahl>>,
    ablegen: BTreeSet<AuswahlId>,
    abgleiche: BTreeMap<AuswahlId, Wartend>,
    kopien: BTreeMap<AuswahlId, Box<Auswahl>>,
    /// Vorher kommt die nächste Kopie dieser Auswahl nicht dran.
    kopien_ab: BTreeMap<AuswahlId, Instant>,
    stand_arbeitet: bool,
    ziel_arbeitet: bool,
    /// Diese Auswahl wird gerade abgeglichen.
    gleicht_ab: Option<AuswahlId>,
    /// nicht mehr warten, das Programm endet gleich
    eilig: bool,
    /// laufenden Abgleich nach den Bildern in Arbeit beenden
    abbrechen: bool,
    /// Der eigene Ordner ist nicht beschreibbar, die Kopie geht deshalb vor allen Bildern.
    kopie_zuerst: bool,
    ende: bool,
    /// Fäden, die fertig sind
    #[cfg(test)]
    beendet: usize,
}

impl Fach {
    fn arbeitet(&mut self, faden: Faden) -> &mut bool {
        match faden {
            Faden::Stand => &mut self.stand_arbeitet,
            Faden::Ziel => &mut self.ziel_arbeitet,
        }
    }

    /// Nächster Posten oder die Zeit, bis zu der nichts fällig ist.
    fn naechster(&mut self, faden: Faden, jetzt: Instant) -> Result<Posten, Option<Instant>> {
        match faden {
            Faden::Stand => self.naechster_stand().ok_or(None),
            Faden::Ziel => self.naechster_im_ziel(jetzt),
        }
    }

    fn stand_leer(&self) -> bool {
        !self.stand_arbeitet
            && self.einstellungen.is_none()
            && self.auswahlen.is_empty()
            && (!self.eilig || self.ablegen.is_empty())
    }

    fn naechster_stand(&mut self) -> Option<Posten> {
        if let Some(e) = self.einstellungen.take() {
            return Some(Posten::Einstellungen(e));
        }
        if let Some((_, a)) = self.auswahlen.pop_first() {
            return Some(Posten::Auswahl(a));
        }
        // Erst beim Beenden wandern entfernte Auswahlen in den Papierkorb, damit Zurückholen
        // den Stand auf der Platte nie verliert, selbst wenn kein Schreiben möglich ist.
        if !self.eilig {
            return None;
        }
        self.ablegen.pop_first().map(Posten::Ablegen)
    }

    fn naechster_im_ziel(&mut self, jetzt: Instant) -> Result<Posten, Option<Instant>> {
        // Am Ende geht der Stand vor, Bilder holt der nächste Start nach.
        if self.eilig
            && let Some((_, a)) = self.kopien.pop_first()
        {
            return Ok(Posten::Kopie(a));
        }
        let mut wann = None;
        if !self.abbrechen {
            let frueheste = self
                .abgleiche
                .iter()
                .min_by_key(|(_, w)| w.ab)
                .map(|(id, w)| (id.clone(), w.ab));
            if let Some((id, ab)) = frueheste {
                if self.eilig || ab <= jetzt {
                    if let Some(w) = self.abgleiche.remove(&id) {
                        return Ok(Posten::Abgleich(Box::new(w.abgleich)));
                    }
                } else {
                    wann = Some(ab);
                }
            }
        }
        let ab = |id| self.kopien_ab.get(id).copied().unwrap_or(jetzt);
        let naechste = self.kopien.keys().map(|id| (ab(id), id.clone())).min();
        if let Some((ab, id)) = naechste {
            if ab <= jetzt {
                if let Some(a) = self.kopien.remove(&id) {
                    return Ok(Posten::Kopie(a));
                }
            } else {
                wann = Some(wann.map_or(ab, |w: Instant| w.min(ab)));
            }
        }
        Err(wann)
    }
}

#[derive(Default)]
pub(super) struct Post {
    fach: Mutex<Fach>,
    neues: Condvar,
}

impl Post {
    fn fach(&self) -> MutexGuard<'_, Fach> {
        self.fach.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn mit(&self, tun: impl FnOnce(&mut Fach)) {
        tun(&mut self.fach());
        self.neues.notify_all();
    }

    pub fn einstellungen(&self, e: Einstellungen) {
        self.mit(|f| f.einstellungen = Some(Box::new(e)));
    }

    pub fn auswahl(&self, a: Auswahl) {
        self.mit(|f| {
            f.ablegen.remove(&a.id);
            // Nicht erst nach dem Sichern: Hängt der eigene Datenträger, bleibt die Kopie.
            f.kopien.insert(a.id.clone(), Box::new(a.clone()));
            f.auswahlen.insert(a.id.clone(), Box::new(a));
        });
    }

    /// Nimmt den Stand einer Auswahl weg und alles zurück, was für sie noch wartet.
    pub fn ablegen(&self, id: AuswahlId) {
        self.mit(|f| {
            f.auswahlen.remove(&id);
            f.abgleiche.remove(&id);
            f.kopien.remove(&id);
            f.ablegen.insert(id);
        });
    }

    /// Ersetzt, was für dieselbe Auswahl noch wartet.
    pub fn abgleichen(&self, mut abgleich: Abgleich) {
        let jetzt = Instant::now();
        self.mit(|f| {
            let id = abgleich.auswahl.id.clone();
            let alt = f.abgleiche.remove(&id);
            abgleich.neu_zaehlen |= alt.as_ref().is_some_and(|w| w.abgleich.neu_zaehlen);
            let zuerst = alt.map_or(jetzt, |w| w.zuerst);
            let ab = (jetzt + RUHE).min(zuerst + SPAETESTENS);
            let wartend = Wartend {
                abgleich,
                zuerst,
                ab,
            };
            f.abgleiche.insert(id, wartend);
        });
    }

    pub fn eilen(&self) {
        self.mit(|f| f.eilig = true);
    }

    pub fn abbrechen(&self) {
        self.mit(|f| f.abbrechen = true);
    }

    pub fn kopie_zuerst(&self) {
        self.mit(|f| f.kopie_zuerst = true);
    }

    pub fn beenden(&self) {
        self.mit(|f| {
            f.abbrechen = true;
            f.ende = true;
        });
    }

    /// Nichts mehr zu schreiben?
    pub fn leer(&self) -> bool {
        let f = self.fach();
        f.stand_leer()
            && !f.ziel_arbeitet
            && (f.abbrechen || f.abgleiche.is_empty())
            && f.kopien.is_empty()
    }

    /// Nichts mehr im eigenen Ordner zu schreiben? Bilder und Kopien zählen nicht.
    pub fn stand_leer(&self) -> bool {
        self.fach().stand_leer()
    }

    /// Kommt für diese Auswahl noch ein Abgleich?
    pub fn gleicht_ab(&self, id: &AuswahlId) -> bool {
        let f = self.fach();
        f.abgleiche.contains_key(id) || f.gleicht_ab.as_ref() == Some(id)
    }

    #[cfg(test)]
    pub fn warte_ende(&self) {
        let mut fach = self.fach();
        while fach.beendet < 2 {
            fach = self
                .neues
                .wait(fach)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn weiter(&self, id: &AuswahlId) -> bool {
        let f = self.fach();
        let kopie_wartet = f.kopie_zuerst && !f.kopien.is_empty();
        !f.abbrechen && !kopie_wartet && !f.abgleiche.contains_key(id)
    }

    /// Wartet auf den nächsten Posten. `None` am Ende.
    fn nehmen(&self, faden: Faden) -> Option<Posten> {
        let mut fach = self.fach();
        *fach.arbeitet(faden) = false;
        if faden == Faden::Ziel {
            fach.gleicht_ab = None;
        }
        loop {
            let jetzt = Instant::now();
            match fach.naechster(faden, jetzt) {
                Ok(posten) => {
                    *fach.arbeitet(faden) = true;
                    if let Posten::Abgleich(abgleich) = &posten {
                        fach.gleicht_ab = Some(abgleich.auswahl.id.clone());
                    }
                    return Some(posten);
                }
                Err(_) if fach.ende => return None,
                Err(None) => {
                    fach = self
                        .neues
                        .wait(fach)
                        .unwrap_or_else(PoisonError::into_inner);
                }
                Err(Some(wann)) => {
                    let dauer = wann.saturating_duration_since(jetzt);
                    fach = self
                        .neues
                        .wait_timeout(fach, dauer)
                        .unwrap_or_else(PoisonError::into_inner)
                        .0;
                }
            }
        }
    }
}

pub(super) struct Schreiber<W> {
    pub post: Arc<Post>,
    pub ablage: Ablage,
    pub werkstatt: Arc<W>,
    pub bote: Bote,
    /// Bilder, die beim Abgleich gleichzeitig gerechnet werden
    pub gleichzeitig: usize,
}

impl<W: Werkstatt> Schreiber<W> {
    pub fn starten(self) -> io::Result<()> {
        let schreiber = Arc::new(self);
        schreiber.clone().faden(Faden::Stand, "stand")?;
        schreiber.faden(Faden::Ziel, "zielordner")
    }

    fn faden(self: Arc<Self>, faden: Faden, name: &str) -> io::Result<()> {
        std::thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                let mut merker = Merker::default();
                while let Some(posten) = self.post.nehmen(faden) {
                    // Auch ein unerwarteter Fehler darf das Speichern nicht für immer beenden.
                    let ergebnis =
                        catch_unwind(AssertUnwindSafe(|| self.erledigen(posten, &mut merker)))
                            .unwrap_or_else(|_| {
                                Some(Ergebnis::Fehler(
                                    "Beim Speichern ist etwas schiefgegangen.".into(),
                                ))
                            });
                    if let Some(ergebnis) = ergebnis {
                        self.bote.senden(ergebnis);
                    }
                }
                #[cfg(test)]
                self.post.mit(|f| f.beendet += 1);
            })?;
        Ok(())
    }

    fn erledigen(&self, posten: Posten, merker: &mut Merker) -> Option<Ergebnis> {
        match posten {
            Posten::Einstellungen(e) => {
                let ergebnis = self.ablage.einstellungen_sichern(&e);
                Some(Ergebnis::Gesichert(Was::Einstellungen, ergebnis))
            }
            Posten::Auswahl(a) => {
                let ergebnis = self.ablage.auswahl_sichern(&a);
                Some(Ergebnis::Gesichert(Was::Auswahl(a.id), ergebnis))
            }
            Posten::Ablegen(id) => {
                let fehler = self.ablage.auswahl_ablegen(&id).err()?;
                Some(Ergebnis::Fehler(fehler.to_string()))
            }
            Posten::Kopie(a) => {
                let id = a.id.clone();
                if !Path::new(&a.ablage.ort).is_dir() {
                    merker.ohne_ziel.insert(id.clone(), a);
                    return Some(Ergebnis::Kopie(id, Ok(None)));
                }
                merker.ohne_ziel.remove(&id);
                let ergebnis = match self.ablage.kopie_sichern(&a) {
                    Ok(None) => Ok(None),
                    Ok(Some(Fremd::Unlesbar(ort))) => Ok(Some(ort)),
                    Ok(Some(Fremd::Neuer(dort))) => match self.neuer(merker, &a, dort) {
                        Ok(ergebnis) => return Some(ergebnis),
                        Err(e) => Err(e),
                    },
                    Ok(Some(Fremd::Anders(dort))) => match self.anders(merker, dort) {
                        Ok(ergebnis) => return Some(ergebnis),
                        Err(e) => Err(e),
                    },
                    Err(e) => Err(e),
                };
                let wiederholen = matches!(ergebnis, Err(Fehler::Datei(..)));
                self.post.mit(|f| {
                    f.kopien_ab.insert(id.clone(), Instant::now() + KOPIE);
                    if wiederholen && !f.eilig && !f.ablegen.contains(&id) {
                        // Vielleicht wartet inzwischen schon ein neuerer Stand.
                        f.kopien.entry(id.clone()).or_insert(a);
                    }
                });
                Some(Ergebnis::Kopie(id, ergebnis))
            }
            Posten::Abgleich(abgleich) => {
                let Abgleich {
                    auswahl,
                    bilder,
                    neu_zaehlen,
                    zeiten_fehlen,
                } = *abgleich;
                let id = auswahl.id.clone();
                if neu_zaehlen {
                    merker.nachzaehlen.insert(id.clone());
                }
                // Erst klären, welcher Stand gilt. Sonst kämen Bilder in den Papierkorb, die nur
                // der andere kennt.
                let geklaert = match self.ablage.fremder_stand(&auswahl) {
                    Ok(Some(Fremd::Neuer(dort))) => self.neuer(merker, &auswahl, dort).map(Some),
                    Ok(Some(Fremd::Anders(dort))) => self.anders(merker, dort).map(Some),
                    Ok(_) => Ok(None),
                    Err(e) => Err(e),
                };
                match geklaert {
                    Ok(None) => {}
                    Ok(ergebnis) => return ergebnis,
                    Err(e) => {
                        let ergebnis = ausgabe::Ergebnis {
                            fehler: Some(ausgabe::Fehler::Stand(e)),
                            ..Default::default()
                        };
                        return Some(Ergebnis::Abgeglichen(id, ergebnis));
                    }
                }
                let jetzt = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs().cast_signed());
                let umgebung = Umgebung {
                    rechnen: &|bild| {
                        catch_unwind(AssertUnwindSafe(|| self.werkstatt.fertig(&auswahl, bild)))
                            .unwrap_or_else(|_| Err("Unerwarteter Fehler beim Rechnen.".into()))
                    },
                    frei: &|ort| self.werkstatt.frei(ort),
                    weiter: &|| self.post.weiter(&id),
                    jetzt,
                    gleichzeitig: self.gleichzeitig,
                };
                let zaehlen = merker.nachzaehlen.contains(&id) && !zeiten_fehlen;
                let ergebnis = abgleichen(&auswahl, &bilder, zaehlen, &umgebung);
                if zaehlen && ergebnis.fehler.is_none() {
                    // Umbenannt wird vor dem Rechnen, das gilt also auch nach einem Abbruch.
                    merker.nachzaehlen.remove(&id);
                }
                if Path::new(&auswahl.ablage.ort).is_dir()
                    && let Some(a) = merker.ohne_ziel.remove(&id)
                {
                    self.post.mit(|f| {
                        if !f.ablegen.contains(&id) {
                            f.kopien.entry(id.clone()).or_insert(a);
                        }
                    });
                }
                Some(Ergebnis::Abgeglichen(id, ergebnis))
            }
        }
    }

    /// Dort ist mehr entschieden als hier. Hebt den eigenen Stand auf und fragt nach.
    fn neuer(
        &self,
        merker: &mut Merker,
        hier: &Auswahl,
        dort: Box<Auswahl>,
    ) -> Result<Ergebnis, Fehler> {
        let sicherung = self.aufheben(merker, hier)?;
        Ok(Ergebnis::Fremd {
            stand: dort,
            sicherung,
            abweichend: false,
        })
    }

    /// Beide haben etwas Eigenes. Hebt den anderen Stand auf und fragt nach.
    fn anders(&self, merker: &mut Merker, dort: Box<Auswahl>) -> Result<Ergebnis, Fehler> {
        let sicherung = self.aufheben(merker, &dort)?;
        Ok(Ergebnis::Fremd {
            stand: dort,
            sicherung,
            abweichend: true,
        })
    }

    /// Legt einen Stand als Sicherung in den eigenen Ordner, jeden nur einmal.
    fn aufheben(&self, merker: &mut Merker, stand: &Auswahl) -> Result<PathBuf, Fehler> {
        if let Some((alt, ort)) = merker.aufgehoben.get(&stand.id)
            && alt.enthaelt(stand)
            && stand.enthaelt(alt)
        {
            return Ok(ort.clone());
        }
        let ort = self.ablage.aufheben(stand)?;
        let neu = (Box::new(stand.clone()), ort.clone());
        merker.aufgehoben.insert(stand.id.clone(), neu);
        Ok(ort)
    }
}
