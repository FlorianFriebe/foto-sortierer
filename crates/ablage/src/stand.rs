//! Auswahlen laden und sichern, dazu die Kopie im Zielordner.

pub mod datei;

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use kern::auswahl::{Auswahl, AuswahlId, FASSUNG, FotoId, Mehr};
use kern::einstellungen::Einstellungen;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::einstellungen;
use crate::orte::{Orte, laufwerke_anpassen};
use datei::{Fehler, Gelesen};

/// Alles, was beim Start gelesen wird.
#[derive(Debug, Default)]
pub struct Geladen {
    pub einstellungen: Einstellungen,
    /// zuletzt benutzte zuerst
    pub auswahlen: Vec<Auswahl>,
    /// Was dabei schiefging, in Worten für den Menschen
    pub meldungen: Vec<String>,
    /// Gerettete Auswahlen, die sich noch nicht wieder sichern ließen
    pub ungesichert: Vec<AuswahlId>,
}

/// Inhalt von `.foto-sortierer.json` im Zielordner. Mehrere Auswahlen können denselben nutzen.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Zielstand {
    version: u32,
    #[serde(default)]
    auswahlen: BTreeMap<AuswahlId, Value>,
    /// Was das Programm hier selbst abgelegt hat, nach Pfad vom Zielordner aus
    #[serde(default)]
    pub dateien: BTreeMap<String, Geschrieben>,
    #[serde(flatten)]
    mehr: Mehr,
}

/// Größe und Änderungszeit, daran ist eine Datei wiederzuerkennen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Abdruck {
    pub groesse: u64,
    /// Sekunden seit 1970
    pub geaendert: i64,
}

/// Eine selbst geschriebene Datei.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Geschrieben {
    pub auswahl: AuswahlId,
    pub foto: FotoId,
    /// Woraus das Bild entstand. Leer, wenn das nicht mehr bekannt ist.
    pub rezept: String,
    pub abdruck: Abdruck,
    /// Platz in der Reihenfolge, wenn der Name eine Nummer enthält
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nummer: Option<u32>,
    /// Hier lag die Datei zuletzt. Steht nur da, solange das Verschieben nicht bestätigt ist.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub von: Option<String>,
    /// Die eigene Datei, die dabei ersetzt wird
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ersetzt: Option<Abdruck>,
    /// Seit wann die Datei im Papierkorb liegt, Sekunden seit 1970
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entfernt: Option<i64>,
    #[serde(flatten)]
    pub mehr: Mehr,
}

impl Default for Zielstand {
    fn default() -> Self {
        Self {
            version: FASSUNG,
            auswahlen: BTreeMap::new(),
            dateien: BTreeMap::new(),
            mehr: Mehr::new(),
        }
    }
}

/// So lange darf der Start insgesamt auf Netzwerkordner warten, wenn der eigene Stand gut ist.
const NETZ_FRIST: Duration = Duration::from_millis(750);

/// Kopien in den Zielordnern, jede höchstens einmal gelesen.
#[derive(Default)]
struct Kopien {
    gelesen: BTreeMap<PathBuf, Option<Zielstand>>,
    /// Netzwerkordner, die nicht rechtzeitig antworteten
    langsam: BTreeSet<PathBuf>,
    bis: Option<Instant>,
}

impl Kopien {
    /// Neuester Stand einer Auswahl aus mehreren Zielordnern. `noetig`: Es gibt keinen anderen,
    /// dann lohnt sich auch langes Warten.
    fn neueste(&mut self, ziele: &[&str], id: &AuswahlId, noetig: bool) -> Option<Auswahl> {
        let mut neueste: Option<Auswahl> = None;
        for ziel in ziele {
            if let Some(a) = self.auswahl(ziel, id, noetig)
                && neueste.as_ref().is_none_or(|n| a.neuer_als(n))
            {
                neueste = Some(a);
            }
        }
        neueste
    }

    fn auswahl(&mut self, ziel: &str, id: &AuswahlId, noetig: bool) -> Option<Auswahl> {
        if ziel.is_empty() {
            return None;
        }
        let ziel = PathBuf::from(ziel);
        if !self.gelesen.contains_key(&ziel) {
            let stand = if noetig || !ist_netz(&ziel) {
                datei::ansehen(&Orte::kopie(&ziel))
            } else {
                self.mit_frist(&ziel)?
            };
            self.gelesen.insert(ziel.clone(), stand);
        }
        let wert = self.gelesen.get(&ziel)?.as_ref()?.auswahlen.get(id)?;
        serde_json::from_value(wert.clone()).ok()
    }

