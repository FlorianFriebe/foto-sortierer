//! Warteschlange mit drei Stufen und die Fäden, die sie abarbeiten.

use std::collections::{HashMap, HashSet, VecDeque};
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use ablage::suche::Fund;
use ablage::zwischen::{Gemerkt, Vorschau, Zwischen};
use bild::aufnahme::Kopf;
use bild::laden::{Foto, Ladefehler};
use kern::auswahl::{AuswahlId, FotoId, Rahmen};
use kern::zustand::FotoInfo;

use super::aehnlich::Sicherung;
use super::werkstatt::Werkstatt;
use super::{Bote, Ergebnis, SEITE};

/// Je kleiner, desto eher ist die Arbeit dran.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stufe {
    /// das sichtbare Foto
    Sichtbar,
    /// Fotos, die als Nächstes kommen, und Ordner, auf die jemand wartet
    Gleich,
    /// Vorschaubilder und Aufnahmedaten
    Nebenbei,
}

#[derive(Clone, Debug)]
pub(super) enum Arbeit {
    /// `rahmen` ist gesetzt, wenn ein Ausschnitt vorgeschlagen werden soll.
    Zeigen {
        info: FotoInfo,
        rahmen: Option<Rahmen>,
    },
    Horizont(FotoInfo),
    Ordner {
        pfad: PathBuf,
        ziele: Vec<PathBuf>,
        neu_fuer: Option<AuswahlId>,
    },
    /// Ordner, der in dieser Auswahl `alt` ersetzen soll
    Ersatz {
        pfad: PathBuf,
        ziele: Vec<PathBuf>,
        auswahl: AuswahlId,
        alt: String,
    },
    Angaben {
        ordner: String,
        fotos: Vec<(FotoId, PathBuf)>,
    },
    Vorschaubild(FotoInfo),
    /// Maße eines Fotos, das dafür ganz gelesen werden muss
    Masse(FotoInfo),
    /// Fingerabdruck, um ähnliche und doppelte Fotos zu finden
    Abdruck(FotoInfo),
    /// Schärfe eines Fotos, zu dem es ähnliche gibt
    Schaerfe(FotoInfo),
    MerkmaleSichern,
}

/// Woran gleiche Arbeit zu erkennen ist.
pub(super) type Kennung = (u8, String);

impl Arbeit {
    pub(super) fn kennung(&self) -> Kennung {
        let foto = |info: &FotoInfo| info.id.als_text().to_owned();
        match self {
            Self::Zeigen { info, .. } => (0, foto(info)),
            Self::Horizont(info) => (1, foto(info)),
            Self::Ordner { pfad, neu_fuer, .. } => (2, format!("{}|{neu_fuer:?}", pfad.display())),
            Self::Angaben { ordner, .. } => (3, ordner.clone()),
            Self::Vorschaubild(info) => (4, foto(info)),
            Self::Masse(info) => (5, foto(info)),
            Self::Abdruck(info) => (6, foto(info)),
            Self::Schaerfe(info) => (7, foto(info)),
            Self::MerkmaleSichern => (8, String::new()),
            Self::Ersatz {
                pfad, auswahl, alt, ..
            } => (9, format!("{}|{auswahl:?}|{alt}", pfad.display())),
        }
    }

    /// Betrifft das Foto, das jemand gerade ansieht oder gleich ansehen wird.
    fn eilt(&self) -> bool {
        matches!(self, Self::Zeigen { .. } | Self::Horizont(_))
    }
}

#[derive(Default)]
struct Inhalt {
    stufen: [VecDeque<Arbeit>; 3],
    /// Merkmale der Fotos, wenn sonst nichts zu tun ist. Steht für sich, weil hier Tausende
    /// Fotos warten können. Wer einreiht, achtet selbst darauf, dass nichts doppelt kommt.
    zuletzt: VecDeque<Arbeit>,
    laeuft: HashSet<Kennung>,
    ende: bool,
}

impl Inhalt {
    fn einreihen(&mut self, stufe: Stufe, arbeit: Arbeit) {
        if self.ende {
            return;
        }
        let kennung = arbeit.kennung();
        if self.laeuft.contains(&kennung) {
            return;
        }
        let ziel = stufe as usize;
        if self.stufen[..=ziel]
            .iter()
            .flatten()
            .any(|a| a.kennung() == kennung)
        {
            return;
        }
        for tiefere in &mut self.stufen[ziel + 1..] {
            tiefere.retain(|a| a.kennung() != kennung);
        }
        self.stufen[ziel].push_back(arbeit);
    }

