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
use ablage::stand::{Ablage, Takt, Was, datei};
use ablage::suche::Fund;
use ablage::zwischen::{GRENZE, Gemerkt, Merkmal, Vorschau, Zwischen};
use bild::aufnahme::Kopf;
use bild::auswerten::Urteil;
use bild::laden::{Foto, Ladefehler};
use kern::anwenden;
use kern::auswahl::{Auswahl, AuswahlId, Baustein, Entscheidung, FotoId, Rahmen};
use kern::befehl::{Auftrag, Befehl, Meldung};
use kern::kontrolle::Gesicht;
use kern::umzug::Zielkennungen;
use kern::zustand::{Ansicht, FotoInfo, Vorschlag, Zeit, Zustand, ist_offen};

use aehnlich::Aehnlich;
use lesen::Neueste;
use schlange::{Arbeit, Faeden, Schlange, Stufe, kopf};
pub use schreiber::Exportlauf;
use schreiber::{Abgleich, Post, Schreiber};
use werkstatt::Werkstatt;

/// Längere Seite eines Fotos auf dem Schirm.
pub const SEITE: u32 = 2048;
/// So viele Fotos liegen im Voraus bereit.
const VORAUS: usize = 5;
/// So viele Vorschaubilder bleiben im Speicher, zusammen etwa 80 MB.
const VORSCHAUBILDER: usize = 300;
/// Misslingt das Sichern beim Schließen, kommt so bald der nächste Versuch.
const VERSUCH_ABSTAND: Duration = Duration::from_millis(50);
/// Kurz vor Ablauf der Frist beim Beenden hört das Speichern von Bildern auf.
const RESERVE: Duration = Duration::from_millis(1500);

