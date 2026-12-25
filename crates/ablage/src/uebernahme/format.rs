//! So speichert der Bilderrahmen-Swiper 3. Namen und Vorgaben wie in seinem Quelltext
//! (`app/mod.rs`, `session.rs`, `folders.rs`, `imaging/mod.rs`, `daterange.rs`).

use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

/// Maße und Größe der fertigen Bilder.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Format {
    /// „1280x800“, leer ohne Vorgabe
    pub frame: String,
    pub ratio_quer: String,
    pub ratio_hoch: String,
    /// 0 heißt unbegrenzt
    pub max_mb: f32,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Profil {
    pub name: String,
    pub target: PathBuf,
    #[serde(flatten)]
    pub format: Format,
    /// 0 heißt kein Ziel
    pub goal: u32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct Text {
    pub enabled: bool,
    pub date_fmt: usize,
    pub place: bool,
    pub note: bool,
    /// `pos`, `size` und `style` gelten nur, solange `look` fehlt.
    pub pos: usize,
    pub size: usize,
    pub style: usize,
    pub look: Option<Value>,
}

impl Default for Text {
    fn default() -> Self {
        Self {
            enabled: false,
            date_fmt: 0,
            place: true,
            note: true,
            pos: 0,
            size: 0,
            style: 0,
            look: None,
        }
    }
}

/// Jahr und Monat, beide Enden gehören dazu.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct Zeitspanne {
    pub from: (i32, u32),
    pub to: (i32, u32),
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Angaben {
    #[serde(flatten)]
    pub format: Format,
    pub text: Text,
    pub date_filter: Option<Zeitspanne>,
    pub target: Option<PathBuf>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Sitzung {
    pub id: u64,
    /// leer: heißt wie seine Ordner
    pub name: String,
    pub folders: Vec<PathBuf>,
    pub image: Option<PathBuf>,
    /// Sekunden seit 1970
    pub updated: i64,
    pub settings: Angaben,
}

impl Sitzung {
    pub fn titel(&self) -> String {
        if !self.name.is_empty() {
            return self.name.clone();
        }
        match self.folders.as_slice() {
            [] => "Auswahl".into(),
            [einer] => ordnername(einer),
            [erster, rest @ ..] => format!("{} + {} weitere", ordnername(erster), rest.len()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct Fuellung {
    /// 0 unscharfes Foto, 1 Fotofarbe, 2 Schwarz, 3 Weiß
    pub kind: u8,
    pub blur: u8,
}

impl Default for Fuellung {
    fn default() -> Self {
        Self { kind: 0, blur: 40 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Licht {
    pub auto: bool,
    pub bright: i8,
    pub contrast: i8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Ausrichtung {
    Quer,
    Hochkant,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct Bearbeitet {
    /// Vierteldrehungen nach rechts
    pub rot: u8,
    /// `None`: wie das gedrehte Foto
    pub orient: Option<Ausrichtung>,
    /// Mitte des Ausschnitts im gedrehten Foto, bei `fill` Mitte des Fotos im Bild
    pub cx: f32,
    pub cy: f32,
    pub zoom: f32,
    /// ganzes Foto mit Rand
    pub fill: bool,
    pub bg: Option<Fuellung>,
    /// Grad nach rechts
    pub angle: f32,
    pub tone: Licht,
}

impl Default for Bearbeitet {
    fn default() -> Self {
        Self {
            rot: 0,
            orient: None,
            cx: 0.5,
            cy: 0.5,
            zoom: 1.0,
            fill: false,
            bg: None,
            angle: 0.0,
            tone: Licht::default(),
        }
    }
}

/// Entscheidung zu einem Foto.
#[derive(Clone, Debug, Deserialize)]
pub struct Eintrag {
    /// „keep“ oder „skip“
    pub d: String,
    #[serde(default)]
    pub out: Option<PathBuf>,
    /// Erst beim Übersetzen gelesen. Ist nur sie kaputt, zählt die Entscheidung trotzdem.
    #[serde(default)]
    pub edit: Option<Value>,
    /// Der zweite Durchgang steht noch aus.
    #[serde(default)]
    pub grob: bool,
}

pub fn ordnername(pfad: &Path) -> String {
    let name = pfad.file_name().unwrap_or(pfad.as_os_str());
    name.to_string_lossy().into_owned()
}
