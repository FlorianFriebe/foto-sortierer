//! Alles, was dauert, geschieht hier im Hintergrund: Fotos laden, Ordner lesen, speichern.
//!
//! [`Arbeiter::befehl`] ist der Weg für jede Handlung: Es ändert den Zustand, verteilt die
//! Aufträge und gibt zurück, was nur das Fenster tun kann, etwa Dialoge und Hinweise.
//! [`Arbeiter::verarbeiten`] holt fertige Ergebnisse ab, einmal je gezeichnetem Bild.

mod aehnlich;
mod lesen;
mod schlange;
mod schreiber;
#[cfg(test)]
mod tests;
pub mod werkstatt;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use ablage::ausgabe::{self, Bild};
use ablage::orte::Orte;
use ablage::stand::{Ablage, Takt, Was};
use ablage::suche::Fund;
use ablage::zwischen::{GRENZE, Gemerkt, Merkmal, Vorschau, Zwischen};
use bild::aufnahme::Kopf;
use bild::auswerten::Urteil;
use bild::laden::{Foto, Ladefehler};
use kern::anwenden;
use kern::auswahl::{Auswahl, AuswahlId, Entscheidung, FotoId};
use kern::befehl::{Auftrag, Befehl, Meldung};
use kern::umzug::Zielkennungen;
use kern::zustand::{Ansicht, FotoInfo, Zeit, Zustand, ist_offen};

use aehnlich::Aehnlich;
use lesen::Neueste;
use schlange::{Arbeit, Faeden, Schlange, Stufe, kopf};
use schreiber::{Abgleich, Post, Schreiber};
use werkstatt::Werkstatt;

/// Längere Seite eines Fotos auf dem Schirm.
pub const SEITE: u32 = 2048;
/// So viele Fotos liegen im Voraus bereit.
const VORAUS: usize = 5;
/// So viele Vorschaubilder bleiben im Speicher, zusammen etwa 80 MB.
const VORSCHAUBILDER: usize = 300;
/// Kurz vor Ablauf der Frist beim Beenden hört das Speichern von Bildern auf.
const RESERVE: Duration = Duration::from_millis(1500);

/// Was ein Arbeiter zurückgibt.
enum Ergebnis {
    Gezeigt {
        foto: FotoId,
        bild: Result<Foto, Ladefehler>,
        vorschlag: Option<[f32; 2]>,
    },
    Horizont(FotoId, Option<f32>),
    /// Zu jedem gewählten Pfad der Ordner, der gemeint ist
    Geklaert(Vec<(PathBuf, PathBuf)>),
    /// `nr` ist die laufende Nummer der Arbeit, auch bei den folgenden.
    Ordner {
        nr: u64,
        pfad: PathBuf,
        neu_fuer: Option<AuswahlId>,
        fund: io::Result<Fund>,
    },
    /// Ordner, der in dieser Auswahl `alt` ersetzen soll
    Ersatz {
        nr: u64,
        pfad: PathBuf,
        auswahl: AuswahlId,
        alt: String,
        fund: io::Result<Fund>,
    },
    Angaben(Vec<(FotoId, Gemerkt)>),
    /// Der Ordner ist ausgewertet.
    OrdnerBereit {
        nr: u64,
        ordner: String,
        /// Fotos, deren Angaben sich lesen ließen
        mit_angaben: HashSet<FotoId>,
        /// was zum Vergleichen schon bekannt ist
        merkmale: HashMap<FotoId, Merkmal>,
    },
    Abdruck(FotoId, Option<u64>),
    Schaerfe(FotoId, Option<f32>),
    Vorschaubild {
        foto: FotoId,
        bild: Result<Vorschau, Ladefehler>,
        kopf: Option<Kopf>,
    },
    Masse(FotoId, Kopf),
    Gesichert(Was, io::Result<()>),
    Abgeglichen(AuswahlId, ausgabe::Ergebnis),
    Fehler(String),
}

/// Bringt Ergebnisse zurück und weckt die Oberfläche. Sonst zeichnet sie nicht.
#[derive(Clone)]
struct Bote {
    sender: Sender<Ergebnis>,
    wecken: Arc<dyn Fn() + Send + Sync>,
}

impl Bote {
    fn senden(&self, ergebnis: Ergebnis) {
        // Ohne Empfänger ist das Programm schon am Ende.
        if self.sender.send(ergebnis).is_ok() {
            (self.wecken)();
        }
    }
}

struct Gemerktes {
    bild: Result<Arc<Vorschau>, Ladefehler>,
    benutzt: u64,
}