/// Was ein Arbeiter zurückgibt.
enum Ergebnis {
    Gezeigt {
        foto: FotoId,
        bild: Result<Foto, Ladefehler>,
        vorschlag: Option<Berechnet>,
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
    Gesichter(FotoId, Vec<Gesicht>),
    Vorschaubild {
        foto: FotoId,
        bild: Result<Vorschau, Ladefehler>,
        kopf: Option<Kopf>,
    },
    /// `kopf` fehlt, wenn sich das Foto nicht laden ließ.
    Masse {
        foto: FotoId,
        kopf: Option<Kopf>,
        vorschlag: Option<Berechnet>,
    },
    /// Das Foto ließ sich nicht laden, und seine Maße waren beim Beginn auch sonst nicht bekannt.
    OhneMasse(FotoId, Ladefehler),
    Gesichert(Was, io::Result<()>),
    /// Kopie des Stands im Zielordner
    Kopie(AuswahlId, Result<(), datei::Fehler>),
    /// Im Zielordner liegt ein fremder Stand, siehe [`Meldung::StandImZiel`]. Dort hat sich noch
    /// nichts geändert.
    Fremd {
        stand: Box<Auswahl>,
        sicherung: PathBuf,
        abweichend: bool,
    },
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

/// Wofür ein Ausschnitt vorgeschlagen werden soll.
#[derive(Clone, Debug)]
struct Vorgabe {
    rahmen: Rahmen,
    /// Gesichter schützen (N19)
    gesichter: bool,
}

impl Vorgabe {
    /// `None` ohne schlauen Ausschnitt oder wenn schon einer berechnet ist.
    fn fehlt(z: &Zustand, info: &FotoInfo, rahmen: &Rahmen) -> Option<Self> {
        let b = &z.einstellungen.bedienung;
        (b.schlauer_ausschnitt && info.mitte(rahmen).is_none()).then(|| Self {
            rahmen: rahmen.clone(),
            gesichter: b.gesichter_schuetzen,
        })
    }

    fn mit(&self, mitte: [f32; 2]) -> Berechnet {
        Berechnet {
            vorschlag: Vorschlag::neu(&self.rahmen, mitte),
            gesichter: self.gesichter,
        }
    }
}

struct Berechnet {
    vorschlag: Vorschlag,
    gesichter: bool,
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
    /// Gesichter in behaltenen Fotos, `None`: wird noch gesucht
    gesichter: HashMap<FotoId, Option<Vec<Gesicht>>>,
    zwischen: Arc<Zwischen>,
    /// Fertig ausgewertete Ordner mit den Fotos, deren Angaben sich lesen ließen
    ausgewertet: HashMap<String, HashSet<FotoId>>,
    neueste: Neueste,
    /// Auswahlen mit einem Ja, für das noch die Maße des Fotos fehlen
    unvollstaendig: BTreeSet<AuswahlId>,
    /// Behaltene Fotos, die sich zuletzt nicht laden ließen und deren Maße fehlen. Für ihr Bild
    /// werden sie erst wieder gelesen, wenn ihr Ordner neu ausgewertet ist.
    unlesbar: HashSet<FotoId>,
    /// Auswahlen, deren Zielordner zuletzt nicht erreichbar war
    gescheitert: BTreeSet<AuswahlId>,
    /// Gemeldete Störungen. Jede erscheint einmal, bis sie behoben ist.
    stoerungen: BTreeMap<String, String>,
    /// Kopien, die misslangen, solange der Abgleich noch läuft. Er nennt die Ursache genauer.
    kopie_gescheitert: BTreeMap<AuswahlId, String>,
}

/// Was sich beim Schließen nicht sichern ließ.
#[derive(Default)]
struct Versuche {
    wieder_ab: BTreeMap<Was, Instant>,
    /// Letzter Grund, bis es klappt
    gruende: BTreeMap<Was, String>,
}

impl Versuche {
    /// Merkt sich ein Misslingen und gibt alles andere zurück.
    fn aufnehmen(&mut self, ergebnis: Ergebnis) -> Option<Ergebnis> {
        match ergebnis {
            Ergebnis::Gesichert(was, Err(e)) => {
                let wann = Instant::now() + VERSUCH_ABSTAND;
                self.gruende.insert(was.clone(), nicht_gesichert(&e));
                self.wieder_ab.insert(was, wann);
                None
            }
            Ergebnis::Gesichert(was, Ok(())) => {
                self.wieder_ab.remove(&was);
                self.gruende.remove(&was);
                Some(Ergebnis::Gesichert(was, Ok(())))
            }
            anderes => Some(anderes),
        }
    }

    /// Was jetzt noch einmal versucht wird.
    fn faellig(&mut self, takt: &mut Takt) {
        let jetzt = Instant::now();
        self.wieder_ab.retain(|was, ab| {
            let wartet = *ab > jetzt;
            if !wartet {
                takt.geaendert(was.clone());
            }
            wartet
        });
    }
}

fn nicht_gesichert(fehler: &io::Error) -> String {
    format!("Der Stand lässt sich nicht sichern: {fehler}")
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
        Self::mit_faeden(anzahl, orte, ablage, werkstatt, wecken)
    }

    fn mit_faeden(
        anzahl: usize,
        orte: &Orte,
        ablage: Ablage,
        werkstatt: impl Werkstatt,
        wecken: impl Fn() + Send + Sync + 'static,
    ) -> io::Result<Self> {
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
            gesichter: HashMap::new(),
            zwischen,
            ausgewertet: HashMap::new(),
            neueste: Neueste::default(),
            unvollstaendig: BTreeSet::new(),
            unlesbar: HashSet::new(),
            gescheitert: BTreeSet::new(),
            stoerungen: BTreeMap::new(),
            kopie_gescheitert: BTreeMap::new(),
        })
    }

    /// Auswahlen, die beim Laden gerettet wurden und noch nicht wieder gesichert sind.
    pub fn nachsichern(&mut self, auswahlen: Vec<AuswahlId>) {
        for id in auswahlen {
            self.takt.geaendert(Was::Auswahl(id));
        }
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

    /// Gesichter für die letzte Kontrolle (N13). `None`: noch nicht gesucht.
    pub fn gesichter(&self, foto: &FotoId) -> Option<&[Gesicht]> {
        self.gesichter.get(foto)?.as_deref()
    }

    pub fn gesichter_gefragt(&self, foto: &FotoId) -> bool {
        self.gesichter.contains_key(foto)
    }

    /// Sucht nebenbei nach Gesichtern, in jedem Foto nur einmal.
    pub fn gesichter_suchen<'a>(&mut self, fotos: impl IntoIterator<Item = &'a FotoInfo>) {
        let mut arbeiten = Vec::new();
        for info in fotos {
            if !self.gesichter_gefragt(&info.id) {
                self.gesichter.insert(info.id.clone(), None);
                arbeiten.push(Arbeit::Gesichter(info.clone()));
            }
        }
        if !arbeiten.is_empty() {
            self.schlange.merkmale(arbeiten, true);
        }
    }

    /// Entstehen im Zielordner dieser Auswahl noch Bilder? Was davon fertig ist, steht erst nach dem
    /// nächsten [`Self::verarbeiten`] im Stand.
    pub fn gleicht_ab(&self, id: &AuswahlId) -> bool {
        self.post.gleicht_ab(id)
    }

    /// Hält den Zielordner fest, solange daraus kopiert wird. Siehe [`Exportlauf`].
    pub fn export_beginnen(&self, id: &AuswahlId) -> Option<Exportlauf> {
        self.post.export_beginnen(id)
    }

    /// Hört nach dem Bild auf, das gerade kopiert wird.
    pub fn export_abbrechen(&self) {
        self.post.export_abbrechen();
    }

    /// Hat das Ablegen fertiger Bilder zuletzt nicht geklappt?
    pub fn gestoert(&self) -> bool {
        !self.gescheitert.is_empty()
    }

    /// „Noch einmal“ nach einer Störung im Zielordner.
    pub fn noch_einmal(&mut self, z: &Zustand) {
        self.stoerungen.clear();
        self.unlesbar.clear();
        for id in std::mem::take(&mut self.gescheitert) {
            self.abgleichen(z, &id, false);
        }
    }

    /// Sichert Stand und Einstellungen, bevor das Fenster zugeht, und wartet höchstens bis zur
    /// Frist darauf. Bilder und Kopien halten hier nichts auf. `Err` sagt, warum es nicht ging, dann
    /// läuft alles weiter wie vorher und wird später noch einmal versucht.
    pub fn stand_sichern(
        &mut self,
        z: &mut Zustand,
        uhr: impl Fn() -> Zeit,
        frist: Duration,
    ) -> (Vec<Auftrag>, Result<(), String>) {
        let beginn = Instant::now();
        let mut rest = self.entwurf_sichern(z, &uhr);
        let mut versuche = Versuche::default();
        loop {
            self.versuchen(z, &uhr, &mut versuche, &mut rest);
            // Erst fragen, dann nachsehen: Ein Ergebnis kommt, bevor die Post wieder leer ist.
            if self.post.stand_leer() && versuche.wieder_ab.is_empty() {
                match self.ergebnisse.try_recv() {
                    Ok(ergebnis) => self.spaet(z, ergebnis, uhr(), &mut versuche, &mut rest),
                    Err(_) => return (rest, Ok(())),
                }
            } else if beginn.elapsed() >= frist {
                break;
            } else {
                self.warten(z, &uhr, beginn, frist, &mut versuche, &mut rest);
            }
        }
        for was in versuche.wieder_ab.into_keys() {
            self.takt.geaendert(was);
        }
        let grund = versuche.gruende.into_values().next();
        let grund = grund.unwrap_or_else(|| "Der Datenträger antwortet nicht.".into());
        (rest, Err(grund))
    }

    /// Sichert alles und legt fertige Bilder noch ab, solange die Frist reicht. Was dann fehlt,
    /// holt der nächste Start nach. Ein Export bringt nur das Bild in Arbeit zu Ende. Scheiterndes
    /// Sichern wird bis zum Fristende wiederholt und gemeldet, damit kein Stand still verloren geht.
    pub fn beenden(
        mut self,
        z: &mut Zustand,
        uhr: impl Fn() -> Zeit,
        frist: Duration,
    ) -> Vec<Auftrag> {
        let beginn = Instant::now();
        let mut rest = self.entwurf_sichern(z, &uhr);
        // Auch wer das Fenster mitten im Aussuchen schließt, verlässt es. Danach folgen die Nummern
        // der Aufnahmezeit.
        if z.ansicht == Ansicht::Aussuchen
            && let Some(a) = z.aktiv()
            && a.ablage.name.teile.contains(&Baustein::Nummer)
        {
            let id = a.id.clone();
            self.abgleichen(z, &id, true);
        }
        // Ein Ja, das noch auf Maße oder Ausschnitt wartet, kommt danach zur Post. Sein Abgleich
        // braucht dort nur das Bild abzuwarten, das der Export gerade kopiert, und der Export wartet
        // auf keinen Abgleich. So hält keiner den anderen auf.
        self.schlange.schliessen();
        self.post.export_abbrechen();
        self.post.eilen();
        let mut versuche = Versuche::default();
        let mut knapp = false;
        loop {
            self.versuchen(z, &uhr, &mut versuche, &mut rest);
            if !versuche.gruende.is_empty() {
                self.post.kopie_zuerst();
            }
            // Erst fragen, dann nachsehen, wie in [`Self::stand_sichern`]. Ein frühes Ja wartet noch
            // auf Maße oder Ausschnitt, sein Bild kommt erst danach zur Post.
            let gerechnet = knapp || !self.schlange.fertige_warten();
            if gerechnet && self.post.leer() && versuche.wieder_ab.is_empty() {
                match self.ergebnisse.try_recv() {
                    Ok(ergebnis) => self.spaet(z, ergebnis, uhr(), &mut versuche, &mut rest),
                    Err(_) => break,
                }
            }
            let vergangen = beginn.elapsed();
            if vergangen >= frist {
                break;
            }
            if vergangen + RESERVE.min(frist / 2) >= frist {
                knapp = true;
                self.schlange.beenden();
                self.post.abbrechen();
            }
            self.warten(z, &uhr, beginn, frist, &mut versuche, &mut rest);
        }
        // Erst jetzt, denn eben kamen vielleicht noch fertige Messungen an.
        self.aehnlich.vormerken(z);
        self.merkmale_sichern(frist.saturating_sub(beginn.elapsed()));
        let gescheitert = std::mem::take(&mut self.kopie_gescheitert);
        for text in versuche
            .gruende
            .into_values()
            .chain(gescheitert.into_values())
        {
            let auftrag = Auftrag::Hinweis(kern::befehl::Hinweis::Fehler(text));
            if !rest.contains(&auftrag) {
                rest.push(auftrag);
            }
        }
        rest
    }

    /// Eine vorbereitete Auswahl bleibt, genau wie beim Klick aufs Haus.
    fn entwurf_sichern(&mut self, z: &mut Zustand, uhr: &impl Fn() -> Zeit) -> Vec<Auftrag> {
        if z.entwurf.is_none() {
            return Vec::new();
        }
        self.befehl(z, Befehl::Startseite, uhr())
    }

    /// Gibt alles zum Schreiben, was offen ist oder misslang.
    fn versuchen(
        &mut self,
        z: &mut Zustand,
        uhr: &impl Fn() -> Zeit,
        versuche: &mut Versuche,
        rest: &mut Vec<Auftrag>,
    ) {
        while let Ok(ergebnis) = self.ergebnisse.try_recv() {
            self.spaet(z, ergebnis, uhr(), versuche, rest);
        }
        versuche.faellig(&mut self.takt);
        let alles = self.takt.alles(uhr().ms);
        self.schreiben(z, alles);
    }

    /// Wartet kurz auf das nächste Ergebnis.
    fn warten(
        &mut self,
        z: &mut Zustand,
        uhr: &impl Fn() -> Zeit,
        beginn: Instant,
        frist: Duration,
        versuche: &mut Versuche,
        rest: &mut Vec<Auftrag>,
    ) {
        let dauer = Duration::from_millis(20).min(frist.saturating_sub(beginn.elapsed()));
        if let Ok(ergebnis) = self.ergebnisse.recv_timeout(dauer) {
            self.spaet(z, ergebnis, uhr(), versuche, rest);
        }
    }

    /// Gemessenes über Fotos erspart beim nächsten Start nur Zeit. Darauf wartet niemand länger als
    /// bis zur Frist, auch wenn der Datenträger gerade hängt.
    fn merkmale_sichern(&self, frist: Duration) {
        let sicherung = self.aehnlich.sicherung.clone();
        let zwischen = self.zwischen.clone();
        let (sender, fertig) = channel();
        let faden = std::thread::Builder::new().name("merkmale".into());
        let gestartet = faden.spawn(move || {
            sicherung.schreiben(&zwischen);
            // Wartet niemand mehr, ist das Programm schon am Ende.
            let _ = sender.send(());
        });
        if gestartet.is_ok() {
            let _ = fertig.recv_timeout(frist);
        }
    }

    fn spaet(
        &mut self,
        z: &mut Zustand,
        ergebnis: Ergebnis,
        jetzt: Zeit,
        versuche: &mut Versuche,
        rest: &mut Vec<Auftrag>,
    ) {
        if let Some(ergebnis) = versuche.aufnehmen(ergebnis) {
            rest.extend(self.einarbeiten(z, ergebnis, jetzt));
        }
    }

    fn einarbeiten(&mut self, z: &mut Zustand, ergebnis: Ergebnis, jetzt: Zeit) -> Vec<Auftrag> {
        if let Ergebnis::OhneMasse(foto, grund) = ergebnis {
            return self.ohne_masse(z, &foto, &grund, jetzt);
        }
        // Mit den Maßen dieses Fotos lässt sich vielleicht ablegen, was bisher warten musste.
        let vermessen = match &ergebnis {
            Ergebnis::Gezeigt {
                foto, bild: Ok(_), ..
            }
            | Ergebnis::Masse { foto, .. } => Some(foto.clone()),
            _ => None,
        };
        let mut rest = Vec::new();
        for meldung in self.aufnehmen(z, ergebnis) {
            let auftraege = anwenden(z, Befehl::Gemeldet(meldung), jetzt);
            rest.extend(self.verteilen(z, auftraege, jetzt.ms));
        }
        if let Some(foto) = vermessen {
            self.unlesbar.remove(&foto);
            // Beim Laden galt vielleicht noch ein anderer Rahmen.
            if self.fotos.contains_key(&foto)
                && let Some(arbeit) = self.zu_laden(z, &foto)
            {
                self.schlange.einreihen(Stufe::Gleich, arbeit);
            }
            self.wartende_abgleichen(z, &foto);
        }
        rest
    }

    /// Gleicht ab, was auf dieses Foto gewartet hat.
    fn wartende_abgleichen(&mut self, z: &Zustand, foto: &FotoId) {
        for id in self.unvollstaendig.clone() {
            let wartet = |a: &Auswahl| a.id == id && a.entscheidung(foto) == Some(Entscheidung::Ja);
            if z.auswahlen.iter().any(wartet) {
                self.abgleichen(z, &id, false);
            }
        }
    }

    /// Kamen die Maße an, während das Foto vergeblich geladen wurde, geht es mit ihnen weiter. Ein
    /// neuer Auftrag dafür wurde verworfen, solange dieser noch lief.
    fn ohne_masse(
        &mut self,
        z: &mut Zustand,
        foto: &FotoId,
        grund: &Ladefehler,
        jetzt: Zeit,
    ) -> Vec<Auftrag> {
        let Some(info) = z.foto(foto) else {
            return Vec::new();
        };
        let name = info.name.clone();
        // Dasselbe Foto kann in mehreren Ordnern liegen, von denen erst einer ausgewertet ist.
        let mut kopien = z.bestand.values().flatten().filter(|f| f.id == *foto);
        let bekannt = kopien.all(|f| f.breite > 0);
        // Ohne neue Angaben nur einmal, dann zählt niemand mehr auf dieses Foto.
        if self.unlesbar.insert(foto.clone()) || bekannt {
            self.wartende_abgleichen(z, foto);
        }
        let ausgewertet = z.bestand.iter().any(|(ordner, fotos)| {
            self.ausgewertet.contains_key(ordner) && fotos.iter().any(|f| f.id == *foto)
        });
        let gewollt = z
            .auswahlen
            .iter()
            .any(|a| !a.ablage.ort.is_empty() && a.entscheidung(foto) == Some(Entscheidung::Ja));
        if !gewollt {
            // Kommt das Ja wieder, soll auch die Meldung kommen.
            self.unlesbar.remove(foto);
        }
        if bekannt || !ausgewertet || !gewollt {
            return Vec::new();
        }
        // Mehr ist über dieses Foto nicht zu erfahren, sein Bild fehlt.
        let mut rest = Vec::new();
        for meldung in self.nicht_abgelegt(foto, &name, &grund.to_string()) {
            let auftraege = anwenden(z, Befehl::Gemeldet(meldung), jetzt);
            rest.extend(self.verteilen(z, auftraege, jetzt.ms));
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
                Ansicht::Ansehen if z.ansehen.diashow => z.ansehen.reihe.clone(),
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
        let arbeiten = wunsch.iter().filter_map(|f| self.zu_laden(z, f)).collect();
        self.schlange.zeigen(arbeiten);
        self.wunsch = wunsch;
    }

    /// Was für ein Foto noch fehlt: es selbst oder der Vorschlag für den Rahmen der offenen Auswahl.
    fn zu_laden(&self, z: &Zustand, foto: &FotoId) -> Option<Arbeit> {
        let info = z.foto(foto)?;
        let fuer = z.aktiv().and_then(|a| Vorgabe::fehlt(z, info, &a.rahmen));
        let fehlt = match self.fotos.get(foto) {
            Some(bild) => bild.is_ok() && fuer.is_some(),
            None => true,
        };
        fehlt.then(|| Arbeit::Zeigen {
            info: info.clone(),
            fuer,
        })
    }

    fn abgleichen(&mut self, z: &Zustand, id: &AuswahlId, neu_zaehlen: bool) {
        let Some(a) = z.auswahlen.iter().find(|a| a.id == *id) else {
            return;
        };
        if a.ablage.ort.is_empty() {
            return;
        }
        // Liegt ein Foto in zwei gewählten Ordnern, kommen seine Angaben wie bei `Zustand::fotos` aus
        // dem ersten. Nur dessen Auswertung sagt, ob sie vollständig sind.
        let mut ordner: HashMap<_, (&str, _)> = HashMap::new();
        for o in a.ordner.iter().filter(|o| o.gewaehlt) {
            for f in z.bestand.get(&o.pfad).into_iter().flatten() {
                ordner.entry(&f.id).or_insert((&o.pfad, o)).1 = o;
            }
        }
        self.unvollstaendig.remove(id);
        let mut warten = false;
        let mut bilder = Vec::new();
        for info in z.fotos(a) {
            if a.entscheidung(&info.id) != Some(Entscheidung::Ja) {
                continue;
            }
            let Some((erster, o)) = ordner.get(&info.id) else {
                continue;
            };
            let bearbeitet = a
                .fotos
                .get(&info.id)
                .is_some_and(|f| f.zugeschnitten_als().is_some());
            let ausgewertet = self.ausgewertet.get(*erster);
            if info.breite == 0 && bearbeitet && ausgewertet.is_none() {
                // Die Aufnahmezeit kommt noch, erst mit ihr steht der Name fest. Danach geht es
                // von selbst weiter. Ein Bild, das schon im Zielordner liegt, bleibt solange so.
                self.unvollstaendig.insert(id.clone());
                warten = true;
                continue;
            }
            let angaben = ausgewertet.is_some_and(|fotos| fotos.contains(&info.id));
            let fuer = Vorgabe::fehlt(z, info, &a.rahmen).filter(|_| !bearbeitet);
            if fuer.is_some() || info.breite == 0 && !(bearbeitet && angaben) {
                // Ob Quer oder Hochkant, steht erst mit den Maßen fest. Ließen sich die Angaben
                // nicht lesen, fehlt auch die Aufnahmezeit für den Namen. Und nach einem frühen Ja
                // entsteht das Bild erst mit dem Vorschlag für diesen Rahmen, sonst zweimal.
                self.unvollstaendig.insert(id.clone());
                if info.breite == 0 && self.unlesbar.contains(&info.id) {
                    // Sonst läse jeder Abgleich, also jedes weitere Ja, die Datei noch einmal.
                    continue;
                }
                // Durchgezählt wird erst mit diesem Bild, sonst käme es ans Ende.
                warten = true;
                let arbeit = Arbeit::Masse {
                    info: info.clone(),
                    fuer,
                };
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
            raus: z.ausgeschlossen(a),
            neu_zaehlen,
            spaeter_zaehlen: warten,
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
                let kopf = bild.as_ref().ok().map(kopf);
                let meldungen = masse_melden(z, &foto, kopf, vorschlag);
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
            Ergebnis::Gesichter(foto, gesichter) => {
                self.gesichter.insert(foto, Some(gesichter));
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
                // Vielleicht ist der Datenträger wieder da. Wenn nicht, ist es jetzt zu melden.
                for info in z.bestand.get(&ordner).into_iter().flatten() {
                    self.unlesbar.remove(&info.id);
                }
                self.aehnlich
                    .ordner_bereit(z, &ordner, merkmale, &self.schlange);
                // Holt nach, was ein früheres Ende offen ließ, und sieht, was gelöscht wurde.
                let betroffen: Vec<_> = z
                    .auswahlen
                    .iter()
                    .filter(|a| a.ordner.iter().any(|o| o.pfad == ordner))
                    .filter(|a| {
                        let mut staende = a.fotos.values();
                        staende
                            .any(|f| f.datei.is_some() || f.entscheidung == Some(Entscheidung::Ja))
                    })
                    .map(|a| (a.id.clone(), self.nachzuholen(z, a)))
                    .collect();
                for (id, neu_zaehlen) in betroffen {
                    self.abgleichen(z, &id, neu_zaehlen);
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
                masse_melden(z, &foto, kopf, None)
            }
            Ergebnis::Masse {
                foto,
                kopf,
                vorschlag,
            } => masse_melden(z, &foto, kopf, vorschlag),
            // Behandelt schon `einarbeiten`.
            Ergebnis::OhneMasse(..) => Vec::new(),
            Ergebnis::Gesichert(was, ergebnis) => {
                let schluessel = format!("sichern {was:?}");
                match ergebnis {
                    Ok(()) => {
                        self.stoerungen.remove(&schluessel);
                        Vec::new()
                    }
                    Err(e) => {
                        self.takt.geaendert(was);
                        self.stoerung(schluessel, nicht_gesichert(&e))
                    }
                }
            }
            Ergebnis::Kopie(id, ergebnis) => self.kopie_fertig(z, id, ergebnis),
            Ergebnis::Fremd {
                stand,
                sicherung,
                abweichend,
            } => vec![Meldung::StandImZiel {
                stand,
                sicherung,
                abweichend,
            }],
            Ergebnis::Abgeglichen(id, ergebnis) => self.abgeglichen(z, id, ergebnis),
            Ergebnis::Fehler(text) => vec![Meldung::Fehler(text)],
        }
    }

    /// Fehlt noch ein Bild, weil das Programm vorher endete? Dann fehlt auch das Durchzählen vom
    /// Verlassen. Es wartet, bis alle Ordner ausgewertet sind.
    fn nachzuholen(&self, z: &Zustand, a: &Auswahl) -> bool {
        let offen = z.ansicht == Ansicht::Aussuchen && z.aktiv().is_some_and(|b| b.id == a.id);
        let mut ordner = a.ordner.iter().filter(|o| o.gewaehlt);
        let mut fotos = a.fotos.values();
        !offen
            && ordner.all(|o| self.ausgewertet.contains_key(&o.pfad))
            && fotos.any(|f| f.entscheidung == Some(Entscheidung::Ja) && f.datei.is_none())
    }

    fn kopie_fertig(
        &mut self,
        z: &Zustand,
        id: AuswahlId,
        ergebnis: Result<(), datei::Fehler>,
    ) -> Vec<Meldung> {
        let name = z.auswahlen.iter().find(|a| a.id == id);
        let name = name.map_or("", |a| a.name.as_str());
        match ergebnis {
            Ok(()) => {
                self.kopie_gescheitert.remove(&id);
                self.stoerungen.remove(&format!("kopie {}", id.0));
                Vec::new()
            }
            Err(e) => {
                let text = format!("Die Kopie von „{name}“ lässt sich nicht sichern: {e}");
                self.kopie_gescheitert.insert(id.clone(), text);
                if self.post.gleicht_ab(&id) {
                    return Vec::new();
                }
                self.kopie_melden(&id)
            }
        }
    }

    /// Sagt, dass eine Kopie misslang, wenn das nicht schon der Abgleich getan hat.
    fn kopie_melden(&mut self, id: &AuswahlId) -> Vec<Meldung> {
        let Some(text) = self.kopie_gescheitert.remove(id) else {
            return Vec::new();
        };
        if self.gescheitert.contains(id) {
            return Vec::new();
        }
        self.stoerung(format!("kopie {}", id.0), text)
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
            meldungen.extend(self.nicht_abgelegt(&foto, name, &grund));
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
                self.kopie_gescheitert.remove(&id);
                self.gescheitert.insert(id);
                meldungen.extend(self.stoerung(schluessel, fehler.to_string()));
            }
            None => {
                self.gescheitert.remove(&id);
                self.stoerungen.remove(&schluessel);
                meldungen.extend(self.kopie_melden(&id));
            }
        }
        meldungen
    }

    fn nicht_abgelegt(&mut self, foto: &FotoId, name: &str, grund: &str) -> Vec<Meldung> {
        let text = format!("{name} ließ sich nicht ablegen: {grund}");
        self.stoerung(format!("foto {}", foto.als_text()), text)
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

fn masse_melden(
    z: &Zustand,
    foto: &FotoId,
    kopf: Option<Kopf>,
    vorschlag: Option<Berechnet>,
) -> Vec<Meldung> {
    let Some(info) = z.foto(foto) else {
        return Vec::new();
    };
    let mut neu = info.clone();
    if let Some(kopf) = kopf {
        Gemerkt::from(kopf).eintragen(&mut neu);
    }
    // Vielleicht wurde inzwischen etwas anderes eingestellt. Dann kommt ein neuer
    let b = &z.einstellungen.bedienung;
    let vorschlag = vorschlag
        .filter(|v| b.schlauer_ausschnitt && v.gesichter == b.gesichter_schuetzen)
        .map(|v| v.vorschlag);
    match (&mut neu.vorschlag, vorschlag) {
        (Some(da), Some(dazu)) => da.dazu(dazu),
        (leer @ None, dazu) => *leer = dazu,
        (Some(_), None) => {}
    }
    if neu == *info {
        return Vec::new();
    }
    vec![Meldung::FotoAusgewertet(neu)]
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
