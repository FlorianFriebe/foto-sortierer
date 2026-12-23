//! Zwischenspeicher: Vorschaubilder und Angaben zu Fotos, damit der nächste Start schnell ist.
//!
//! Der Ordner darf jederzeit gelöscht werden. Schlüssel ist die [`FotoId`] aus Pfad, Größe und
//! Zeit: Ein geändertes Foto hat einen anderen und bekommt ein neues Vorschaubild.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use bild::aufnahme::{Aufnahme, Kopf};
use bild::laden::{Bedarf, Fremdleser, Ladefehler, laden};
use chrono::NaiveDateTime;
use image::RgbImage;
use jpeg_encoder::{ColorType, Encoder};
use kern::auswahl::{FotoId, Mehr};
use kern::zustand::FotoInfo;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::orte::Orte;
use crate::stand::datei;

/// Längere Seite der Vorschaubilder.
pub const SEITE: u32 = 360;
/// So groß darf der Zwischenspeicher werden.
pub const GRENZE: u64 = 200 * 1024 * 1024;

/// Breite, Höhe und die Punkte als Rot, Grün, Blau.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vorschau {
    pub breite: u32,
    pub hoehe: u32,
    pub rgb: Vec<u8>,
}

/// Angaben zu einem Foto, die beim nächsten Start nicht noch einmal ermittelt werden.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gemerkt {
    pub zeit: NaiveDateTime,
    pub aufnahme_bekannt: bool,
    /// 0 solange unbekannt
    pub breite: u32,
    pub hoehe: u32,
    /// [`FotoInfo::geaendert`] beim Ermitteln. Frühere Fassungen haben das nicht gemerkt.
    #[serde(default)]
    pub geaendert: Option<i64>,
    #[serde(flatten)]
    pub mehr: Mehr,
}

impl From<Kopf> for Gemerkt {
    fn from(kopf: Kopf) -> Self {
        let Aufnahme { zeit, aus_foto } = kopf.aufnahme;
        let (breite, hoehe) = kopf.groesse.unwrap_or_default();
        Self {
            zeit,
            aufnahme_bekannt: aus_foto,
            breite,
            hoehe,
            geaendert: None,
            mehr: Mehr::new(),
        }
    }
}

impl Gemerkt {
    /// Gelten die Angaben noch, oder hat sich die Datei inzwischen geändert? Die Kennung allein
    /// genügt nicht, sie kennt nur ganze Sekunden.
    pub fn gilt_fuer(&self, geaendert: i64) -> bool {
        self.geaendert == Some(geaendert)
    }

    pub fn eintragen(&self, info: &mut FotoInfo) {
        info.zeit = self.zeit;
        info.aufnahme_bekannt = self.aufnahme_bekannt;
        info.breite = self.breite;
        info.hoehe = self.hoehe;
    }
}

/// Gemerkte Angaben aller Fotos eines Ordners.
pub type Angaben = HashMap<FotoId, Gemerkt>;

/// Was ähnliche Fotos zusammenführt und vergleicht. `None`, solange es unbekannt ist.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Merkmal {
    /// siehe `bild::fingerabdruck`
    pub abdruck: Option<u64>,
    /// siehe `bild::auswerten::schaerfe`, nur für ähnliche Fotos ermittelt
    pub schaerfe: Option<f32>,
}

/// Kann von mehreren Arbeitern gleichzeitig benutzt werden.
#[derive(Debug)]
pub struct Zwischen {
    ordner: PathBuf,
    grenze: u64,
    /// geschätzte Größe des Ordners
    belegt: AtomicU64,
    aufraeumen: Mutex<()>,
}

impl Zwischen {
    pub fn neu(orte: &Orte, grenze: u64) -> Self {
        let zwischen = Self {
            ordner: orte.zwischen(),
            grenze,
            belegt: AtomicU64::new(0),
            aufraeumen: Mutex::new(()),
        };
        zwischen.aufraeumen();
        zwischen
    }

    fn ort(&self, schluessel: &str, endung: &str) -> PathBuf {
        self.ordner
            .join(format!("{:032x}.{endung}", kurzwert(schluessel)))
    }