    fn entfernen(&mut self, weg: impl Fn(&Arbeit) -> bool) {
        for stufe in &mut self.stufen {
            stufe.retain(|a| !weg(a));
        }
    }

    fn naechste(&mut self, faden: Faden) -> Option<Arbeit> {
        let arbeit = self.stufen.iter_mut().find_map(|stufe| {
            let nr = stufe
                .iter()
                .position(|a| faden != Faden::Eiliges || a.eilt())?;
            stufe.remove(nr)
        });
        match faden {
            Faden::Alles => arbeit.or_else(|| self.zuletzt.pop_front()),
            _ => arbeit,
        }
    }
}

/// Was ein Faden übernimmt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Faden {
    /// nur Fotos, auf die jemand wartet
    Eiliges,
    /// alles außer den Merkmalen
    Uebliches,
    Alles,
}

impl Faden {
    /// Einer bleibt für Fotos frei, damit ein langsames Laufwerk sie nicht aufhält.
    /// Die Merkmale beschäftigen höchstens jeden zweiten, sonst stockt das Blättern.
    fn neu(nr: usize) -> Self {
        match nr {
            0 => Self::Eiliges,
            nr if nr % 2 == 0 => Self::Uebliches,
            _ => Self::Alles,
        }
    }
}

#[derive(Default)]
pub(super) struct Schlange {
    inhalt: Mutex<Inhalt>,
    neues: Condvar,
}

impl Schlange {
    fn inhalt(&self) -> MutexGuard<'_, Inhalt> {
        self.inhalt.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn einreihen(&self, stufe: Stufe, arbeit: Arbeit) {
        self.inhalt().einreihen(stufe, arbeit);
        self.neues.notify_all();
    }

    /// Ersetzt alle wartenden Fotos. Das erste ist das sichtbare.
    pub fn zeigen(&self, fotos: Vec<Arbeit>) {
        let mut inhalt = self.inhalt();
        inhalt.entfernen(Arbeit::eilt);
        for (nr, arbeit) in fotos.into_iter().enumerate() {
            let stufe = if nr == 0 {
                Stufe::Sichtbar
            } else {
                Stufe::Gleich
            };
            inhalt.einreihen(stufe, arbeit);
        }
        drop(inhalt);
        self.neues.notify_all();
    }

    /// Ersetzt alle wartenden Vorschaubilder.
    pub fn vorschaubilder(&self, fotos: Vec<FotoInfo>) {
        let mut inhalt = self.inhalt();
        inhalt.entfernen(|a| matches!(a, Arbeit::Vorschaubild(_)));
        for info in fotos {
            inhalt.einreihen(Stufe::Nebenbei, Arbeit::Vorschaubild(info));
        }
        drop(inhalt);
        self.neues.notify_all();
    }

    /// Für Fotos, die gleich gebraucht werden, geht es mit `zuerst` vor den anderen weiter.
    pub fn merkmale(&self, arbeiten: Vec<Arbeit>, zuerst: bool) {
        let mut inhalt = self.inhalt();
        if inhalt.ende {
            return;
        }
        if zuerst {
            for arbeit in arbeiten.into_iter().rev() {
                inhalt.zuletzt.push_front(arbeit);
            }
        } else {
            inhalt.zuletzt.extend(arbeiten);
        }
        drop(inhalt);
        self.neues.notify_all();
    }

    pub fn beenden(&self) {
        let mut inhalt = self.inhalt();
        inhalt.ende = true;
        inhalt.zuletzt.clear();
        inhalt.entfernen(|_| true);
        drop(inhalt);
        self.neues.notify_all();
    }

    pub(super) fn weiter(&self) -> bool {
        !self.inhalt().ende
    }

    /// Markiert eine Arbeit für einen eigenen Faden, solange sie noch nicht wartet oder läuft.
    pub(super) fn starten(&self, kennung: Kennung) -> bool {
        let mut inhalt = self.inhalt();
        if inhalt.ende
            || inhalt.laeuft.contains(&kennung)
            || inhalt
                .stufen
                .iter()
                .flatten()
                .any(|a| a.kennung() == kennung)
        {
            return false;
        }
        inhalt.laeuft.insert(kennung);
        true
    }

    pub(super) fn fertig(&self, kennung: &Kennung) {
        self.inhalt().laeuft.remove(kennung);
    }