pub struct Arbeiter {
    schlange: Arc<Schlange>,
    post: Arc<Post>,
    werkstatt: Arc<dyn Werkstatt>,
    bote: Bote,
    ergebnisse: Receiver<Ergebnis>,
    takt: Takt,
    /// Fotos in der Größe zum Zeigen, nur die aus `wunsch`
    fotos: HashMap<FotoId, Result<Arc<Foto>, Ladefehler>>,
    wunsch: Vec<FotoId>,
    /// das sichtbare Foto und das davor
    sichtbar: Option<FotoId>,
    davor: Option<FotoId>,
    vorschaubilder: HashMap<FotoId, Gemerktes>,
    zaehler: u64,
    aehnlich: Aehnlich,
    zwischen: Arc<Zwischen>,
    /// Fertig ausgewertete Ordner mit den Fotos, deren Angaben sich lesen ließen
    ausgewertet: HashMap<String, HashSet<FotoId>>,
    neueste: Neueste,
    /// Auswahlen mit einem Ja, für das noch die Maße des Fotos fehlen
    unvollstaendig: BTreeSet<AuswahlId>,
    /// Auswahlen, deren Zielordner zuletzt nicht erreichbar war
    gescheitert: BTreeSet<AuswahlId>,
    /// Gemeldete Störungen. Jede erscheint einmal, bis sie behoben ist.
    stoerungen: BTreeMap<String, String>,
}

impl Arbeiter {
    /// `wecken` läuft in fremden Fäden, sobald es etwas abzuholen gibt.
    pub fn starten(
        orte: &Orte,
        ablage: Ablage,
        werkstatt: impl Werkstatt,
        wecken: impl Fn() + Send + Sync + 'static,
    ) -> io::Result<Self> {
        let kerne = std::thread::available_parallelism().map_or(2, usize::from);
        let anzahl = kerne.saturating_sub(1).clamp(2, 6);
        let (sender, ergebnisse) = channel();
        let bote = Bote {
            sender,
            wecken: Arc::new(wecken),
        };
        let werkstatt = Arc::new(werkstatt);
        let schlange = Arc::new(Schlange::default());
        let post = Arc::new(Post::default());
        let aehnlich = Aehnlich::default();
        let zwischen = Arc::new(Zwischen::neu(orte, GRENZE));
        let faeden = Faeden {
            schlange: schlange.clone(),
            werkstatt: werkstatt.clone(),
            zwischen: zwischen.clone(),
            merkmale: aehnlich.sicherung.clone(),
            bote: bote.clone(),
        };
        faeden.starten(anzahl)?;
        let schreiber = Schreiber {
            post: post.clone(),
            ablage,
            werkstatt: werkstatt.clone(),
            bote: bote.clone(),
            // Das Rechnen selbst nutzt schon mehrere Kerne, und das nächste Foto geht vor.
            gleichzeitig: (anzahl / 2).max(1),
        };
        schreiber.starten()?;
        Ok(Self {
            schlange,
            post,
            werkstatt,
            bote,
            ergebnisse,
            takt: Takt::default(),
            fotos: HashMap::new(),
            wunsch: Vec::new(),
            sichtbar: None,
            davor: None,
            vorschaubilder: HashMap::new(),
            zaehler: 0,
            aehnlich,
            zwischen,
            ausgewertet: HashMap::new(),
            neueste: Neueste::default(),
            unvollstaendig: BTreeSet::new(),
            gescheitert: BTreeSet::new(),
            stoerungen: BTreeMap::new(),
        })
    }

    // ---- Für die Oberfläche ----

    /// Führt einen Befehl aus. Zurück kommt, was das Fenster selbst tun muss.
    pub fn befehl(&mut self, z: &mut Zustand, befehl: Befehl, jetzt: Zeit) -> Vec<Auftrag> {
        let auftraege = anwenden(z, befehl, jetzt);
        let rest = self.verteilen(z, auftraege, jetzt.ms);
        self.sichern(z, jetzt.ms);
        rest
    }

    /// Liest die Quellordner aller gemerkten Auswahlen im Hintergrund ein, ohne Start oder
    /// Oberfläche aufzuhalten. Jeder eigene Datenträger bzw. jede Netzwerkfreigabe läuft in einem
    /// eigenen Faden, damit ein fehlendes Netzlaufwerk nichts anderes blockiert.
    pub fn start_ordner_lesen(&self, z: &Zustand) {
        let ziele = ziele(z);
        let mut gesehen = HashSet::new();
        let mut nach_wurzel: Vec<(String, Vec<PathBuf>)> = Vec::new();
        for pfad in z
            .auswahlen
            .iter()
            .flat_map(|a| &a.ordner)
            .map(|o| &o.pfad)
            .filter(|p| !p.is_empty() && !z.bestand.contains_key(p.as_str()))
        {
            if !gesehen.insert(pfad.clone()) {
                continue;
            }
            let wurzel = ordner_wurzel(pfad);
            match nach_wurzel.iter_mut().find(|(w, _)| *w == wurzel) {
                Some((_, liste)) => liste.push(PathBuf::from(pfad)),
                None => nach_wurzel.push((wurzel, vec![PathBuf::from(pfad)])),
            }
        }
        for (_, ordner) in nach_wurzel {
            let schlange = self.schlange.clone();
            let werkstatt = self.werkstatt.clone();
            let bote = self.bote.clone();
            let ziele = ziele.clone();
            let _ = std::thread::Builder::new()
                .name("start-ordner".into())
                .spawn(move || {
                    for pfad in ordner {
                        if !schlange.weiter() {
                            break;
                        }
                        let kennung = Arbeit::Ordner {
                            pfad: pfad.clone(),
                            ziele: Vec::new(),
                            neu_fuer: None,
                        }
                        .kennung();
                        let Some(nr) = schlange.starten(kennung.clone()) else {
                            continue;
                        };
                        let fund = catch_unwind(AssertUnwindSafe(|| {
                            werkstatt.ordner_lesen(&pfad, &ziele, &mut || schlange.weiter())
                        }))
                        .unwrap_or_else(|_| {
                            Err(io::Error::other("Unerwarteter Fehler beim Lesen."))
                        });
                        schlange.fertig(&kennung);
                        bote.senden(Ergebnis::Ordner {
                            nr,
                            pfad,
                            neu_fuer: None,
                            fund,
                        });
                    }
                });
        }
    }