    /// Ein ausgeschaltetes Netzlaufwerk antwortet erst nach vielen Sekunden. So lange soll niemand
    /// auf das Fenster warten. Den Stand dort schützt später [`Ablage::kopie_sichern`].
    fn mit_frist(&mut self, ziel: &Path) -> Option<Option<Zielstand>> {
        if self.langsam.contains(ziel) {
            return None;
        }
        let bis = *self.bis.get_or_insert_with(|| Instant::now() + NETZ_FRIST);
        let (sender, empfaenger) = channel();
        let pfad = Orte::kopie(ziel);
        let faden = std::thread::Builder::new().name("kopie-lesen".into());
        let gestartet = faden.spawn(move || {
            // Wartet niemand mehr, ist es zu spät dafür.
            let _ = sender.send(datei::ansehen(&pfad));
        });
        let rest = bis.saturating_duration_since(Instant::now());
        let gelesen = gestartet
            .ok()
            .and_then(|_| empfaenger.recv_timeout(rest).ok());
        if gelesen.is_none() {
            self.langsam.insert(ziel.to_owned());
        }
        gelesen
    }
}

fn ist_netz(pfad: &Path) -> bool {
    let text = pfad.to_string_lossy();
    text.starts_with("\\\\") || text.starts_with("//")
}

/// Im Zielordner liegt ein Stand, von dem der eigene nichts weiß. Ersetzt wird er erst, wenn
/// geklärt ist, welcher gilt.
#[derive(Debug, PartialEq)]
pub enum Fremd {
    /// Der eigene steckt ganz in ihm.
    Neuer(Box<Auswahl>),
    /// Beide haben etwas, was dem anderen fehlt.
    Anders(Box<Auswahl>),
    /// Der Eintrag war nicht zu lesen. Er liegt jetzt hier und ist schon ersetzt.
    Unlesbar(PathBuf),
}

/// Zugriff auf die gesicherten Dateien.
#[derive(Debug)]
pub struct Ablage {
    orte: Orte,
    /// Dateien, die sich nicht lesen ließen, aber noch daliegen. Sie werden nie überschrieben.
    unangetastet: BTreeSet<PathBuf>,
}

impl Ablage {
    /// Liest alles ein. Was unlesbar ist, wird gemeldet, der Rest steht trotzdem bereit.
    pub fn laden(orte: Orte) -> (Self, Geladen) {
        let mut ablage = Self {
            orte,
            unangetastet: BTreeSet::new(),
        };
        let mut geladen = Geladen::default();
        match einstellungen::laden(&ablage.orte) {
            Ok(Gelesen::Nichts) => {}
            Ok(Gelesen::Da(e)) => geladen.einstellungen = e,
            Ok(Gelesen::Vorige(e)) => {
                geladen.einstellungen = e;
                geladen
                    .meldungen
                    .push("Die Einstellungen waren beschädigt, es gilt die vorige Fassung.".into());
            }
            Ok(Gelesen::Verloren) => geladen
                .meldungen
                .push("Die Einstellungen waren beschädigt, es gelten wieder die Vorgaben.".into()),
            Err(e) => {
                let pfad = ablage.orte.einstellungen();
                ablage.nicht_anfassen(pfad, &e, &mut geladen.meldungen);
            }
        }
        let mut kopien = Kopien::default();
        for id in ablage.vorhandene(&mut geladen.meldungen) {
            ablage.auswahl_laden(id, &mut geladen, &mut kopien);
        }
        geladen
            .auswahlen
            .sort_by_key(|a| std::cmp::Reverse(a.geaendert));
        (ablage, geladen)
    }

    fn nicht_anfassen(&mut self, pfad: PathBuf, fehler: &Fehler, meldungen: &mut Vec<String>) {
        meldungen.push(fehler.to_string());
        self.unangetastet.insert(pfad);
    }

