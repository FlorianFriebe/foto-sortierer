//! Ein einziger Faden schreibt: Stand, Einstellungen und fertige Bilder. Dadurch kommt nichts
//! durcheinander, auch wenn sehr schnell entschieden wird.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use ablage::ausgabe::{Bild, Umgebung, abgleichen};
use ablage::stand::{Ablage, Was};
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
    kopien_ab: Option<Instant>,
    arbeitet: bool,
    /// nicht mehr warten, das Programm endet gleich
    eilig: bool,
    /// laufenden Abgleich nach den Bildern in Arbeit beenden
    abbrechen: bool,
    ende: bool,
    #[cfg(test)]
    beendet: bool,
}

impl Fach {
    /// Nächster Posten oder die Zeit, bis zu der nichts fällig ist.
    fn naechster(&mut self, jetzt: Instant) -> Result<Posten, Option<Instant>> {
        if let Some(e) = self.einstellungen.take() {
            return Ok(Posten::Einstellungen(e));
        }
        if let Some((_, a)) = self.auswahlen.pop_first() {
            return Ok(Posten::Auswahl(a));
        }
        // Erst beim Beenden wandern entfernte Auswahlen in den Papierkorb, damit Zurückholen
        // den Stand auf der Platte nie verliert, selbst wenn kein Schreiben möglich ist.
        if self.eilig
            && let Some(id) = self.ablegen.pop_first()
        {
            return Ok(Posten::Ablegen(id));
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
        if let Some(ab) = self.kopien_ab.filter(|_| !self.kopien.is_empty()) {
            if self.eilig || ab <= jetzt {
                if let Some((_, a)) = self.kopien.pop_first() {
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

    pub fn beenden(&self) {
        self.mit(|f| {
            f.abbrechen = true;
            f.ende = true;
        });
    }

    /// Nichts mehr zu schreiben?
    pub fn leer(&self) -> bool {
        let f = self.fach();
        !f.arbeitet
            && f.einstellungen.is_none()
            && f.auswahlen.is_empty()
            && (!f.eilig || f.ablegen.is_empty())
            && (f.abbrechen || f.abgleiche.is_empty())
            && f.kopien.is_empty()
    }

    #[cfg(test)]
    pub fn stand_leer(&self) -> bool {
        let f = self.fach();
        !f.arbeitet && f.auswahlen.is_empty() && (!f.eilig || f.ablegen.is_empty())
    }

    #[cfg(test)]
    pub fn warte_ende(&self) {
        let mut fach = self.fach();
        while !fach.beendet {
            fach = self
                .neues
                .wait(fach)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn weiter(&self, id: &AuswahlId) -> bool {
        let f = self.fach();
        !f.abbrechen && !f.abgleiche.contains_key(id)
    }

    /// Wartet auf den nächsten Posten. `None` am Ende.
    fn nehmen(&self) -> Option<Posten> {
        let mut fach = self.fach();
        fach.arbeitet = false;
        loop {
            let jetzt = Instant::now();
            match fach.naechster(jetzt) {
                Ok(posten) => {
                    fach.arbeitet = true;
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
        std::thread::Builder::new()
            .name("schreiber".into())
            .spawn(move || {
                let mut nachzaehlen = BTreeSet::new();
                while let Some(posten) = self.post.nehmen() {
                    // Auch ein unerwarteter Fehler darf das Speichern nicht für immer beenden.
                    let ergebnis = catch_unwind(AssertUnwindSafe(|| {
                        self.erledigen(posten, &mut nachzaehlen)
                    }))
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
                self.post.mit(|f| f.beendet = true);
            })?;
        Ok(())
    }

    fn erledigen(&self, posten: Posten, nachzaehlen: &mut BTreeSet<AuswahlId>) -> Option<Ergebnis> {
        match posten {
            Posten::Einstellungen(e) => {
                let ergebnis = self.ablage.einstellungen_sichern(&e);
                Some(Ergebnis::Gesichert(Was::Einstellungen, ergebnis))
            }
            Posten::Auswahl(a) => {
                let ergebnis = self.ablage.auswahl_sichern(&a);
                let was = Was::Auswahl(a.id.clone());
                self.post.mit(|f| {
                    if !f.ablegen.contains(&a.id) {
                        f.kopien_ab.get_or_insert_with(Instant::now);
                        f.kopien.insert(a.id.clone(), a);
                    }
                });
                Some(Ergebnis::Gesichert(was, ergebnis))
            }
            Posten::Ablegen(id) => {
                let fehler = self.ablage.auswahl_ablegen(&id).err()?;
                Some(Ergebnis::Fehler(fehler.to_string()))
            }
            Posten::Kopie(a) => {
                let ergebnis = self.ablage.kopie_sichern(&a);
                self.post.mit(|f| {
                    if f.kopien.is_empty() {
                        f.kopien_ab = Some(Instant::now() + KOPIE);
                    }
                });
                // Ist der Zielordner nicht beschreibbar, meldet das schon der Abgleich.
                drop(ergebnis);
                None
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
                    nachzaehlen.insert(id.clone());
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
                let zaehlen = nachzaehlen.contains(&id) && !zeiten_fehlen;
                let ergebnis = abgleichen(&auswahl, &bilder, zaehlen, &umgebung);
                if zaehlen && ergebnis.fehler.is_none() {
                    // Umbenannt wird vor dem Rechnen, das gilt also auch nach einem Abbruch.
                    nachzaehlen.remove(&id);
                }
                Some(Ergebnis::Abgeglichen(id, ergebnis))
            }
        }
    }
}