    /// Holt ab, was inzwischen fertig ist, und sichert, was fällig ist.
    pub fn verarbeiten(&mut self, z: &mut Zustand, jetzt: Zeit) -> Vec<Auftrag> {
        let mut rest = Vec::new();
        while let Ok(ergebnis) = self.ergebnisse.try_recv() {
            rest.extend(self.einarbeiten(z, ergebnis, jetzt));
        }
        for meldung in self.aehnlich.ordnen(z, &self.schlange) {
            let auftraege = anwenden(z, Befehl::Gemeldet(meldung), jetzt);
            rest.extend(self.verteilen(z, auftraege, jetzt.ms));
        }
        self.sichern(z, jetzt.ms);
        rest
    }

    /// Wann [`Self::verarbeiten`] spätestens wieder laufen soll, auf der Uhr von [`Zeit::ms`].
    pub fn wecken_um(&self) -> Option<u64> {
        self.takt.wecken()
    }

    /// Ein Foto in Anzeigegröße. `None`: wird noch geladen.
    pub fn foto(&self, id: &FotoId) -> Option<&Result<Arc<Foto>, Ladefehler>> {
        self.fotos.get(id)
    }

    /// Alle Fotos, die in Anzeigegröße bereitliegen, das sichtbare zuerst.
    pub fn fotos(&self) -> impl Iterator<Item = (&FotoId, &Result<Arc<Foto>, Ladefehler>)> {
        self.wunsch
            .iter()
            .filter_map(|id| self.fotos.get_key_value(id))
    }

    /// Sagt, welche Vorschaubilder gerade zu sehen sind. Was vorher gewünscht und noch nicht
    /// begonnen war, entfällt.
    pub fn vorschaubilder_wuenschen(&mut self, fotos: &[&FotoInfo]) {
        self.zaehler += 1;
        let mut fehlende = Vec::new();
        for info in fotos {
            match self.vorschaubilder.get_mut(&info.id) {
                Some(da) => da.benutzt = self.zaehler,
                None => fehlende.push((*info).clone()),
            }
        }
        self.schlange.vorschaubilder(fehlende);
    }

    pub fn vorschaubild(&self, id: &FotoId) -> Option<&Result<Arc<Vorschau>, Ladefehler>> {
        self.vorschaubilder.get(id).map(|g| &g.bild)
    }

    /// Vergleicht die Schärfe ähnlicher Fotos (S22). Leer, solange sie noch ermittelt wird.
    pub fn urteile(&self, fotos: &[FotoId]) -> Vec<Urteil> {
        self.aehnlich.urteile(fotos)
    }

    /// Ein schon behaltenes Foto mit demselben Motiv, zum Beispiel eine Kopie in einem anderen
    /// Ordner (S23). Geht alle behaltenen durch, also nicht für viele Fotos auf einmal fragen.
    pub fn schon_behalten(&self, z: &Zustand, foto: &FotoId) -> Option<FotoId> {
        self.aehnlich.schon_behalten(z, foto)
    }

    /// Hat das Ablegen fertiger Bilder zuletzt nicht geklappt?
    pub fn gestoert(&self) -> bool {
        !self.gescheitert.is_empty()
    }

    /// „Noch einmal“ nach einer Störung im Zielordner.
    pub fn noch_einmal(&mut self, z: &Zustand) {
        self.stoerungen.clear();
        for id in std::mem::take(&mut self.gescheitert) {
            self.abgleichen(z, &id, false);
        }
    }

