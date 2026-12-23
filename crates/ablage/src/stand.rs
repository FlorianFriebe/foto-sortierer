//! Auswahlen laden und sichern, dazu die Kopie im Zielordner.

pub mod datei;

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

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
        for id in ablage.vorhandene(&mut geladen.meldungen) {
            ablage.auswahl_laden(id, &mut geladen);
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

    /// Kennungen aller gesicherten Auswahlen, auch wenn nur noch eine Nebenfassung daliegt.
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
                let id = name
                    .strip_suffix(".vorher")
                    .or_else(|| name.strip_suffix(".neu"))
                    .unwrap_or(name);
                (!id.contains('.')).then(|| AuswahlId(id.into()))
            })
            .collect()
    }

    fn auswahl_laden(&mut self, id: AuswahlId, geladen: &mut Geladen) {
        let pfad = self.orte.auswahl(&id);
        let gelesen = match datei::lesen::<Auswahl>(&pfad) {
            Ok(gelesen) => gelesen,
            Err(e) => return self.nicht_anfassen(pfad, &e, &mut geladen.meldungen),
        };
        let ziel = Path::new(&geladen.einstellungen.zielordner);
        let mut auswahl = match gelesen {
            Gelesen::Nichts => {
                let Some((a, woher)) = self.aus_sicherung(ziel, &id) else {
                    return;
                };
                geladen.meldungen.push(format!(
                    "Der Stand von „{}“ war unvollständig und kommt jetzt aus {woher}.",
                    a.name
                ));
                a
            }
            Gelesen::Da(a) => a,
            Gelesen::Vorige(a) => {
                if let Some((neuer, woher)) = self
                    .aus_sicherung(ziel, &id)
                    .filter(|(s, _)| s.geaendert > a.geaendert)
                {
                    geladen.meldungen.push(format!(
                        "Der Stand von „{}“ war beschädigt und kommt jetzt aus {woher}.",
                        neuer.name
                    ));
                    neuer
                } else {
                    geladen.meldungen.push(format!(
                        "Der Stand von „{}“ war beschädigt, es geht mit der vorigen Fassung weiter.",
                        a.name
                    ));
                    a
                }
            }
            Gelesen::Verloren => {
                let Some((a, woher)) = self.aus_sicherung(ziel, &id) else {
                    geladen.meldungen.push(format!(
                        "Der Stand einer Auswahl war nicht mehr lesbar. Er liegt noch in {}.",
                        self.orte.auswahlen().display()
                    ));
                    return;
                };
                geladen.meldungen.push(format!(
                    "Der Stand von „{}“ war beschädigt und kommt jetzt aus {woher}.",
                    a.name
                ));
                a
            }
        };
        // der Dateiname gilt, auch bei einer von Hand kopierten Datei
        auswahl.id = id;
        auswahl.begrenzen();
        laufwerke_anpassen(
            &mut auswahl,
            |ordner| Path::new(ordner).is_dir(),
            |ziel, id| aus_kopie(Path::new(ziel), id).is_some(),
        );
        geladen.auswahlen.push(auswahl);
    }

    /// Vergleicht Kopie im Zielordner und eigenen Papierkorb und nimmt den Stand mit neuerem
    /// `geaendert`.
    fn aus_sicherung(&self, ziel: &Path, id: &AuswahlId) -> Option<(Auswahl, &'static str)> {
        let kopie = aus_kopie(ziel, id);
        let abgelegt = self.aus_abgelegt(id);
        match (kopie, abgelegt) {
            (Some(k), Some(a)) if a.geaendert > k.geaendert => Some((a, "dem Papierkorb")),
            (Some(k), _) => Some((k, "der Kopie im Zielordner")),
            (None, Some(a)) => Some((a, "dem Papierkorb")),
            (None, None) => None,
        }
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
    pub fn kopie_sichern(&self, auswahl: &Auswahl) -> Result<(), Fehler> {
        let ziel = Path::new(&auswahl.ablage.ort);
        if auswahl.ablage.ort.is_empty() || !ziel.is_dir() {
            return Ok(());
        }
        let pfad = Orte::kopie(ziel);
        let mut stand = match datei::lesen::<Zielstand>(&pfad)? {
            Gelesen::Da(stand) | Gelesen::Vorige(stand) => stand,
            Gelesen::Nichts | Gelesen::Verloren => Zielstand::default(),
        };
        let mut schreiben = || {
            let wert = serde_json::to_value(auswahl)?;
            stand.auswahlen.insert(auswahl.id.clone(), wert);
            datei::schreiben(&pfad, &serde_json::to_vec(&stand)?)
        };
        schreiben().map_err(|e| Fehler::Datei(pfad.clone(), e))
    }

    /// Nimmt eine Auswahl aus der Liste. Ihr Stand kommt in den eigenen Papierkorb.
    pub fn auswahl_ablegen(&self, id: &AuswahlId) -> io::Result<()> {
        datei::verschieben(&self.orte.auswahl(id), &self.orte.abgelegt())
    }
}

/// Stand einer Auswahl aus der Kopie im Zielordner.
fn aus_kopie(ziel: &Path, id: &AuswahlId) -> Option<Auswahl> {
    if ziel.as_os_str().is_empty() {
        return None;
    }
    let inhalt = fs::read(Orte::kopie(ziel)).ok()?;
    let mut stand: Zielstand = serde_json::from_slice(&inhalt).ok()?;
    serde_json::from_value(stand.auswahlen.remove(id)?).ok()
}

/// Selbst geschriebene Dateien in einem Ordner, kleingeschrieben. Leer, wenn er kein Ziel ist.
pub(crate) fn eigene_dateien(ordner: &Path) -> BTreeSet<String> {
    let stand = fs::read(Orte::kopie(ordner))
        .ok()
        .and_then(|inhalt| serde_json::from_slice::<Zielstand>(&inhalt).ok());
    stand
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
