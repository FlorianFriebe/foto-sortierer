//! Der Bilderrahmen-Swiper 3.21.0, wie er nach einer Weile aussieht, mit künstlichen Fotos.
//!
//! Die Dateien daneben schrieb ein kleines Programm mit den Typen aus dem Quelltext von 3.21.0
//! (f754f94) und denselben Fassungen von `ron` und `serde_json`, so wie sein Speichern es tut.
//! Darin liegt alles in `Q:\E45`, hier kommt der Ordner des Tests hinein.
#![allow(clippy::unwrap_used)]
#![allow(clippy::disallowed_methods)] // schreibt nur in einen Ordner, der danach verschwindet
#![allow(dead_code, reason = "nicht jede Prüfung braucht alles")]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use ablage::uebernahme::Quelle;

const APP: &str = include_str!("app.ron");
const WOHNZIMMER: &str = include_str!("wohnzimmer.json");
const OMA: &str = include_str!("oma.json");

pub const FORTSCHRITT: &str = ".bilderrahmen_status.json";
/// Ordner, Name, Breite und Höhe. `IMG_31` und `IMG_32` liegen auf einem Stick, der nicht steckt.
pub const FOTOS: [(&str, &str, (u32, u32)); 12] = [
    ("Meer", "IMG_01.jpg", (600, 400)),
    ("Meer", "IMG_02.jpg", (400, 600)),
    ("Meer", "IMG_03.jpg", (600, 400)),
    ("Meer", "IMG_04.jpg", (600, 400)),
    ("Meer", "IMG_05.jpg", (600, 400)),
    ("Meer", "IMG_06.jpg", (600, 400)),
    ("Berge", "IMG_11.jpg", (600, 400)),
    ("Berge", "IMG_12.jpg", (600, 400)),
    ("Berge", "IMG_13.jpg", (600, 400)),
    ("Oma", "IMG_21.jpg", (600, 400)),
    ("Oma", "IMG_22.jpg", (600, 400)),
    ("Oma", "IMG_23.jpg", (600, 400)),
];
/// Fertige Bilder. `0003_IMG_04.jpg` hat jemand im Zielordner gelöscht.
const FERTIG: [&str; 6] = [
    "Rahmen Wohnzimmer/Quer/0001_IMG_01.jpg",
    "Rahmen Wohnzimmer/Hochkant/0002_IMG_02.jpg",
    "Rahmen Wohnzimmer/Quer/0004_IMG_11.jpg",
    "Rahmen Wohnzimmer/Quer/0005_IMG_12.jpg",
    "Rahmen Wohnzimmer/Quer/0006_IMG_31.jpg",
    "Rahmen Oma/Quer/0001_IMG_21.jpg",
];

fn schreiben(pfad: &Path, inhalt: impl AsRef<[u8]>) {
    fs::create_dir_all(pfad.parent().unwrap()).unwrap();
    fs::write(pfad, inhalt).unwrap();
}

/// Schreibt ein Bild dieser Größe in den Ordner.
pub type FotoSchreiben<'a> = &'a dyn Fn(&Path, &str, (u32, u32));

/// Legt alles an.
pub fn anlegen(wurzel: &Path, foto: FotoSchreiben<'_>) {
    let ort = wurzel.to_string_lossy().into_owned();
    // In JSON steht jeder Schrägstrich doppelt, in den Einstellungen steckt RON in RON.
    let json = |text: &str| text.replace(r"Q:\\E45", &ort.replace('\\', r"\\"));
    let ron = APP.replace(r"Q:\\\\E45", &ort.replace('\\', r"\\\\"));
    schreiben(&einstellungen(wurzel), ron);
    for (name, text) in [("Rahmen Wohnzimmer", WOHNZIMMER), ("Rahmen Oma", OMA)] {
        let ziel = wurzel.join(name);
        schreiben(&ziel.join(FORTSCHRITT), json(text));
        schreiben(&sicherung(wurzel, &ziel), json(text));
    }
    for datei in FERTIG {
        schreiben(&wurzel.join(datei), datei);
    }
    for (ordner, name, groesse) in FOTOS {
        foto(&wurzel.join("Fotos").join(ordner), name, groesse);
    }
}

pub fn quelle(wurzel: &Path) -> Quelle {
    let ort = wurzel.join("Vorgaenger");
    Quelle::in_ordnern(
        &ort.join("Roaming"),
        &ort.join("Local"),
        &ort.join("Person"),
    )
}

pub fn einstellungen(wurzel: &Path) -> PathBuf {
    wurzel.join("Vorgaenger/Roaming/Bilderrahmen-Swiper/data/app.ron")
}

/// So benennt er die zweite Kopie: FNV-1a über den Zielordner in Kleinbuchstaben.
pub fn sicherung(wurzel: &Path, ziel: &Path) -> PathBuf {
    let ziel = ziel.to_string_lossy().to_lowercase();
    let h = ziel.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    let ort = wurzel.join("Vorgaenger/Local/Bilderrahmen-Swiper/sicherung");
    ort.join(format!("fortschritt_{h:016x}.json"))
}

/// Alles, was dem Vorgänger gehört, dazu die Fotos: Inhalt und Zeit der letzten Änderung.
/// Ordner stehen mit leerem Inhalt da.
pub fn abbild(wurzel: &Path) -> BTreeMap<PathBuf, (Vec<u8>, SystemTime)> {
    let mut alle = BTreeMap::new();
    let mut offen: Vec<PathBuf> = ["Vorgaenger", "Rahmen Wohnzimmer", "Rahmen Oma", "Fotos"]
        .iter()
        .map(|o| wurzel.join(o))
        .filter(|o| o.exists())
        .collect();
    while let Some(pfad) = offen.pop() {
        let inhalt = if pfad.is_dir() {
            offen.extend(fs::read_dir(&pfad).unwrap().map(|e| e.unwrap().path()));
            Vec::new()
        } else {
            fs::read(&pfad).unwrap()
        };
        let zeit = fs::metadata(&pfad).unwrap().modified().unwrap();
        alle.insert(pfad, (inhalt, zeit));
    }
    alle
}