    /// Sichert alles und legt fertige Bilder noch ab, solange die Frist reicht. Was dann fehlt,
    /// holt der nächste Start nach. Scheiterndes Sichern wird bis zum Fristende wiederholt und
    /// gemeldet, damit kein Stand still verloren geht.
    pub fn beenden(
        mut self,
        z: &mut Zustand,
        uhr: impl Fn() -> Zeit,
        frist: Duration,
    ) -> Vec<Auftrag> {
        const VERSUCH_ABSTAND: Duration = Duration::from_millis(50);
        let beginn = Instant::now();
        let mut rest = Vec::new();
        if z.entwurf.is_some() {
            // Eine vorbereitete Auswahl bleibt, genau wie beim Klick aufs Haus.
            rest = self.befehl(z, Befehl::Startseite, uhr());
        }
        self.schlange.beenden();
        self.post.eilen();
        let mut wiederholen: BTreeMap<Was, Instant> = BTreeMap::new();
        let mut gescheitert: BTreeMap<Was, String> = BTreeMap::new();
        loop {
            while let Ok(ergebnis) = self.ergebnisse.try_recv() {
                self.spaet(
                    z,
                    ergebnis,
                    uhr(),
                    &mut wiederholen,
                    &mut gescheitert,
                    &mut rest,
                    VERSUCH_ABSTAND,
                );
            }
            let jetzt_zeit = Instant::now();
            let faellig_wieder: Vec<_> = wiederholen
                .iter()
                .filter(|(_, ab)| **ab <= jetzt_zeit)
                .map(|(was, _)| was.clone())
                .collect();
            for was in faellig_wieder {
                wiederholen.remove(&was);
                self.takt.geaendert(was);
            }
            let alles = self.takt.alles(uhr().ms);
            self.schreiben(z, alles);
            // Erst fragen, dann nachsehen: Ein Ergebnis kommt, bevor die Post wieder leer ist.
            if self.post.leer() && wiederholen.is_empty() {
                match self.ergebnisse.try_recv() {
                    Ok(ergebnis) => self.spaet(
                        z,
                        ergebnis,
                        uhr(),
                        &mut wiederholen,
                        &mut gescheitert,
                        &mut rest,
                        VERSUCH_ABSTAND,
                    ),
                    Err(_) => break,
                }
            }
            let vergangen = beginn.elapsed();
            if vergangen >= frist {
                break;
            }
            if vergangen + RESERVE.min(frist / 2) >= frist {
                self.post.abbrechen();
            }
            let warten = Duration::from_millis(20).min(frist.saturating_sub(vergangen));
            if let Ok(ergebnis) = self.ergebnisse.recv_timeout(warten) {
                self.spaet(
                    z,
                    ergebnis,
                    uhr(),
                    &mut wiederholen,
                    &mut gescheitert,
                    &mut rest,
                    VERSUCH_ABSTAND,
                );
            }
        }
        // Erst jetzt, denn eben kamen vielleicht noch fertige Messungen an.
        self.aehnlich.sichern(z, &self.zwischen);
        for text in gescheitert.into_values() {
            let auftrag = Auftrag::Hinweis(kern::befehl::Hinweis::Fehler(text));
            if !rest.contains(&auftrag) {
                rest.push(auftrag);
            }
        }
        rest
    }

    #[allow(clippy::too_many_arguments)]
    fn spaet(
        &mut self,
        z: &mut Zustand,
        ergebnis: Ergebnis,
        jetzt: Zeit,
        wiederholen: &mut BTreeMap<Was, Instant>,
        gescheitert: &mut BTreeMap<Was, String>,
        rest: &mut Vec<Auftrag>,
        abstand: Duration,
    ) {
        match ergebnis {
            Ergebnis::Gesichert(was, Ok(())) => {
                wiederholen.remove(&was);
                gescheitert.remove(&was);
                rest.extend(self.einarbeiten(z, Ergebnis::Gesichert(was, Ok(())), jetzt));
            }
            Ergebnis::Gesichert(was, Err(e)) => {
                let text = format!("Der Stand lässt sich nicht sichern: {e}");
                gescheitert.insert(was.clone(), text);
                wiederholen.insert(was, Instant::now() + abstand);
            }
            anderes => {
                rest.extend(self.einarbeiten(z, anderes, jetzt));
            }
        }
    }

    fn einarbeiten(&mut self, z: &mut Zustand, ergebnis: Ergebnis, jetzt: Zeit) -> Vec<Auftrag> {
        // Mit den Maßen dieses Fotos lässt sich vielleicht ablegen, was bisher warten musste.
        let vermessen = match &ergebnis {
            Ergebnis::Gezeigt {
                foto, bild: Ok(_), ..
            }
            | Ergebnis::Masse(foto, _) => Some(foto.clone()),
            _ => None,
        };
        let mut rest = Vec::new();
        for meldung in self.aufnehmen(z, ergebnis) {
            let auftraege = anwenden(z, Befehl::Gemeldet(meldung), jetzt);
            rest.extend(self.verteilen(z, auftraege, jetzt.ms));
        }
        if let Some(foto) = vermessen {
            for id in self.unvollstaendig.clone() {
                let wartet =
                    |a: &Auswahl| a.id == id && a.entscheidung(&foto) == Some(Entscheidung::Ja);
                if z.auswahlen.iter().any(wartet) {
                    self.abgleichen(z, &id, false);
                }
            }
        }
        rest
    }

    // ---- Aufträge ----