    /// Vorschaubild aus dem Zwischenspeicher oder neu gerechnet, dazu die Maße des Fotos,
    /// wenn es dafür gelesen wurde.
    pub fn vorschau(
        &self,
        foto: &FotoInfo,
        fremd: Fremdleser,
    ) -> Result<(Vorschau, Option<Kopf>), Ladefehler> {
        let ort = self.ort(foto.id.als_text(), "vorschau");
        if ort.is_file() {
            // Ein beschädigtes Vorschaubild wird einfach ersetzt.
            if let Ok(da) = laden(&ort, Bedarf::Voll, fremd) {
                return Ok((von_bild(da.bild), None));
            }
        }
        let gelesen = laden(&foto.pfad, Bedarf::Hoechstens(SEITE), fremd)?;
        let kopf = Kopf {
            aufnahme: gelesen.aufnahme,
            groesse: Some(gelesen.groesse),
        };
        let vorschau = von_bild(gelesen.bild);
        // Ist der Datenträger voll, gibt es das Bild trotzdem, nur beim nächsten Mal neu.
        if let Some(jpeg) = als_jpeg(&vorschau) {
            let _ = self.schreiben(&ort, &jpeg);
        }
        Ok((vorschau, Some(kopf)))
    }

    /// Angaben zu den Fotos eines Ordners. Was fehlt oder unlesbar ist, wird neu ermittelt.
    pub fn angaben(&self, ordner: &Path) -> Angaben {
        self.lesen(ordner, "daten")
    }

    pub fn angaben_sichern(&self, ordner: &Path, angaben: &Angaben) -> io::Result<()> {
        let ort = self.ort(&ordner_schluessel(ordner), "daten");
        self.schreiben(&ort, &serde_json::to_vec(angaben)?)
    }

    /// Merkmale der Fotos eines Ordners, soweit sie schon ermittelt sind.
    pub fn merkmale(&self, ordner: &Path) -> HashMap<FotoId, Merkmal> {
        self.lesen(ordner, "merkmale")
    }

    pub fn merkmale_sichern(
        &self,
        ordner: &Path,
        merkmale: &HashMap<FotoId, Merkmal>,
    ) -> io::Result<()> {
        let ort = self.ort(&ordner_schluessel(ordner), "merkmale");
        self.schreiben(&ort, &serde_json::to_vec(merkmale)?)
    }

    fn lesen<T: DeserializeOwned + Default>(&self, ordner: &Path, endung: &str) -> T {
        fs::read(self.ort(&ordner_schluessel(ordner), endung))
            .ok()
            .and_then(|inhalt| serde_json::from_slice(&inhalt).ok())
            .unwrap_or_default()
    }

    fn schreiben(&self, ort: &Path, inhalt: &[u8]) -> io::Result<()> {
        datei::ersetzen(ort, inhalt)?;
        let neu = inhalt.len() as u64;
        if self.belegt.fetch_add(neu, Ordering::Relaxed) + neu > self.grenze {
            self.aufraeumen();
        }
        Ok(())
    }

    /// Entfernt das Älteste, bis ein Zehntel Platz ist.
    fn aufraeumen(&self) {
        // Räumt schon ein anderer Arbeiter auf, reicht das.
        let Ok(_allein) = self.aufraeumen.try_lock() else {
            return;
        };
        let mut dateien: Vec<(SystemTime, u64, PathBuf)> = fs::read_dir(&self.ordner)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let daten = e.metadata().ok().filter(fs::Metadata::is_file)?;
                Some((daten.modified().ok()?, daten.len(), e.path()))
            })
            .collect();
        let mut belegt: u64 = dateien.iter().map(|d| d.1).sum();
        if belegt > self.grenze {
            dateien.sort_unstable();
            for (_, groesse, pfad) in dateien {
                if belegt <= self.grenze / 10 * 9 {
                    break;
                }
                if datei::zwischen_entfernen(&self.ordner, &pfad).is_ok() {
                    belegt -= groesse;
                }
            }
        }
        self.belegt.store(belegt, Ordering::Relaxed);
    }
}

fn ordner_schluessel(ordner: &Path) -> String {
    FotoId::neu(&ordner.to_string_lossy(), 0, 0)
        .als_text()
        .to_owned()
}

fn von_bild(bild: RgbImage) -> Vorschau {
    Vorschau {
        breite: bild.width(),
        hoehe: bild.height(),
        rgb: bild.into_raw(),
    }
}

fn als_jpeg(bild: &Vorschau) -> Option<Vec<u8>> {
    let mut jpeg = Vec::new();
    let (breite, hoehe) = (bild.breite.try_into().ok()?, bild.hoehe.try_into().ok()?);
    Encoder::new(&mut jpeg, 85)
        .encode(&bild.rgb, breite, hoehe, ColorType::Rgb)
        .ok()?;
    Some(jpeg)
}

/// FNV-1a mit 128 Bit. Bleibt über Programmfassungen gleich, anders als die Kurzwerte von Rust.
fn kurzwert(text: &str) -> u128 {
    text.bytes()
        .fold(0x6c62_272e_07bb_0142_62b8_2175_6295_c58d, |wert, b| {
            (wert ^ u128::from(b)).wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b)
        })
}