    /// Wartet auf die nächste Arbeit. `None` am Ende.
    fn nehmen(&self, faden: Faden) -> Option<Arbeit> {
        let mut inhalt = self.inhalt();
        loop {
            if inhalt.ende {
                return None;
            }
            if let Some(arbeit) = inhalt.naechste(faden) {
                inhalt.laeuft.insert(arbeit.kennung());
                return Some(arbeit);
            }
            inhalt = self
                .neues
                .wait(inhalt)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
}

/// So viele Aufnahmedaten kommen auf einmal zurück.
const BUENDEL: usize = 250;

pub(super) struct Faeden<W> {
    pub schlange: Arc<Schlange>,
    pub werkstatt: Arc<W>,
    pub zwischen: Arc<Zwischen>,
    pub merkmale: Arc<Sicherung>,
    pub bote: Bote,
}

impl<W> Clone for Faeden<W> {
    fn clone(&self) -> Self {
        Self {
            schlange: self.schlange.clone(),
            werkstatt: self.werkstatt.clone(),
            zwischen: self.zwischen.clone(),
            merkmale: self.merkmale.clone(),
            bote: self.bote.clone(),
        }
    }
}

impl<W: Werkstatt> Faeden<W> {
    pub fn starten(&self, anzahl: usize) -> io::Result<()> {
        for nr in 0..anzahl.max(2) {
            let art = Faden::neu(nr);
            let faden = self.clone();
            std::thread::Builder::new()
                .name(format!("arbeiter-{nr}"))
                .spawn(move || {
                    while let Some(arbeit) = faden.schlange.nehmen(art) {
                        faden.erledigen(arbeit);
                    }
                })?;
        }
        Ok(())
    }

    fn erledigen(&self, arbeit: Arbeit) {
        let kennung = arbeit.kennung();
        let gescheitert = match &arbeit {
            Arbeit::Zeigen { info, .. } => Some(Ergebnis::Gezeigt {
                foto: info.id.clone(),
                bild: Err(Ladefehler::Beschaedigt),
                vorschlag: None,
            }),
            Arbeit::Horizont(info) => Some(Ergebnis::Horizont(info.id.clone(), None)),
            Arbeit::Vorschaubild(info) => Some(Ergebnis::Vorschaubild {
                foto: info.id.clone(),
                bild: Err(Ladefehler::Beschaedigt),
                kopf: None,
            }),
            Arbeit::Ordner { pfad, neu_fuer, .. } => Some(Ergebnis::Ordner {
                pfad: pfad.clone(),
                neu_fuer: neu_fuer.clone(),
                fund: Err(io::Error::other("Unerwarteter Fehler beim Lesen.")),
            }),
            Arbeit::Ersatz {
                pfad, auswahl, alt, ..
            } => Some(Ergebnis::Ersatz {
                pfad: pfad.clone(),
                auswahl: auswahl.clone(),
                alt: alt.clone(),
                fund: Err(io::Error::other("Unerwarteter Fehler beim Lesen.")),
            }),
            Arbeit::Abdruck(info) => Some(Ergebnis::Abdruck(info.id.clone(), None)),
            Arbeit::Schaerfe(info) => Some(Ergebnis::Schaerfe(info.id.clone(), None)),
            // Fertige Bilder warten darauf.
            Arbeit::Angaben { ordner, .. } => Some(Ergebnis::OrdnerBereit {
                ordner: ordner.clone(),
                mit_angaben: HashSet::new(),
                merkmale: HashMap::new(),
            }),
            Arbeit::Masse(_) | Arbeit::MerkmaleSichern => None,
        };
        // Ein Fehler in einem Foto darf nie das Programm beenden.
        let ergebnis = catch_unwind(AssertUnwindSafe(|| self.tun(arbeit))).unwrap_or(gescheitert);
        // Erst danach darf dieselbe Arbeit noch einmal kommen, sonst liefe sie doppelt.
        self.schlange.inhalt().laeuft.remove(&kennung);
        if let Some(ergebnis) = ergebnis {
            self.bote.senden(ergebnis);
        }
    }

    fn tun(&self, arbeit: Arbeit) -> Option<Ergebnis> {
        Some(match arbeit {
            Arbeit::Zeigen { info, rahmen } => self.zeigen(&info, rahmen.as_ref()),
            Arbeit::Horizont(info) => {
                let foto = self.werkstatt.laden(&info.pfad, SEITE).ok();
                let grad = foto.and_then(|f| self.werkstatt.horizont(&f.bild));
                Ergebnis::Horizont(info.id, grad)
            }
            Arbeit::Ordner {
                pfad,
                ziele,
                neu_fuer,
            } => {
                let fund: io::Result<Fund> =
                    self.werkstatt
                        .ordner_lesen(&pfad, &ziele, &mut || self.schlange.weiter());
                Ergebnis::Ordner {
                    pfad,
                    neu_fuer,
                    fund,
                }
            }
            Arbeit::Ersatz {
                pfad,
                ziele,
                auswahl,
                alt,
            } => {
                let fund = self
                    .werkstatt
                    .ordner_lesen(&pfad, &ziele, &mut || self.schlange.weiter());
                Ergebnis::Ersatz {
                    pfad,
                    auswahl,
                    alt,
                    fund,
                }
            }
            Arbeit::Angaben { ordner, fotos } => return self.angaben(ordner, fotos),
            Arbeit::Vorschaubild(info) => {
                let (bild, kopf): (Result<Vorschau, _>, Option<Kopf>) =
                    match self.werkstatt.vorschaubild(&self.zwischen, &info) {
                        Ok((bild, kopf)) => (Ok(bild), kopf),
                        Err(e) => (Err(e), None),
                    };
                Ergebnis::Vorschaubild {
                    foto: info.id,
                    bild,
                    kopf,
                }
            }
            Arbeit::Masse(info) => {
                let foto = self.werkstatt.laden(&info.pfad, SEITE).ok()?;
                Ergebnis::Masse(info.id, kopf(&foto))
            }
            Arbeit::Abdruck(info) => {
                let (abdruck, kopf) = self.werkstatt.abdruck(&self.zwischen, &info).unzip();
                if let Some(kopf) = kopf.flatten() {
                    self.bote.senden(Ergebnis::Masse(info.id.clone(), kopf));
                }
                Ergebnis::Abdruck(info.id, abdruck)
            }
            Arbeit::Schaerfe(info) => {
                let schaerfe = self.werkstatt.schaerfe(&info.pfad);
                Ergebnis::Schaerfe(info.id, schaerfe)
            }
            Arbeit::MerkmaleSichern => {
                self.merkmale.schreiben(&self.zwischen);
                return None;
            }
        })
    }

    fn zeigen(&self, info: &FotoInfo, rahmen: Option<&Rahmen>) -> Ergebnis {
        let bild = self.werkstatt.laden(&info.pfad, SEITE);
        let vorschlag = match (&bild, rahmen) {
            (Ok(foto), Some(r)) => {
                let (breite, hoehe) = (r.breite.max(1) as f32, r.hoehe.max(1) as f32);
                let quer = breite.max(hoehe) / breite.min(hoehe);
                let hochkant = foto.groesse.0 < foto.groesse.1;
                let verhaeltnis = if hochkant { 1.0 / quer } else { quer };
                // Der Vorschlag ist nur eine Hilfe. Scheitert er, gibt es das Foto trotzdem.
                catch_unwind(AssertUnwindSafe(|| {
                    self.werkstatt.vorschlag(&foto.bild, verhaeltnis)
                }))
                .ok()
            }
            _ => None,
        };
        Ergebnis::Gezeigt {
            foto: info.id.clone(),
            bild,
            vorschlag,
        }
    }

    fn angaben(&self, ordner: String, fotos: Vec<(FotoId, PathBuf)>) -> Option<Ergebnis> {
        let ort = std::path::Path::new(&ordner);
        let mut bekannt = self.zwischen.angaben(ort);
        let mut neu = false;
        let mut buendel = Vec::new();
        let mut mit_angaben = HashSet::new();
        for (foto, pfad) in fotos {
            if !self.schlange.weiter() {
                return None;
            }
            let angaben = match bekannt.get(&foto) {
                Some(da) => da.clone(),
                None => match self.werkstatt.kopf(&pfad) {
                    Ok(kopf) => {
                        let angaben = Gemerkt::from(kopf);
                        bekannt.insert(foto.clone(), angaben.clone());
                        neu = true;
                        angaben
                    }
                    // Das zeigt sich, wenn das Foto an der Reihe ist.
                    Err(_) => continue,
                },
            };
            mit_angaben.insert(foto.clone());
            buendel.push((foto, angaben));
            if buendel.len() == BUENDEL {
                let voll = std::mem::take(&mut buendel);
                self.bote.senden(Ergebnis::Angaben(voll));
            }
        }
        if neu {
            // Ohne Zwischenspeicher dauert es nur beim nächsten Mal wieder so lang.
            let _ = self.zwischen.angaben_sichern(ort, &bekannt);
        }
        self.bote.senden(Ergebnis::Angaben(buendel));
        let merkmale = self.zwischen.merkmale(ort);
        Some(Ergebnis::OrdnerBereit {
            ordner,
            mit_angaben,
            merkmale,
        })
    }
}

pub(super) fn kopf(foto: &Foto) -> Kopf {
    Kopf {
        aufnahme: foto.aufnahme,
        groesse: Some(foto.groesse),
    }
}