    fn verteilen(&mut self, z: &Zustand, auftraege: Vec<Auftrag>, jetzt: u64) -> Vec<Auftrag> {
        let mut rest = Vec::new();
        let mut laden = Vec::new();
        for auftrag in auftraege {
            match auftrag {
                Auftrag::Laden(foto) => laden.push(foto),
                Auftrag::Abgleichen(id) => self.abgleichen(z, &id, false),
                Auftrag::Nummerieren(id) => self.abgleichen(z, &id, true),
                Auftrag::NochEinmalAblegen => self.noch_einmal(z),
                Auftrag::StandSichern(id) => self.takt.geaendert(Was::Auswahl(id)),
                Auftrag::StandSofortSichern(id) => {
                    self.takt.geaendert(Was::Auswahl(id));
                    let alles = self.takt.alles(jetzt);
                    self.schreiben(z, alles);
                }
                Auftrag::EinstellungenSichern => self.takt.geaendert(Was::Einstellungen),
                Auftrag::StandAblegen(id) => {
                    self.takt.vergessen(&Was::Auswahl(id.clone()));
                    self.gescheitert.remove(&id);
                    self.unvollstaendig.remove(&id);
                    self.post.ablegen(id);
                }
                Auftrag::OrdnerKlaeren(pfade) => lesen::klaeren(&self.schlange, pfade),
                Auftrag::OrdnerLesen { pfad, neu_fuer } => {
                    let arbeit = Arbeit::Ordner {
                        pfad,
                        ziele: ziele(z),
                        neu_fuer,
                    };
                    self.schlange.einreihen(Stufe::Gleich, arbeit);
                }
                Auftrag::OrdnerErsetzenLesen { pfad, auswahl, alt } => {
                    let arbeit = Arbeit::Ersatz {
                        pfad,
                        ziele: ziele(z),
                        auswahl,
                        alt,
                    };
                    self.schlange.einreihen(Stufe::Gleich, arbeit);
                }
                Auftrag::Auswerten(ordner) => {
                    self.ausgewertet.remove(&ordner);
                    let fotos = z.bestand.get(&ordner).into_iter().flatten();
                    let fotos = fotos
                        .map(|f| (f.id.clone(), f.pfad.clone(), f.geaendert))
                        .collect();
                    let arbeit = Arbeit::Angaben { ordner, fotos };
                    self.schlange.einreihen(Stufe::Nebenbei, arbeit);
                }
                Auftrag::HorizontSuchen(foto) => {
                    if let Some(info) = z.foto(&foto) {
                        let arbeit = Arbeit::Horizont(info.clone());
                        self.schlange.einreihen(Stufe::Sichtbar, arbeit);
                    }
                }
                auftrag => rest.push(auftrag),
            }
        }
        if !laden.is_empty() {
            self.laden(z, laden);
        }
        rest
    }

    /// Stellt zusammen, welche Fotos bereitliegen sollen. Alles andere wird verworfen.
    fn laden(&mut self, z: &Zustand, laden: Vec<FotoId>) {
        if self.sichtbar.as_ref() != laden.first() {
            self.davor = self.sichtbar.take();
            self.sichtbar = laden.first().cloned();
        }
        let mut wunsch = laden;
        if let Some(a) = z.aktiv()
            && z.vergleich.is_none()
            // Dort gibt es nur die große Vorschau, und die nennt ihre Nachbarn selbst
            && z.ansicht != Ansicht::Ordner
        {
            let reihe: Vec<_> = match z.ansicht {
                Ansicht::Ansehen => z.gezeigte(a),
                _ => z.fotos(a).into_iter().map(|f| f.id.clone()).collect(),
            };
            let hier = self
                .sichtbar
                .as_ref()
                .and_then(|id| reihe.iter().position(|f| f == id));
            let (vorn, hinten) = reihe.split_at(hier.map_or(0, |i| i + 1));
            let gezeigt = z.ansicht == Ansicht::Ansehen;
            wunsch.extend(
                hinten
                    .iter()
                    .chain(vorn)
                    .filter(|f| Some(*f) != self.sichtbar.as_ref())
                    .filter(|f| gezeigt || ist_offen(a, f))
                    .take(VORAUS)
                    .cloned(),
            );
        }
        wunsch.extend(self.davor.clone());
        let mut gesehen = HashSet::new();
        wunsch.retain(|f| gesehen.insert(f.clone()));

        self.fotos.retain(|f, _| gesehen.contains(f));
        let arbeiten = wunsch
            .iter()
            .filter(|f| !self.fotos.contains_key(f))
            .filter_map(|f| z.foto(f))
            .map(|info| Arbeit::Zeigen {
                info: info.clone(),
                rahmen: z
                    .aktiv()
                    .filter(|_| {
                        z.einstellungen.bedienung.schlauer_ausschnitt && info.vorschlag.is_none()
                    })
                    .map(|a| a.rahmen.clone()),
            })
            .collect();
        self.schlange.zeigen(arbeiten);
        self.wunsch = wunsch;
    }