    /// Kennungen aller gesicherten Auswahlen, auch wenn nur noch eine Nebenfassung oder eine
    /// unlesbare Datei daliegt. Was entfernt wurde, bleibt entfernt.
    fn vorhandene(&self, meldungen: &mut Vec<String>) -> BTreeSet<AuswahlId> {
        let ordner = self.orte.auswahlen();
        let eintraege = match fs::read_dir(&ordner) {
            Ok(eintraege) => eintraege,
            Err(e) => {
                if e.kind() != io::ErrorKind::NotFound {
                    meldungen.push(Fehler::Datei(ordner, e).to_string());
                }
                return BTreeSet::new();
            }
        };
        eintraege
            .flatten()
            .filter_map(|eintrag| {
                let pfad = eintrag.path();
                if pfad.extension() != Some(OsStr::new("json")) {
                    return None;
                }
                let name = pfad.file_stem()?.to_str()?;
                let (id, zusatz) = name.split_once('.').unwrap_or((name, ""));
                let id = AuswahlId(id.into());
                match zusatz {
                    "" | "vorher" | "neu" => Some(id),
                    // Vielleicht ist der Zielordner mit der Kopie jetzt wieder da.
                    z if z.starts_with("unlesbar-") => {
                        self.aus_abgelegt(&id).is_none().then_some(id)
                    }
                    _ => None,
                }
            })
            .collect()
    }

    fn auswahl_laden(&mut self, id: AuswahlId, geladen: &mut Geladen, kopien: &mut Kopien) {
        let pfad = self.orte.auswahl(&id);
        let gelesen = match datei::lesen::<Auswahl>(&pfad) {
            Ok(gelesen) => gelesen,
            Err(e) => return self.nicht_anfassen(pfad, &e, &mut geladen.meldungen),
        };
        let verloren = gelesen == Gelesen::Verloren;
        let (lokal, heil, grund) = match gelesen {
            Gelesen::Nichts => (None, false, "unvollständig"),
            Gelesen::Da(a) => (Some(a), true, ""),
            Gelesen::Vorige(a) => (Some(a), false, "beschädigt"),
            Gelesen::Verloren => (None, false, "beschädigt"),
        };
        let lokal = lokal.map(|a| herrichten(a, &id));
        let mut ziele = vec![geladen.einstellungen.zielordner.as_str()];
        if let Some(a) = &lokal
            && a.ablage.ort != ziele[0]
        {
            ziele.push(&a.ablage.ort);
        }
        let kopie = kopien
            .neueste(&ziele, &id, !heil)
            .map(|a| (a, "der Kopie im Zielordner"));
        // Neben einem guten Stand zählt der Papierkorb nicht, dort liegt nur Entferntes.
        let abgelegt = (!heil).then(|| self.aus_abgelegt(&id)).flatten();
        let sicherung = match (kopie, abgelegt.map(|a| (a, "dem Papierkorb"))) {
            (Some(k), Some(a)) if a.0.neuer_als(&k.0) => Some(a),
            (Some(k), _) => Some(k),
            (None, a) => a,
        };
        // Hat jeder etwas Eigenes, gilt der von hier. Den anderen hebt später `aufheben` auf.
        let sicherung = sicherung.filter(|(s, _)| {
            let nur_dort_mehr = |a: &Auswahl| s.enthaelt(a) && !a.enthaelt(s);
            lokal.as_ref().is_none_or(nur_dort_mehr)
        });
        let (auswahl, meldung) = match (lokal, sicherung) {
            (Some(a), None) if heil => return geladen.auswahlen.push(a),
            (Some(a), Some((neuer, _))) if heil => {
                let text = format!(
                    "Im Zielordner lag ein neuerer Stand von „{}“, mit dem geht es weiter.",
                    neuer.name
                );
                let rest = match self.aufheben(&a) {
                    Ok(ort) => format!("Der ältere liegt als Sicherung in {}.", ort.display()),
                    Err(e) => format!("Der ältere ließ sich nicht als Sicherung ablegen: {e}"),
                };
                (neuer, format!("{text} {rest}"))
            }
            (_, Some((a, woher))) => {
                let text = format!(
                    "Der Stand von „{}“ war {grund} und kommt jetzt aus {woher}.",
                    a.name
                );
                (a, text)
            }
            (Some(a), None) => {
                let text = format!(
                    "Der Stand von „{}“ war beschädigt, es geht mit der vorigen Fassung weiter.",
                    a.name
                );
                (a, text)
            }
            (None, None) => {
                if verloren {
                    geladen.meldungen.push(format!(
                        "Der Stand einer Auswahl war nicht mehr lesbar. Er liegt noch in {}.",
                        self.orte.auswahlen().display()
                    ));
                }
                return;
            }
        };
        geladen.meldungen.push(meldung);
        let auswahl = herrichten(auswahl, &id);
        // Sofort, denn beim nächsten Start ist der Zielordner vielleicht nicht da.
        if self.auswahl_sichern(&auswahl).is_err() {
            geladen.ungesichert.push(id);
        }
        geladen.auswahlen.push(auswahl);
    }

