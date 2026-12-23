//! Alles, was dauert, geschieht hier im Hintergrund: Fotos laden, Ordner lesen, speichern.
//!
//! [`Arbeiter::befehl`] ist der Weg für jede Handlung: Es ändert den Zustand, verteilt die
//! Aufträge und gibt zurück, was nur das Fenster tun kann, etwa Dialoge und Hinweise.
//! [`Arbeiter::verarbeiten`] holt fertige Ergebnisse ab, einmal je gezeichnetem Bild.

mod aehnlich;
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
use ablage::orte::{Orte, laufwerke_anpassen};
use ablage::stand::{Ablage, Takt, Was};
use ablage::suche::Fund;
use ablage::zwischen::{GRENZE, Gemerkt, Merkmal, Vorschau, Zwischen};
use bild::aufnahme::Kopf;
use bild::auswerten::Urteil;
use bild::laden::{Foto, Ladefehler};
use kern::anwenden;
use kern::auswahl::{Auswahl, AuswahlId, Entscheidung, FotoId};
use kern::befehl::{Auftrag, Befehl, Meldung};
use kern::zustand::{Ansicht, FotoInfo, Zeit, Zustand, ist_offen};

use aehnlich::Aehnlich;
use schlange::{Arbeit, Faeden, OrdnerZweck, Schlange, Stufe, kopf};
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
    Ordner {
        pfad: PathBuf,
        zweck: OrdnerZweck,
        fund: io::Result<Fund>,
    },
    LaufwerkeAngepasst {
        auswahl: AuswahlId,
        ordner: Vec<(String, String)>,
        ziel: Option<(String, String)>,
    },
    Angaben(Vec<(FotoId, Gemerkt)>),
    /// Zu allen Fotos des Ordners sind die Angaben da, dazu was zum Vergleichen schon bekannt ist.
    OrdnerBereit(String, HashMap<FotoId, Merkmal>),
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
        let ziele: Vec<PathBuf> = z
            .auswahlen
            .iter()
            .map(|a| &a.ablage.ort)
            .filter(|o| !o.is_empty())
            .map(PathBuf::from)
            .collect();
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
                        let zweck = OrdnerZweck::Lesen(None);
                        let kennung = Arbeit::Ordner {
                            pfad: pfad.clone(),
                            ziele: Vec::new(),
                            zweck: zweck.clone(),
                        }
                        .kennung();
                        if !schlange.starten(kennung.clone()) {
                            continue;
                        }
                        let fund = catch_unwind(AssertUnwindSafe(|| {
                            werkstatt.ordner_lesen(&pfad, &ziele, &mut || schlange.weiter())
                        }))
                        .unwrap_or_else(|_| {
                            Err(io::Error::other("Unerwarteter Fehler beim Lesen."))
                        });
                        schlange.fertig(&kennung);
                        bote.senden(Ergebnis::Ordner { pfad, zweck, fund });
                    }
                });
        }
        self.start_laufwerke_pruefen(z);
    }

    /// Passt geänderte Laufwerksbuchstaben (S59) im Hintergrund an, ohne Fenster oder lokale
    /// Ordner aufzuhalten.
    fn start_laufwerke_pruefen(&self, z: &Zustand) {
        let auswahlen: Vec<Auswahl> = z
            .auswahlen
            .iter()
            .filter(|a| {
                a.ordner.iter().any(|o| hat_laufwerksbuchstabe(&o.pfad))
                    || hat_laufwerksbuchstabe(&a.ablage.ort)
            })
            .cloned()
            .collect();
        if auswahlen.is_empty() {
            return;
        }
        let schlange = self.schlange.clone();
        let werkstatt = self.werkstatt.clone();
        let bote = self.bote.clone();
        let _ = std::thread::Builder::new()
            .name("start-laufwerke".into())
            .spawn(move || {
                for mut kopie in auswahlen {
                    if !schlange.weiter() {
                        break;
                    }
                    let vorher_ordner: Vec<String> =
                        kopie.ordner.iter().map(|o| o.pfad.clone()).collect();
                    let vorher_ziel = kopie.ablage.ort.clone();
                    let geaendert = catch_unwind(AssertUnwindSafe(|| {
                        laufwerke_anpassen(
                            &mut kopie,
                            |pfad| {
                                schlange.weiter() && werkstatt.ordner_da(std::path::Path::new(pfad))
                            },
                            |ziel, id| {
                                schlange.weiter()
                                    && werkstatt.ist_zielkopie(std::path::Path::new(ziel), id)
                            },
                        )
                    }))
                    .unwrap_or(false);
                    if !schlange.weiter() {
                        break;
                    }
                    if geaendert {
                        let ordner: Vec<(String, String)> = vorher_ordner
                            .into_iter()
                            .zip(kopie.ordner.into_iter().map(|o| o.pfad))
                            .filter(|(alt, neu)| alt != neu)
                            .collect();
                        let ziel = (vorher_ziel != kopie.ablage.ort)
                            .then_some((vorher_ziel, kopie.ablage.ort));
                        if !ordner.is_empty() || ziel.is_some() {
                            bote.senden(Ergebnis::LaufwerkeAngepasst {
                                auswahl: kopie.id,
                                ordner,
                                ziel,
                            });
                        }
                    }
                }
            });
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
        self.schlange.beenden();
        self.aehnlich.sichern(z, &self.zwischen);
        self.post.eilen();
        let mut rest = Vec::new();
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
                Auftrag::OrdnerLesen { pfad, neu_fuer } => {
                    let ziele = z.auswahlen.iter().map(|a| &a.ablage.ort);
                    let arbeit = Arbeit::Ordner {
                        pfad,
                        ziele: ziele.filter(|o| !o.is_empty()).map(PathBuf::from).collect(),
                        zweck: OrdnerZweck::Lesen(neu_fuer),
                    };
                    self.schlange.einreihen(Stufe::Gleich, arbeit);
                }
                Auftrag::OrdnerErsetzenLesen { pfad, auswahl, alt } => {
                    let ziele = z.auswahlen.iter().map(|a| &a.ablage.ort);
                    let arbeit = Arbeit::Ordner {
                        pfad,
                        ziele: ziele.filter(|o| !o.is_empty()).map(PathBuf::from).collect(),
                        zweck: OrdnerZweck::Ersetzen { auswahl, alt },
                    };
                    self.schlange.einreihen(Stufe::Gleich, arbeit);
                }
                Auftrag::Auswerten(ordner) => {
                    let fotos = z.bestand.get(&ordner).into_iter().flatten();
                    let fotos = fotos.map(|f| (f.id.clone(), f.pfad.clone())).collect();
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
        let mut bilder = Vec::new();
        for info in z.fotos(a) {
            if a.entscheidung(&info.id) != Some(Entscheidung::Ja) {
                continue;
            }
            let bearbeitet = a
                .fotos
                .get(&info.id)
                .is_some_and(|f| f.bearbeitung.is_some());
            if info.breite == 0 && !bearbeitet {
                // Ob Quer oder Hochkant, steht erst mit den Maßen fest.
                self.unvollstaendig.insert(id.clone());
                let arbeit = Arbeit::Masse(info.clone());
                self.schlange.einreihen(Stufe::Gleich, arbeit);
                continue;
            }
            let Some(o) = ordner.get(&info.id) else {
                continue;
            };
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
            Ergebnis::Ordner { pfad, zweck, fund } => ordner_meldungen(&pfad, zweck, fund),
            Ergebnis::LaufwerkeAngepasst {
                auswahl,
                ordner,
                ziel,
            } => vec![Meldung::LaufwerkeAngepasst {
                auswahl,
                ordner,
                ziel,
            }],
            Ergebnis::Angaben(angaben) => {
                let angaben: HashMap<_, _> = angaben.into_iter().collect();
                let mut gesehen = HashSet::new();
                let neue = z.bestand.values().flatten().filter_map(|info| {
                    let mut neu = info.clone();
                    let mut angaben = angaben.get(&info.id)?.clone();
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
            Ergebnis::OrdnerBereit(ordner, merkmale) => {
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
        let mut meldungen: Vec<_> = ergebnis
            .abgelegt
            .into_iter()
            .map(|(foto, datei)| {
                self.stoerungen.remove(&format!("foto {}", foto.als_text()));
                Meldung::Abgelegt {
                    auswahl: id.clone(),
                    foto,
                    datei,
                }
            })
            .collect();
        if !ergebnis.geloescht.is_empty() {
            meldungen.push(Meldung::ImZielGeloescht {
                auswahl: id.clone(),
                fotos: ergebnis.geloescht,
            });
        }
        for (foto, grund) in ergebnis.misslungen {
            let name = z.foto(&foto).map_or("Ein Foto", |f| f.name.as_str());
            let text = format!("{name} ließ sich nicht ablegen: {grund}");
            meldungen.extend(self.stoerung(format!("foto {}", foto.als_text()), text));
        }
        let schluessel = format!("ziel {}", id.0);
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

/// Hat der Pfad einen Windows-Laufwerksbuchstaben wie `E:\Fotos`?
fn hat_laufwerksbuchstabe(pfad: &str) -> bool {
    matches!(pfad.as_bytes(), [b, b':', b'\\' | b'/', _, ..] if b.is_ascii_alphabetic())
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
    zweck: OrdnerZweck,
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
            return match zweck {
                OrdnerZweck::Lesen(_) => vec![Meldung::OrdnerNichtErreichbar {
                    ordner: pfad.to_string_lossy().into_owned(),
                    fehlt,
                    grund,
                }],
                OrdnerZweck::Ersetzen { .. } => vec![Meldung::Fehler(grund)],
            };
        }
    };
    let ordner = fund.ordner.to_string_lossy().into_owned();
    let mut meldungen = vec![match zweck {
        OrdnerZweck::Lesen(neu_fuer) => Meldung::OrdnerGelesen {
            ordner,
            fotos: fund.fotos,
            neu_fuer,
        },
        OrdnerZweck::Ersetzen { auswahl, alt } => Meldung::OrdnerFuerErsatzGelesen {
            auswahl,
            alt,
            ordner,
            fotos: fund.fotos,
        },
    }];
    if let Some(erster) = fund.verschlossen.first() {
        let text = match fund.verschlossen.len() {
            1 => format!("{} ließ sich nicht öffnen.", erster.display()),
            n => format!("{n} Unterordner ließen sich nicht öffnen."),
        };
        meldungen.push(Meldung::Fehler(text));
    }
    meldungen
}