    fn abgleichen(&mut self, z: &Zustand, id: &AuswahlId, neu_zaehlen: bool) {
        let Some(a) = z.auswahlen.iter().find(|a| a.id == *id) else {
            return;
        };
        if a.ablage.ort.is_empty() {
            return;
        }
        let ordner: HashMap<_, _> = a
            .ordner
            .iter()
            .filter(|o| o.gewaehlt)
            .flat_map(|o| {
                z.bestand
                    .get(&o.pfad)
                    .into_iter()
                    .flatten()
                    .map(move |f| (&f.id, o))
            })
            .collect();
        self.unvollstaendig.remove(id);
        let mut zeiten_fehlen = false;
        let mut bilder = Vec::new();
        for info in z.fotos(a) {
            if a.entscheidung(&info.id) != Some(Entscheidung::Ja) {
                continue;
            }
            let Some(o) = ordner.get(&info.id) else {
                continue;
            };
            let bearbeitet = a
                .fotos
                .get(&info.id)
                .is_some_and(|f| f.bearbeitung.is_some());
            let ausgewertet = self.ausgewertet.get(&o.pfad);
            if info.breite == 0 && bearbeitet && ausgewertet.is_none() {
                // Die Aufnahmezeit kommt noch, erst mit ihr steht der Name fest. Danach geht es
                // von selbst weiter. Ein Bild, das schon im Zielordner liegt, bleibt solange so.
                self.unvollstaendig.insert(id.clone());
                zeiten_fehlen = true;
                continue;
            }
            let angaben = ausgewertet.is_some_and(|fotos| fotos.contains(&info.id));
            if info.breite == 0 && !(bearbeitet && angaben) {
                // Ob Quer oder Hochkant, steht erst mit den Maßen fest. Ließen sich die Angaben
                // nicht lesen, fehlt auch die Aufnahmezeit für den Namen.
                self.unvollstaendig.insert(id.clone());
                let arbeit = Arbeit::Masse(info.clone());
                self.schlange.einreihen(Stufe::Gleich, arbeit);
                continue;
            }
            bilder.push(Bild {
                info: info.clone(),
                bearbeitung: z.bearbeitung(a, &info.id),
                ordner: o.name().to_owned(),
                ort: o.ort.clone(),
                stil: o.stil.clone(),
            });
        }
        self.post.abgleichen(Abgleich {
            auswahl: a.clone(),
            bilder,
            neu_zaehlen,
            zeiten_fehlen,
        });
    }

    fn sichern(&mut self, z: &Zustand, jetzt: u64) {
        let faellig = self.takt.faellig(jetzt);
        self.schreiben(z, faellig);
    }

    fn schreiben(&self, z: &Zustand, liste: Vec<Was>) {
        for was in liste {
            match was {
                Was::Einstellungen => self.post.einstellungen(z.einstellungen.clone()),
                Was::Auswahl(id) => {
                    if let Some(a) = z.auswahlen.iter().find(|a| a.id == id) {
                        self.post.auswahl(a.clone());
                    }
                }
            }
        }
    }

    // ---- Ergebnisse ----