    /// Legt einen Stand neben die gesicherte Auswahl. Dort liest ihn niemand von selbst.
    pub fn aufheben(&self, auswahl: &Auswahl) -> Result<PathBuf, Fehler> {
        let pfad = self.orte.auswahl(&auswahl.id);
        let inhalt = serde_json::to_vec(auswahl).map_err(io::Error::from);
        inhalt
            .and_then(|inhalt| datei::daneben(&pfad, "sicherung", &inhalt))
            .map_err(|e| Fehler::Datei(pfad, e))
    }

    /// Abgelegter Stand aus dem eigenen Papierkorb, nur lesend.
    fn aus_abgelegt(&self, id: &AuswahlId) -> Option<Auswahl> {
        for zusatz in [None, Some("neu"), Some("vorher")] {
            let name = match zusatz {
                None => format!("{}.json", id.0),
                Some(z) => format!("{}.{z}.json", id.0),
            };
            let Ok(inhalt) = fs::read(self.orte.abgelegt().join(name)) else {
                continue;
            };
            let Ok(wert) = serde_json::from_slice::<Value>(&inhalt) else {
                continue;
            };
            if wert["version"]
                .as_u64()
                .is_some_and(|v| v > u64::from(FASSUNG))
            {
                continue;
            }
            if let Ok(a) = serde_json::from_value::<Auswahl>(wert) {
                return Some(a);
            }
        }
        None
    }

    pub fn einstellungen_sichern(&self, einstellungen: &Einstellungen) -> io::Result<()> {
        if self.unangetastet.contains(&self.orte.einstellungen()) {
            return Ok(());
        }
        einstellungen::sichern(&self.orte, einstellungen)
    }

    pub fn auswahl_sichern(&self, auswahl: &Auswahl) -> io::Result<()> {
        let pfad = self.orte.auswahl(&auswahl.id);
        if self.unangetastet.contains(&pfad) {
            return Ok(());
        }
        datei::schreiben(&pfad, &serde_json::to_vec(auswahl)?)
    }

    /// Legt eine Kopie in den Zielordner. Gibt es den gerade nicht, passiert nichts.
    ///
    /// Liegt dort ein fremder Stand, etwa weil der Zielordner beim Start noch fehlte, bleibt er.
    pub fn kopie_sichern(&self, auswahl: &Auswahl) -> Result<Option<Fremd>, Fehler> {
        let ziel = Path::new(&auswahl.ablage.ort);
        if auswahl.ablage.ort.is_empty() || !ziel.is_dir() {
            return Ok(None);
        }
        let pfad = Orte::kopie(ziel);
        let mut stand = match datei::lesen::<Zielstand>(&pfad)? {
            Gelesen::Da(stand) | Gelesen::Vorige(stand) => stand,
            Gelesen::Nichts | Gelesen::Verloren => Zielstand::default(),
        };
        let mut unlesbar = None;
        if let Some(wert) = stand.auswahlen.get(&auswahl.id) {
            match serde_json::from_value(wert.clone()) {
                Ok(dort) => {
                    if let Some(fremd) = vergleichen(auswahl, dort) {
                        return Ok(Some(fremd));
                    }
                }
                Err(_) => {
                    let ort = self.orte.auswahl(&auswahl.id);
                    let gesichert = datei::daneben(&ort, "sicherung", wert.to_string().as_bytes());
                    let gesichert = gesichert.map_err(|e| Fehler::Datei(ort, e))?;
                    unlesbar = Some(Fremd::Unlesbar(gesichert));
                }
            }
        }
        let mut schreiben = || {
            let wert = serde_json::to_value(auswahl)?;
            stand.auswahlen.insert(auswahl.id.clone(), wert);
            datei::schreiben(&pfad, &serde_json::to_vec(&stand)?)
        };
        schreiben().map_err(|e| Fehler::Datei(pfad.clone(), e))?;
        Ok(unlesbar)
    }

