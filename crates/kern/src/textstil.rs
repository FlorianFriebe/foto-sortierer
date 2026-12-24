//! Ein Textstil als Datei `.textstil`, auch aus dem Bilderrahmen-Swiper (S42).

use serde_json::{Map, Value, json};

use crate::auswahl::{FASSUNG, Farbe, Hintergrund, Schriftart, TextStil};
use crate::einstellungen::BenannterStil;

/// Dateiendung, dieselbe wie im Vorgänger.
pub const ENDUNG: &str = "textstil";
/// Längere Namen passen nicht in die Liste.
pub const NAMENSLAENGE: usize = 30;

/// Felder des Vorgängers. An einem davon ist seine Datei zu erkennen.
const VORGAENGER: [&str; 8] = [
    "font",
    "size_pct",
    "margin_pct",
    "color",
    "bg",
    "opacity",
    "pos",
    "upper",
];
/// Schriftgröße bei 100 % in Hundertsteln der kurzen Bildseite, wie in `bild::text`
const GANZE_GROESSE: f64 = 4.4;
/// Deckkraft, die im Vorgänger bei „Schatten“ und „Dunkles Band“ eingestellt ist
const VOLLE_DECKKRAFT: f64 = 0.96;

/// Inhalt der Datei, lesbares JSON.
pub fn schreiben(stil: &BenannterStil) -> Result<String, String> {
    let wert = json!({ "version": FASSUNG, "name": stil.name, "stil": stil.stil });
    serde_json::to_string_pretty(&wert).map_err(|fehler| fehler.to_string())
}

/// Liest eine Datei. `datei` ist ihr Name ohne Endung und gilt, wenn darin keiner steht.
/// Geht es nicht, kommt der Grund zurück.
pub fn lesen(inhalt: &[u8], datei: &str) -> Result<BenannterStil, String> {
    let wert: Value = serde_json::from_slice(inhalt)
        .map_err(|_| "Die Datei ist beschädigt oder kein Textstil.".to_owned())?;
    let Value::Object(felder) = wert else {
        return Err("Das ist kein Textstil.".into());
    };
    let mut stil = if let Some(stil) = felder.get("stil") {
        let fassung = felder.get("version").and_then(Value::as_u64);
        if fassung.is_some_and(|f| f > u64::from(FASSUNG)) {
            return Err("Der Stil stammt aus einer neueren Version des Programms.".into());
        }
        serde_json::from_value(stil.clone())
            .map_err(|_| "Der Stil enthält Angaben, die es nicht gibt.".to_owned())?
    } else if VORGAENGER.iter().any(|feld| felder.contains_key(*feld)) {
        aus_vorgaenger(&felder)?
    } else {
        return Err("Das ist kein Textstil.".into());
    };
    stil.begrenzen();
    let name = match felder.get("name") {
        None | Some(Value::Null) => "",
        Some(Value::String(name)) => name.trim(),
        Some(_) => return Err(falsch("name")),
    };
    let name = if name.is_empty() { datei.trim() } else { name };
    Ok(BenannterStil {
        name: name.chars().take(NAMENSLAENGE).collect(),
        stil,
    })
}

fn falsch(feld: &str) -> String {
    format!("Die Angabe „{feld}“ ist unbrauchbar.")
}

/// Überträgt sinngemäß. Platz und Abstand vom Rand gehören hier nicht mehr zum Stil, sie bleiben
/// wie eingestellt.
fn aus_vorgaenger(felder: &Map<String, Value>) -> Result<TextStil, String> {
    let zahl = |feld: &str, sonst: f64| match felder.get(feld) {
        None => Ok(sonst),
        Some(wert) => wert
            .as_f64()
            .filter(|z| *z >= 0.0)
            .ok_or_else(|| falsch(feld)),
    };
    let farbe: Farbe = match felder.get("color") {
        None => [255; 3],
        Some(wert) => serde_json::from_value(wert.clone()).map_err(|_| falsch("color"))?,
    };
    let grossbuchstaben = match felder.get("upper") {
        None => false,
        Some(wert) => wert.as_bool().ok_or_else(|| falsch("upper"))?,
    };
    // Zu große Nummern zählten dort wie die letzte
    let schriftart = match zahl("font", 0.0)? as u8 {
        0 => Schriftart::Klar,
        1 => Schriftart::Elegant,
        2 => Schriftart::Handschrift,
        _ => Schriftart::Schmal,
    };
    // Dazu Stärke und Höhe, mit denen die mitgelieferten Stile ihnen am nächsten kommen
    let (hintergrund, staerke, hoehe) = match zahl("bg", 1.0)? as u8 {
        0 => (Hintergrund::Ohne, 60.0, 40),
        1 => (Hintergrund::Schatten, 60.0, 40),
        2 => (Hintergrund::Verlauf, 80.0, 30),
        _ => (Hintergrund::Unschaerfe, 80.0, 40),
    };
    let deckkraft = zahl("opacity", VOLLE_DECKKRAFT)? / VOLLE_DECKKRAFT;
    let groesse = zahl("size_pct", 3.2)? / GANZE_GROESSE * 100.0;
    // Hinter dunkler Schrift war das Band hell
    let hell = farbe.iter().map(|c| u32::from(*c)).sum::<u32>() > 380;
    Ok(TextStil {
        schriftart,
        groesse: ((groesse / 5.0).round() * 5.0).clamp(50.0, 300.0) as u16,
        farbe,
        grossbuchstaben,
        hintergrund,
        hintergrundfarbe: if hell { [0; 3] } else { [255; 3] },
        staerke: ((staerke * deckkraft / 5.0).round() * 5.0).clamp(5.0, 100.0) as u8,
        hoehe,
        ..TextStil::default()
    })
}