    fn aufnehmen(&mut self, z: &Zustand, ergebnis: Ergebnis) -> Vec<Meldung> {
        match ergebnis {
            Ergebnis::Gezeigt {
                foto,
                bild,
                vorschlag,
            } => {
                let mut meldungen = Vec::new();
                if let (Ok(bild), Some(info)) = (&bild, z.foto(&foto)) {
                    let mut neu = info.clone();
                    Gemerkt::from(kopf(bild)).eintragen(&mut neu);
                    neu.vorschlag = vorschlag.or(neu.vorschlag);
                    if neu != *info {
                        meldungen.push(Meldung::FotoAusgewertet(neu));
                    }
                }
                if self.wunsch.contains(&foto) {
                    self.fotos.insert(foto, bild.map(Arc::new));
                }
                meldungen
            }
            Ergebnis::Horizont(foto, grad) => vec![Meldung::HorizontGefunden { foto, grad }],
            Ergebnis::Geklaert(pfade) => vec![Meldung::OrdnerGeklaert(pfade)],
            Ergebnis::Ordner {
                nr,
                pfad,
                neu_fuer,
                fund,
            } => {
                // Gemerkt war eine Datei, weil das Programm vor dem Klären endete. Das stimmt auch
                // dann, wenn die Liste der Fotos schon überholt ist.
                let datei = fund.as_ref().ok().filter(|f| f.ordner != pfad);
                let geklaert = datei.map(|f| vec![(pfad.clone(), f.ordner.clone())]);
                let mut meldungen: Vec<_> =
                    geklaert.map(Meldung::OrdnerGeklaert).into_iter().collect();
                if let Some(fund) = self.neueste.lesen(z, nr, &pfad, neu_fuer.as_ref(), fund) {
                    meldungen.extend(ordner_meldungen(&pfad, neu_fuer, fund));
                }
                meldungen
            }
            Ergebnis::Ersatz {
                nr,
                pfad,
                auswahl,
                alt,
                fund,
            } => {
                let fund = self.neueste.lesen(z, nr, &pfad, Some(&auswahl), fund);
                fund.map_or(Vec::new(), |fund| {
                    ersatz_meldungen(&pfad, auswahl, alt, fund)
                })
            }
            Ergebnis::Angaben(angaben) => {
                let angaben: HashMap<_, _> = angaben.into_iter().collect();
                let mut gesehen = HashSet::new();
                let neue = z.bestand.values().flatten().filter_map(|info| {
                    let mut neu = info.clone();
                    let angaben = angaben.get(&info.id)?;
                    let mut angaben = angaben.gilt_fuer(info.geaendert).then(|| angaben.clone())?;
                    if angaben.breite == 0 {
                        // Bei HEIC sind die Maße erst nach dem Laden bekannt.
                        (angaben.breite, angaben.hoehe) = (info.breite, info.hoehe);
                    }
                    angaben.eintragen(&mut neu);
                    (neu != *info && gesehen.insert(&info.id)).then_some(neu)
                });
                vec![Meldung::FotosAusgewertet(neue.collect())]
            }
            Ergebnis::Abdruck(foto, abdruck) => {
                self.aehnlich.abdruck(foto, abdruck);
                Vec::new()
            }
            Ergebnis::Schaerfe(foto, schaerfe) => {
                self.aehnlich.schaerfe(foto, schaerfe);
                Vec::new()
            }
            // Inzwischen neu gelesen, die nächste Auswertung kommt noch.
            Ergebnis::OrdnerBereit { nr, ordner, .. }
                if !self.neueste.bereit(&ordner, nr) || self.schlange.wertet_aus(&ordner) =>
            {
                Vec::new()
            }
            Ergebnis::OrdnerBereit {
                nr: _,
                ordner,
                mit_angaben,
                merkmale,
            } => {
                self.ausgewertet.insert(ordner.clone(), mit_angaben);
                self.aehnlich
                    .ordner_bereit(z, &ordner, merkmale, &self.schlange);
                // Holt nach, was ein früheres Ende offen ließ, und sieht, was gelöscht wurde.
                let betroffen: Vec<_> = z
                    .auswahlen
                    .iter()
                    .filter(|a| a.ordner.iter().any(|o| o.gewaehlt && o.pfad == ordner))
                    .filter(|a| {
                        let mut staende = a.fotos.values();
                        staende
                            .any(|f| f.datei.is_some() || f.entscheidung == Some(Entscheidung::Ja))
                    })
                    .map(|a| a.id.clone())
                    .collect();
                for id in betroffen {
                    self.abgleichen(z, &id, false);
                }
                Vec::new()
            }
            Ergebnis::Vorschaubild { foto, bild, kopf } => {
                self.vorschaubilder.insert(
                    foto.clone(),
                    Gemerktes {
                        bild: bild.map(Arc::new),
                        benutzt: self.zaehler,
                    },
                );
                self.vorschaubilder_begrenzen();
                kopf.and_then(|kopf| masse_melden(z, &foto, kopf))
                    .into_iter()
                    .collect()
            }
            Ergebnis::Masse(foto, kopf) => masse_melden(z, &foto, kopf).into_iter().collect(),
            Ergebnis::Gesichert(was, ergebnis) => {
                let schluessel = format!("sichern {was:?}");
                match ergebnis {
                    Ok(()) => {
                        self.stoerungen.remove(&schluessel);
                        Vec::new()
                    }
                    Err(e) => {
                        self.takt.geaendert(was);
                        let text = format!("Der Stand lässt sich nicht sichern: {e}");
                        self.stoerung(schluessel, text)
                    }
                }
            }
            Ergebnis::Abgeglichen(id, ergebnis) => self.abgeglichen(z, id, ergebnis),
            Ergebnis::Fehler(text) => vec![Meldung::Fehler(text)],
        }
    }

    fn abgeglichen(
        &mut self,
        z: &Zustand,
        id: AuswahlId,
        ergebnis: ausgabe::Ergebnis,
    ) -> Vec<Meldung> {
        // Der Zielordner kennt die Fotos vielleicht noch unter der Kennung von vor einem Umzug.
        let auswahl = z.auswahlen.iter().find(|a| a.id == id);
        let kennungen = auswahl.map(Zielkennungen::von).unwrap_or_default();
        let mut meldungen: Vec<_> = ergebnis
            .abgelegt
            .into_iter()
            .filter_map(|(foto, datei)| {
                self.stoerungen.remove(&format!("foto {}", foto.als_text()));
                Some(Meldung::Abgelegt {
                    auswahl: id.clone(),
                    foto: kennungen.foto(&foto)?.clone(),
                    datei,
                })
            })
            .collect();
        if !ergebnis.geloescht.is_empty() {
            let fotos = ergebnis.geloescht.iter();
            meldungen.push(Meldung::ImZielGeloescht {
                auswahl: id.clone(),
                fotos: fotos.filter_map(|f| kennungen.foto(f)).cloned().collect(),
            });
        }
        for (foto, grund) in ergebnis.misslungen {
            let info = kennungen.foto(&foto).and_then(|f| z.foto(f));
            let name = info.map_or("Ein Foto", |f| f.name.as_str());
            let text = format!("{name} ließ sich nicht ablegen: {grund}");
            meldungen.extend(self.stoerung(format!("foto {}", foto.als_text()), text));
        }
        let schluessel = format!("ziel {}", id.0);
        if let Some(a) = auswahl
            && (ergebnis.fehler.is_some() || z.ziel_gestoert.contains_key(&id))
        {
            meldungen.push(Meldung::ZielGestoert {
                auswahl: id.clone(),
                ort: a.ablage.ort.clone(),
                grund: ergebnis.fehler.as_ref().map(ToString::to_string),
            });
        }
        match ergebnis.fehler {
            Some(fehler) => {
                self.gescheitert.insert(id);
                meldungen.extend(self.stoerung(schluessel, fehler.to_string()));
            }
            None => {
                self.gescheitert.remove(&id);
                self.stoerungen.remove(&schluessel);
            }
        }
        meldungen
    }

