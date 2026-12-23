//! Liest die Maßlisten aus docs/design/zustaende.

use std::path::{Path, PathBuf};

use egui::{Color32, Rect, pos2, vec2};
use oberflaeche::{
    kennung::{Merkmal, Schriftzug},
    schrift::Schnitt,
};

/// Titelleiste von Windows. Sie wird nicht nachgebaut, alle Lagen rücken um sie nach oben.
pub const TITELLEISTE: f32 = 32.0;

/// Zeilenhöhe der Grundgröße
const ZEILE: f32 = 20.3;

pub struct Vorlage {
    /// Größe des Inhalts ohne Titelleiste
    pub fenster: egui::Vec2,
    pub teile: Vec<Merkmal>,
    /// zu jedem Teil sein Name im Prototyp, für die Zuordnung zu den Paketen
    pub namen: Vec<String>,
}

pub fn ordner() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/design/zustaende")
}

/// Alle Zustände in fester Reihenfolge.
pub fn zustaende() -> Vec<String> {
    let mut namen: Vec<String> = std::fs::read_dir(ordner())
        .unwrap()
        .filter_map(|e| {
            let name = e.unwrap().file_name().into_string().unwrap();
            name.strip_suffix("-hell.json").map(str::to_owned)
        })
        .collect();
    namen.sort();
    namen
}

/// `art` ist `hell` oder `klein`. Für dunkel gibt es nur Bilder, die Lage ist dieselbe wie bei hell.
pub fn lesen(zustand: &str, art: &str) -> Option<Vorlage> {
    aus_datei(&ordner().join(format!("{zustand}-{art}.json")), TITELLEISTE)
}

/// Was in den oberen `leiste` Punkten liegt, fällt weg.
pub fn aus_datei(pfad: &Path, leiste: f32) -> Option<Vorlage> {
    let text = std::fs::read_to_string(pfad).ok()?;
    let daten: serde_json::Value = serde_json::from_str(&text).unwrap();
    let zahl = |wert: &serde_json::Value| wert.as_f64().unwrap() as f32;
    let fenster = &daten["fenster"];
    let (namen, teile) = daten["teile"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|teil| {
            let l = &teil["lage"];
            let lage = Rect::from_min_size(
                pos2(zahl(&l[0]), zahl(&l[1])),
                vec2(zahl(&l[2]), zahl(&l[3])),
            );
            (lage.max.y > leiste).then(|| {
                let name = teil["teil"].as_str().unwrap().to_owned();
                (name, merkmal(teil, lage.translate(vec2(0.0, -leiste))))
            })
        })
        .unzip();
    Some(Vorlage {
        fenster: vec2(zahl(&fenster[0]), zahl(&fenster[1]) - leiste),
        teile,
        namen,
    })
}

fn merkmal(teil: &serde_json::Value, mut lage: Rect) -> Merkmal {
    let wort = |feld: &str| teil[feld].as_str();
    let grund = wort("grund").map(farbe);
    let text = wort("text").map(|text| {
        let (groesse, schnitt) = schrift(wort("schrift").unwrap());
        Schriftzug {
            text: text.to_owned(),
            groesse,
            schnitt,
            farbe: farbe(wort("farbe").unwrap()),
        }
    });
    if wort("teil") == Some("ein") {
        // Beschriftung und Feld zusammen: Verglichen wird nur die Zeile darüber
        lage.max.y = lage.min.y + ZEILE;
    }
    Merkmal {
        teil: name(wort("teil").unwrap(), text.is_some(), grund.is_some()),
        lage,
        grund,
        ecken: wort("ecken").map(|e| {
            let erste = e.split(' ').next().unwrap();
            match erste.strip_suffix('%') {
                Some(p) => p.parse::<f32>().unwrap() / 100.0 * lage.width().min(lage.height()),
                None => erste.strip_suffix("px").unwrap().parse().unwrap(),
            }
        }),
        text,
    }
}

/// Knöpfe behalten ihre Kennung. Was im Prototyp nur nach seinem HTML-Element oder seiner Klasse
/// heißt, bekommt einen sprechenden Namen.
fn name(teil: &str, hat_text: bool, hat_grund: bool) -> String {
    match teil {
        "KBD" => "taste",
        "I" => "form",
        "U" => "strichgriff",
        "i" | "i lk" | "svg" => "symbol",
        "IMG" | "f" => "foto",
        "BUTTON" | "an" => "knopf",
        "INPUT" | "SELECT" | "wert" | "tin" | "tfe tno" => "feld",
        "SPAN" | "B" | "STRONG" | "SMALL" | "LABEL" | "EM" | "H2" | "H3" | "H4" | "DT" | "P"
        | "wt" | "leise" | "leise pf" | "leise re" | "szahl leise" | "leise schu" | "pf" | "st"
        | "sm" | "sj" | "gruen" | "lab" | "info" | "marke" | "ein"
            if hat_text && !hat_grund =>
        {
            "text"
        }
        _ => teil,
    }
    .to_owned()
}

/// „14px 600 Inter“. Inter ist nur bis 600 geladen, 700 sieht deshalb aus wie 600.
fn schrift(text: &str) -> (f32, Schnitt) {
    let mut teile = text.split(' ');
    let groesse = teile.next().unwrap().trim_end_matches("px");
    let schnitt = match teile.next().unwrap() {
        "400" => Schnitt::Normal,
        "500" => Schnitt::Mittel,
        "600" | "700" => Schnitt::Halbfett,
        andere => panic!("unbekannte Strichstärke {andere}"),
    };
    (groesse.parse().unwrap(), schnitt)
}

/// `rgb(…)`, `rgba(…)` und `color(srgb … / …)`.
pub fn farbe(text: &str) -> Color32 {
    let (art, rest) = text.split_once('(').unwrap();
    let werte: Vec<f32> = rest
        .trim_end_matches(')')
        .trim_start_matches("srgb")
        .split([',', ' ', '/'])
        .filter(|w| !w.is_empty())
        .map(|w| w.parse().unwrap())
        .collect();
    let mass = if art == "color" { 255.0 } else { 1.0 };
    let deckt = werte.get(3).copied().unwrap_or(1.0);
    let [r, g, b] = [werte[0], werte[1], werte[2]].map(|w| (w * mass * deckt).round() as u8);
    Color32::from_rgba_premultiplied(r, g, b, (deckt * 255.0).round() as u8)
}