    /// Liegt im Zielordner ein fremder Stand dieser Auswahl? Ohne etwas zu ändern.
    pub fn fremder_stand(&self, auswahl: &Auswahl) -> Result<Option<Fremd>, Fehler> {
        let pfad = Orte::kopie(Path::new(&auswahl.ablage.ort));
        match fs::read(&pfad) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(Fehler::Datei(pfad, e)),
            _ => {}
        }
        let dort = datei::ansehen::<Zielstand>(&pfad)
            .and_then(|mut stand| stand.auswahlen.remove(&auswahl.id))
            .and_then(|wert| serde_json::from_value(wert).ok());
        Ok(dort.and_then(|dort| vergleichen(auswahl, dort)))
    }

    /// Nimmt eine Auswahl aus der Liste. Ihr Stand kommt in den eigenen Papierkorb.
    pub fn auswahl_ablegen(&self, id: &AuswahlId) -> io::Result<()> {
        datei::verschieben(&self.orte.auswahl(id), &self.orte.abgelegt())
    }
}

fn vergleichen(hier: &Auswahl, dort: Auswahl) -> Option<Fremd> {
    if hier.enthaelt(&dort) {
        return None;
    }
    let mut dort = herrichten(dort, &hier.id);
    dort.herkunft_festhalten();
    // Hier wurde er gefunden, egal wie der Ordner auf dem anderen Rechner heißt.
    dort.ablage.ort.clone_from(&hier.ablage.ort);
    let dort = Box::new(dort);
    Some(if dort.enthaelt(hier) {
        Fremd::Neuer(dort)
    } else {
        Fremd::Anders(dort)
    })
}

/// Gleicht eine gelesene Auswahl an den Rechner an, wie er jetzt ist.
fn herrichten(mut auswahl: Auswahl, id: &AuswahlId) -> Auswahl {
    // der Dateiname gilt, auch bei einer von Hand kopierten Datei
    auswahl.id = id.clone();
    auswahl.begrenzen();
    laufwerke_anpassen(
        &mut auswahl,
        |ordner| Path::new(ordner).is_dir(),
        |ziel, id| {
            datei::ansehen::<Zielstand>(&Orte::kopie(Path::new(ziel)))
                .is_some_and(|stand| stand.auswahlen.contains_key(id))
        },
    );
    auswahl
}

/// Selbst geschriebene Dateien in einem Ordner, kleingeschrieben. Leer, wenn er kein Ziel ist.
pub(crate) fn eigene_dateien(ordner: &Path) -> BTreeSet<String> {
    datei::ansehen::<Zielstand>(&Orte::kopie(ordner))
        .into_iter()
        .flat_map(|s| s.dateien.into_keys())
        .map(|pfad| pfad.to_lowercase())
        .collect()
}

/// Was gesichert werden kann.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Was {
    Einstellungen,
    Auswahl(AuswahlId),
}

/// So oft wird höchstens gesichert.
const ABSTAND_MS: u64 = 2000;

/// Sammelt Änderungen, damit jede Datei höchstens alle zwei Sekunden geschrieben wird.
#[derive(Clone, Debug, Default)]
pub struct Takt {
    offen: BTreeSet<Was>,
    zuletzt: BTreeMap<Was, u64>,
}

impl Takt {
    /// Es gibt etwas zu sichern. Gilt auch, wenn das Schreiben misslang.
    pub fn geaendert(&mut self, was: Was) {
        self.offen.insert(was);
    }

    /// Nichts mehr sichern, etwa weil die Auswahl entfernt ist.
    pub fn vergessen(&mut self, was: &Was) {
        self.offen.remove(was);
        self.zuletzt.remove(was);
    }

    fn ab(&self, was: &Was) -> u64 {
        self.zuletzt.get(was).map_or(0, |ms| ms + ABSTAND_MS)
    }

    /// Was jetzt zu schreiben ist.
    pub fn faellig(&mut self, jetzt: u64) -> Vec<Was> {
        let faellig: Vec<_> = self
            .offen
            .iter()
            .filter(|was| self.ab(was) <= jetzt)
            .cloned()
            .collect();
        self.geschrieben(faellig, jetzt)
    }

    /// Alles sofort, bei Pause und Ende.
    pub fn alles(&mut self, jetzt: u64) -> Vec<Was> {
        let alles = self.offen.iter().cloned().collect();
        self.geschrieben(alles, jetzt)
    }

    fn geschrieben(&mut self, liste: Vec<Was>, jetzt: u64) -> Vec<Was> {
        for was in &liste {
            self.offen.remove(was);
            self.zuletzt.insert(was.clone(), jetzt);
        }
        liste
    }

    /// Wann das nächste Mal etwas fällig ist.
    pub fn wecken(&self) -> Option<u64> {
        self.offen.iter().map(|was| self.ab(was)).min()
    }
}