    fn stoerung(&mut self, schluessel: String, text: String) -> Vec<Meldung> {
        let bekannt = self.stoerungen.insert(schluessel, text.clone());
        if bekannt.as_ref() == Some(&text) {
            return Vec::new();
        }
        vec![Meldung::Fehler(text)]
    }

    fn vorschaubilder_begrenzen(&mut self) {
        while self.vorschaubilder.len() > VORSCHAUBILDER {
            let aeltestes = self.vorschaubilder.iter().min_by_key(|(_, g)| g.benutzt);
            let Some(id) = aeltestes.map(|(id, _)| id.clone()) else {
                break;
            };
            self.vorschaubilder.remove(&id);
        }
    }
}

impl Drop for Arbeiter {
    fn drop(&mut self) {
        self.schlange.beenden();
        self.post.beenden();
    }
}

fn masse_melden(z: &Zustand, foto: &FotoId, kopf: Kopf) -> Option<Meldung> {
    let info = z.foto(foto)?;
    let mut neu = info.clone();
    Gemerkt::from(kopf).eintragen(&mut neu);
    (neu != *info).then_some(Meldung::FotoAusgewertet(neu))
}

/// Zielordner aller Auswahlen. Fertige Bilder darin gelten nicht als Fotos.
fn ziele(z: &Zustand) -> Vec<PathBuf> {
    let orte = z.auswahlen.iter().map(|a| &a.ablage.ort);
    orte.filter(|o| !o.is_empty()).map(PathBuf::from).collect()
}

/// Datenträger oder Netzwerkfreigabe eines Pfads, damit getrennte Ziele sich nicht aufhalten.
fn ordner_wurzel(pfad: &str) -> String {
    let norm = pfad.replace('/', "\\");
    if let Some(rest) = norm.strip_prefix("\\\\") {
        let mut teile = rest.split('\\').filter(|s| !s.is_empty());
        if let (Some(rechner), Some(freigabe)) = (teile.next(), teile.next()) {
            return format!(
                "\\\\{}\\{}",
                rechner.to_lowercase(),
                freigabe.to_lowercase()
            );
        }
        return format!("\\\\{}", rest.to_lowercase());
    }
    match norm.as_bytes() {
        [b, b':', ..] if b.is_ascii_alphabetic() => format!("{}:", b.to_ascii_lowercase() as char),
        _ => "lokal".into(),
    }
}

fn ordner_meldungen(
    pfad: &std::path::Path,
    neu_fuer: Option<AuswahlId>,
    fund: io::Result<Fund>,
) -> Vec<Meldung> {
    let fund = match fund {
        Ok(fund) => fund,
        // Das Programm endet gerade.
        Err(e) if e.kind() == io::ErrorKind::Interrupted => return Vec::new(),
        Err(e) => {
            let fehlt = e.kind() == io::ErrorKind::NotFound;
            let grund = if fehlt {
                format!("Der Ordner {} ist nicht da.", pfad.display())
            } else {
                format!("{}: {e}", pfad.display())
            };
            return vec![Meldung::OrdnerNichtErreichbar {
                ordner: pfad.to_string_lossy().into_owned(),
                fehlt,
                grund,
            }];
        }
    };
    let ordner = fund.ordner.to_string_lossy().into_owned();
    let mut meldungen = vec![Meldung::OrdnerGelesen {
        ordner,
        fotos: fund.fotos,
        neu_fuer,
    }];
    meldungen.extend(verschlossen_melden(&fund.verschlossen));
    meldungen
}

/// Ließ sich der Ersatz nicht lesen, bleibt es beim alten Ordner.
fn ersatz_meldungen(
    pfad: &std::path::Path,
    auswahl: AuswahlId,
    alt: String,
    fund: io::Result<Fund>,
) -> Vec<Meldung> {
    match fund {
        Ok(fund) => {
            let mut meldungen = vec![Meldung::ErsatzGelesen {
                auswahl,
                alt,
                ordner: fund.ordner.to_string_lossy().into_owned(),
                fotos: fund.fotos,
            }];
            meldungen.extend(verschlossen_melden(&fund.verschlossen));
            meldungen
        }
        // Das Programm endet gerade.
        Err(e) if e.kind() == io::ErrorKind::Interrupted => Vec::new(),
        Err(e) => vec![Meldung::Fehler(format!("{}: {e}", pfad.display()))],
    }
}

fn verschlossen_melden(ordner: &[PathBuf]) -> Option<Meldung> {
    let text = match ordner {
        [] => return None,
        [einer] => format!("{} ließ sich nicht öffnen.", einer.display()),
        alle => format!("{} Unterordner ließen sich nicht öffnen.", alle.len()),
    };
    Some(Meldung::Fehler(text))
}
