//! Warteschlange mit drei Stufen und die Fäden, die sie abarbeiten.

use std::collections::{HashMap, HashSet, VecDeque};
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use ablage::suche::Fund;
use ablage::zwischen::{Gemerkt, Vorschau, Zwischen};
use bild::aufnahme::Kopf;
use bild::laden::{Foto, Ladefehler};
use kern::auswahl::{AuswahlId, FotoId};
use kern::zustand::FotoInfo;

use super::aehnlich::Sicherung;
use super::werkstatt::Werkstatt;
use super::{Berechnet, Bote, Ergebnis, SEITE, Vorgabe};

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
    /// `fuer` ist gesetzt, wenn ein Ausschnitt vorgeschlagen werden soll.
    Zeigen {
        info: FotoInfo,
        fuer: Option<Vorgabe>,
    },
    Horizont(FotoInfo),
    /// Nachsehen, ob das Dateien oder Ordner sind
    Klaeren(Vec<PathBuf>),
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
        /// mit [`FotoInfo::geaendert`]
        fotos: Vec<(FotoId, PathBuf, i64)>,
    },
    Vorschaubild(FotoInfo),
    /// Maße eines Fotos, das dafür ganz gelesen werden muss, mit `fuer` auch der Ausschnitt
    Masse {
        info: FotoInfo,
        fuer: Option<Vorgabe>,
    },
    /// Fingerabdruck, um ähnliche und doppelte Fotos zu finden
    Abdruck(FotoInfo),
    /// Schärfe eines Fotos, zu dem es ähnliche gibt
    Schaerfe(FotoInfo),
    /// Gesichter in einem behaltenen Foto
    Gesichter(FotoInfo),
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
            Self::Angaben { ordner, .. } => auswertung(ordner),
            Self::Vorschaubild(info) => (4, foto(info)),
            Self::Masse { info, .. } => (5, foto(info)),
            Self::Abdruck(info) => (6, foto(info)),
            Self::Schaerfe(info) => (7, foto(info)),
            Self::MerkmaleSichern => (8, String::new()),
            Self::Ersatz {
                pfad, auswahl, alt, ..
            } => (9, format!("{}|{auswahl:?}|{alt}", pfad.display())),
            Self::Klaeren(pfade) => (10, format!("{pfade:?}")),
            Self::Gesichter(info) => (11, foto(info)),
        }
    }

    /// Dieselbe Auswertung läuft noch, oder derselbe Ordner wird noch gelesen. Nacheinander gilt am
    /// Ende das neueste Ergebnis.
    fn wartet_auf(&self, laeuft: &HashSet<Kennung>) -> bool {
        match self {
            Self::Angaben { .. } => laeuft.contains(&self.kennung()),
            Self::Ordner { .. } => {
                let kennung = self.kennung();
                let hier = gelesener_ordner(&kennung);
                laeuft.iter().any(|k| gelesener_ordner(k) == hier)
            }
            _ => false,
        }
    }

    /// Betrifft das Foto, das jemand gerade ansieht oder gleich ansehen wird.
    fn eilt(&self) -> bool {
        matches!(self, Self::Zeigen { .. } | Self::Horizont(_))
    }

    /// Ein fertiges Bild wartet darauf.
    fn fuer_fertige(&self) -> bool {
        matches!(self, Self::Masse { .. })
    }
}

fn auswertung(ordner: &str) -> Kennung {
    (3, ordner.to_owned())
}

/// Der Ordner, den eine Arbeit mit dieser Kennung liest.
fn gelesener_ordner(kennung: &Kennung) -> Option<&str> {
    let (2, text) = kennung else {
        return None;
    };
    // In einem Pfad gibt es kein „|“.
    let (pfad, _) = text.split_once('|')?;
    Some(pfad)
}

#[derive(Default)]
struct Inhalt {
    stufen: [VecDeque<Arbeit>; 3],
    /// Merkmale der Fotos, wenn sonst nichts zu tun ist. Steht für sich, weil hier Tausende
    /// Fotos warten können. Wer einreiht, achtet selbst darauf, dass nichts doppelt kommt.
    zuletzt: VecDeque<Arbeit>,
    laeuft: HashSet<Kennung>,
    /// so viele Arbeiten haben begonnen
    begonnen: u64,
    /// So viele Arbeiten für [`Arbeit::Masse`] laufen, deren Ergebnis noch nicht abgeschickt ist.
    masse_unterwegs: usize,
    /// Das Programm endet gleich. Nur worauf fertige Bilder noch warten, geht weiter.
    schluss: bool,
    ende: bool,
}

impl Inhalt {
    /// Gibt der Arbeit ihre laufende Nummer. Je höher, desto neuer ist, was sie vorfindet.
    fn beginnen(&mut self, kennung: Kennung) -> u64 {
        self.laeuft.insert(kennung);
        self.begonnen += 1;
        self.begonnen
    }

    fn einreihen(&mut self, stufe: Stufe, arbeit: Arbeit) {
        if self.ende || self.schluss && !arbeit.fuer_fertige() {
            return;
        }
        let kennung = arbeit.kennung();
        if matches!(arbeit, Arbeit::Angaben { .. }) {
            // Der Ordner ist neu gelesen, es zählt nur die letzte Liste. Läuft die vorige noch,
            // hört sie auf und diese kommt danach.
            self.entfernen(|a| a.kennung() == kennung);
            self.stufen[stufe as usize].push_back(arbeit);
            return;
        }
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

    fn angaben_warten(&self, ordner: &str) -> bool {
        let mut wartende = self.stufen.iter().flatten();
        wartende.any(|a| matches!(a, Arbeit::Angaben { ordner: o, .. } if o == ordner))
    }

    fn naechste(&mut self, faden: Faden) -> Option<Arbeit> {
        let laeuft = &self.laeuft;
        // Am Ende gibt es nichts Eiliges mehr, dann hilft auch dieser Faden.
        let alles = faden != Faden::Eiliges || self.schluss;
        let arbeit = self.stufen.iter_mut().find_map(|stufe| {
            let nr = stufe
                .iter()
                .position(|a| (alles || a.eilt()) && !a.wartet_auf(laeuft))?;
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
        if inhalt.ende || inhalt.schluss {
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

    /// Lässt nur noch weiterlaufen, worauf fertige Bilder warten.
    pub fn schliessen(&self) {
        let mut inhalt = self.inhalt();
        inhalt.schluss = true;
        inhalt.zuletzt.clear();
        inhalt.entfernen(|a| !a.fuer_fertige());
        drop(inhalt);
        self.neues.notify_all();
    }

    /// Kommt noch etwas, worauf fertige Bilder warten? Bei `false` sind alle Ergebnisse abgeschickt.
    pub fn fertige_warten(&self) -> bool {
        let inhalt = self.inhalt();
        let mut wartende = inhalt.stufen.iter().flatten();
        inhalt.masse_unterwegs > 0 || wartende.any(Arbeit::fuer_fertige)
    }

    #[cfg(test)]
    pub fn rechnet_vorschaubilder(&self) -> bool {
        self.inhalt().laeuft.iter().any(|(art, _)| *art == 4)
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
        let inhalt = self.inhalt();
        !inhalt.ende && !inhalt.schluss
    }

    /// Beginnt das Lesen eines Ordners in einem eigenen Faden und gibt die laufende Nummer zurück.
    /// `None`: Es wartet oder läuft schon.
    pub(super) fn starten(&self, kennung: Kennung) -> Option<u64> {
        let mut inhalt = self.inhalt();
        let hier = gelesener_ordner(&kennung);
        let gleich = |k: &Kennung| *k == kennung || hier.is_some() && gelesener_ordner(k) == hier;
        let mut wartende = inhalt.stufen.iter().flatten();
        if inhalt.ende
            || inhalt.schluss
            || inhalt.laeuft.iter().any(gleich)
            || wartende.any(|a| matches!(a, Arbeit::Ordner { .. }) && gleich(&a.kennung()))
        {
            return None;
        }
        Some(inhalt.beginnen(kennung))
    }

    pub(super) fn fertig(&self, kennung: &Kennung) {
        self.inhalt().laeuft.remove(kennung);
        // Vielleicht hat etwas genau darauf gewartet.
        self.neues.notify_all();
    }

    /// Kommt für diesen Ordner noch eine Auswertung? Eine frühere gilt dann nicht mehr.
    pub(super) fn wertet_aus(&self, ordner: &str) -> bool {
        let inhalt = self.inhalt();
        inhalt.laeuft.contains(&auswertung(ordner)) || inhalt.angaben_warten(ordner)
    }

    /// Wartet auf die nächste Arbeit und gibt sie mit ihrer laufenden Nummer zurück. `None` am Ende.
    fn nehmen(&self, faden: Faden) -> Option<(u64, Arbeit)> {
        let mut inhalt = self.inhalt();
        loop {
            if inhalt.ende {
                return None;
            }
            if let Some(arbeit) = inhalt.naechste(faden) {
                let nr = inhalt.beginnen(arbeit.kennung());
                inhalt.masse_unterwegs += usize::from(arbeit.fuer_fertige());
                return Some((nr, arbeit));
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
                    while let Some((nr, arbeit)) = faden.schlange.nehmen(art) {
                        faden.erledigen(nr, arbeit);
                    }
                })?;
        }
        Ok(())
    }

    fn erledigen(&self, nr: u64, arbeit: Arbeit) {
        let kennung = arbeit.kennung();
        let fuer_fertige = arbeit.fuer_fertige();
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
            // Dann zeigt sich beim Lesen, was es ist.
            Arbeit::Klaeren(pfade) => Some(Ergebnis::Geklaert(
                pfade.iter().map(|p| (p.clone(), p.clone())).collect(),
            )),
            Arbeit::Ordner { pfad, neu_fuer, .. } => Some(Ergebnis::Ordner {
                nr,
                pfad: pfad.clone(),
                neu_fuer: neu_fuer.clone(),
                fund: Err(io::Error::other("Unerwarteter Fehler beim Lesen.")),
            }),
            Arbeit::Ersatz {
                pfad, auswahl, alt, ..
            } => Some(Ergebnis::Ersatz {
                nr,
                pfad: pfad.clone(),
                auswahl: auswahl.clone(),
                alt: alt.clone(),
                fund: Err(io::Error::other("Unerwarteter Fehler beim Lesen.")),
            }),
            Arbeit::Abdruck(info) => Some(Ergebnis::Abdruck(info.id.clone(), None)),
            Arbeit::Schaerfe(info) => Some(Ergebnis::Schaerfe(info.id.clone(), None)),
            Arbeit::Gesichter(info) => Some(Ergebnis::Gesichter(info.id.clone(), Vec::new())),
            // Fertige Bilder warten darauf.
            Arbeit::Angaben { ordner, .. } => Some(Ergebnis::OrdnerBereit {
                nr,
                ordner: ordner.clone(),
                mit_angaben: HashSet::new(),
                merkmale: HashMap::new(),
            }),
            Arbeit::Masse { info, fuer } => {
                let grund = Err(Ladefehler::Beschaedigt);
                Some(self.masse(info, fuer.as_ref(), grund))
            }
            Arbeit::MerkmaleSichern => None,
        };
        // Ein Fehler in einem Foto darf nie das Programm beenden.
        let ergebnis =
            catch_unwind(AssertUnwindSafe(|| self.tun(nr, arbeit))).unwrap_or(gescheitert);
        // Erst danach darf dieselbe Arbeit noch einmal kommen, sonst liefe sie doppelt. Überholt sie
        // dieses Ergebnis, zeigt das die Nummer.
        self.schlange.fertig(&kennung);
        if let Some(ergebnis) = ergebnis {
            self.bote.senden(ergebnis);
        }
        if fuer_fertige {
            self.schlange.inhalt().masse_unterwegs -= 1;
        }
    }

    fn tun(&self, nr: u64, arbeit: Arbeit) -> Option<Ergebnis> {
        Some(match arbeit {
            Arbeit::Zeigen { info, fuer } => self.zeigen(&info, fuer.as_ref()),
            Arbeit::Horizont(info) => {
                let foto = self.werkstatt.laden(&info.pfad, SEITE).ok();
                let grad = foto.and_then(|f| self.werkstatt.horizont(&f.bild));
                Ergebnis::Horizont(info.id, grad)
            }
            Arbeit::Klaeren(pfade) => {
                let klaeren = |pfad: PathBuf| {
                    let ordner = self.werkstatt.gemeinter_ordner(&pfad);
                    (pfad, ordner)
                };
                Ergebnis::Geklaert(pfade.into_iter().map(klaeren).collect())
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
                    nr,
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
                    nr,
                    pfad,
                    auswahl,
                    alt,
                    fund,
                }
            }
            Arbeit::Angaben { ordner, fotos } => return self.angaben(nr, ordner, fotos),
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
            Arbeit::Masse { info, fuer } => {
                let foto = self.werkstatt.laden(&info.pfad, SEITE);
                self.masse(&info, fuer.as_ref(), foto)
            }
            Arbeit::Abdruck(info) => {
                let (abdruck, kopf) = self.werkstatt.abdruck(&self.zwischen, &info).unzip();
                if let Some(kopf) = kopf.flatten() {
                    self.bote.senden(Ergebnis::Masse {
                        foto: info.id.clone(),
                        kopf: Some(kopf),
                        vorschlag: None,
                    });
                }
                Ergebnis::Abdruck(info.id, abdruck)
            }
            Arbeit::Schaerfe(info) => {
                let schaerfe = self.werkstatt.schaerfe(&info.pfad);
                Ergebnis::Schaerfe(info.id, schaerfe)
            }
            Arbeit::Gesichter(info) => {
                let gesichter = self.werkstatt.gesichter(&info.pfad);
                Ergebnis::Gesichter(info.id, gesichter)
            }
            Arbeit::MerkmaleSichern => {
                self.merkmale.schreiben(&self.zwischen);
                return None;
            }
        })
    }

    fn zeigen(&self, info: &FotoInfo, fuer: Option<&Vorgabe>) -> Ergebnis {
        let bild = self.werkstatt.laden(&info.pfad, SEITE);
        let vorschlag = match (&bild, fuer) {
            (Ok(foto), Some(fuer)) => Some(self.vorschlag(foto, fuer)),
            _ => None,
        };
        Ergebnis::Gezeigt {
            foto: info.id.clone(),
            bild,
            vorschlag,
        }
    }

    /// Der Vorschlag ist nur eine Hilfe. Scheitert er, gilt die Mitte.
    fn vorschlag(&self, foto: &Foto, fuer: &Vorgabe) -> Berechnet {
        let quer = fuer.rahmen.verhaeltnis();
        let hochkant = foto.groesse.0 < foto.groesse.1;
        let verhaeltnis = if hochkant { 1.0 / quer } else { quer };
        let mitte = catch_unwind(AssertUnwindSafe(|| {
            self.werkstatt
                .vorschlag(&foto.bild, verhaeltnis, fuer.gesichter)
        }));
        fuer.mit(mitte.unwrap_or([0.5; 2]))
    }

    /// Vielleicht ließ sich das Foto nicht laden. Sind die Maße trotzdem bekannt, gilt die Mitte,
    /// und das Ablegen meldet, was los ist. `info` ist vom Beginn der Arbeit, inzwischen können die
    /// Maße da sein.
    fn masse(
        &self,
        info: &FotoInfo,
        fuer: Option<&Vorgabe>,
        foto: Result<Foto, Ladefehler>,
    ) -> Ergebnis {
        let foto = match foto {
            Err(grund) if info.breite == 0 => return Ergebnis::OhneMasse(info.id.clone(), grund),
            foto => foto.ok(),
        };
        let vorschlag = fuer.map(|fuer| match &foto {
            Some(foto) => self.vorschlag(foto, fuer),
            None => fuer.mit([0.5; 2]),
        });
        Ergebnis::Masse {
            foto: info.id.clone(),
            kopf: foto.as_ref().map(kopf),
            vorschlag,
        }
    }

    fn angaben(
        &self,
        nr: u64,
        ordner: String,
        fotos: Vec<(FotoId, PathBuf, i64)>,
    ) -> Option<Ergebnis> {
        let ort = Path::new(&ordner);
        let mut bekannt = self.zwischen.angaben(ort);
        let mut neu = false;
        let mut buendel = Vec::new();
        let mut mit_angaben = HashSet::new();
        let mut ueberholt = false;
        for (foto, pfad, geaendert) in fotos {
            {
                let inhalt = self.schlange.inhalt();
                if inhalt.ende || inhalt.schluss {
                    return None;
                }
                ueberholt = inhalt.angaben_warten(&ordner);
            }
            if ueberholt {
                break;
            }
            let angaben = match bekannt.get(&foto) {
                Some(da) if da.gilt_fuer(geaendert) => da.clone(),
                _ => match self.werkstatt.kopf(&pfad) {
                    Ok(kopf) => {
                        let mut angaben = Gemerkt::from(kopf);
                        angaben.geaendert = Some(geaendert);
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
        if ueberholt {
            // Die nächste Auswertung findet im Zwischenspeicher, was bis hier gelesen ist.
            return None;
        }
        let merkmale = self.zwischen.merkmale(ort);
        Some(Ergebnis::OrdnerBereit {
            nr,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn ordner(pfad: &str, neu_fuer: Option<&str>) -> Arbeit {
        Arbeit::Ordner {
            pfad: PathBuf::from(pfad),
            ziele: Vec::new(),
            neu_fuer: neu_fuer.map(|id| AuswahlId(id.into())),
        }
    }

    fn naechste(schlange: &Schlange) -> Option<Kennung> {
        let mut inhalt = schlange.inhalt();
        let kennung = inhalt.naechste(Faden::Alles)?.kennung();
        inhalt.laeuft.insert(kennung.clone());
        Some(kennung)
    }

    /// Zweimal zugleich dieselbe Platte zu durchsuchen, macht beides langsamer.
    #[test]
    fn derselbe_ordner_wird_nie_zweimal_zugleich_gelesen() {
        let schlange = Schlange::default();
        schlange.einreihen(Stufe::Gleich, ordner("D:\\A", None));
        schlange.einreihen(Stufe::Gleich, ordner("D:\\A", Some("x")));
        schlange.einreihen(Stufe::Gleich, ordner("D:\\B", Some("x")));
        let a = naechste(&schlange).unwrap();
        assert!(naechste(&schlange).unwrap().1.starts_with("D:\\B"));
        assert_eq!(naechste(&schlange), None);
        assert_eq!(schlange.starten(ordner("D:\\A", Some("y")).kennung()), None);
        schlange.fertig(&a);
        assert_eq!(
            naechste(&schlange),
            Some(ordner("D:\\A", Some("x")).kennung())
        );
    }

    /// Auch ein Ordner darf heißen wie ein Foto. Er ist trotzdem ein anderer als der darum.
    #[test]
    fn ein_ordner_mit_fotoendung_wird_beim_start_nicht_uebergangen() {
        let schlange = Schlange::default();
        let erste = schlange.starten(ordner("D:\\A", None).kennung());
        let zweite = schlange.starten(ordner("D:\\A\\X.gif", None).kennung());
        assert!(erste.is_some() && erste < zweite);
    }

    #[test]
    fn eine_neue_liste_wartet_auf_die_laufende_auswertung() {
        let angaben = |anzahl: u64| Arbeit::Angaben {
            ordner: "D:\\A".into(),
            fotos: (0..anzahl)
                .map(|nr| (FotoId::neu("D:\\A\\1.jpg", nr, 0), PathBuf::new(), 0))
                .collect(),
        };
        let schlange = Schlange::default();
        schlange.einreihen(Stufe::Nebenbei, angaben(1));
        let laufend = naechste(&schlange).unwrap();
        schlange.einreihen(Stufe::Nebenbei, angaben(2));
        schlange.einreihen(Stufe::Nebenbei, angaben(3));
        assert_eq!(naechste(&schlange), None);
        schlange.fertig(&laufend);
        // Von den wartenden zählt nur die letzte.
        let mut inhalt = schlange.inhalt();
        let arbeit = inhalt.naechste(Faden::Alles);
        assert!(matches!(arbeit, Some(Arbeit::Angaben { fotos, .. }) if fotos.len() == 3));
        assert!(inhalt.naechste(Faden::Alles).is_none());
    }
}
