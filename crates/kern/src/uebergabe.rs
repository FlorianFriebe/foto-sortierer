//! Die kleine Datei, mit der Foto-Collage einen Auftrag übergibt: lesen, schreiben, prüfen (F46).
//!
//! Sie kommt von außen und kann alles enthalten. Was nicht genau passt, wird mit Grund abgelehnt,
//! nichts wird zurechtgebogen. Beschrieben ist sie in `docs/uebergabe.md`.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::auswahl::{NAME_LAENGE, Rahmen};
use crate::namen::erlaubt;

/// Neueste Fassung der Datei, die dieses Programm versteht.
pub const FASSUNG: u64 = 1;
/// Größer darf die Datei nicht sein, in Bytes. Üblich sind unter 300.
pub const HOECHSTENS: usize = 64 * 1024;
/// Darüber wird es unter Windows mit den Dateinamen darin eng.
const PFAD_LAENGE: usize = 200;
/// Das Schmalste, was als Format gilt, wie bei `form_gueltig`
const SCHMALSTES: f64 = 10.0;
/// Lange Seite des Rahmens. Bis drei Viertel davon gilt ein Foto als groß genug: Das sind 300 dpi
/// für einen Abzug von 15 cm und 150 dpi für 30 cm.
const LANGE_SEITE: f64 = 2400.0;

/// Was Foto-Collage für eine Auswahl vorgibt.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Uebergabe {
    pub name: String,
    pub zielordner: String,
    /// Maße des Abzugs, die Einheit ist egal. Quer und hochkant bedeuten dasselbe.
    pub seitenverhaeltnis: [f64; 2],
    /// `None`: ohne Zielmenge
    pub anzahl: Option<u32>,
}

impl Uebergabe {
    /// Rahmen mit diesem Seitenverhältnis, immer quer.
    pub fn rahmen(&self) -> Rahmen {
        let [a, b] = self.seitenverhaeltnis;
        let kurz = (LANGE_SEITE * a.min(b) / a.max(b)).round();
        let mut rahmen = Rahmen::neu("", LANGE_SEITE as u32, kurz as u32);
        rahmen.begrenzen();
        rahmen
    }
}

/// Inhalt der Datei. `Err` sagt, was daran nicht ginge.
pub fn schreiben(uebergabe: &Uebergabe) -> Result<String, String> {
    let mut wert = json!({
        "version": FASSUNG,
        "name": uebergabe.name,
        "zielordner": uebergabe.zielordner,
        "seitenverhaeltnis": uebergabe.seitenverhaeltnis,
    });
    if let Some(anzahl) = uebergabe.anzahl {
        wert["anzahl"] = anzahl.into();
    }
    let text = serde_json::to_string_pretty(&wert).map_err(|fehler| fehler.to_string())?;
    lesen(text.as_bytes()).map(|_| text)
}

/// Liest den Inhalt der Datei. Geht es nicht, kommt der Grund zurück.
pub fn lesen(inhalt: &[u8]) -> Result<Uebergabe, String> {
    if inhalt.len() > HOECHSTENS {
        return Err("Die Datei ist zu groß für eine Übergabe.".into());
    }
    let inhalt = inhalt.strip_prefix(b"\xef\xbb\xbf").unwrap_or(inhalt);
    let wert = serde_json::from_slice(inhalt)
        .map_err(|_| "Die Datei ist beschädigt oder keine Übergabe von Foto-Collage.".to_owned())?;
    let Value::Object(felder) = wert else {
        return Err("Das ist keine Übergabe von Foto-Collage.".into());
    };
    let fassung = pflicht(&felder, "version")?.as_u64();
    let fassung = fassung
        .filter(|f| *f > 0)
        .ok_or_else(|| falsch("version"))?;
    if fassung > FASSUNG {
        return Err(
            "Die Übergabe braucht eine neuere Version des Foto-Sortierers. Lade zuerst das Update."
                .into(),
        );
    }
    Ok(Uebergabe {
        name: name(text(&felder, "name")?)?,
        zielordner: zielordner(text(&felder, "zielordner")?)?,
        seitenverhaeltnis: seitenverhaeltnis(pflicht(&felder, "seitenverhaeltnis")?)?,
        anzahl: anzahl(felder.get("anzahl"))?,
    })
}

fn pflicht<'a>(felder: &'a Map<String, Value>, feld: &str) -> Result<&'a Value, String> {
    let wert = felder.get(feld).filter(|wert| !wert.is_null());
    wert.ok_or_else(|| format!("In der Übergabe fehlt die Angabe „{feld}“."))
}

fn text<'a>(felder: &'a Map<String, Value>, feld: &str) -> Result<&'a str, String> {
    let wert = pflicht(felder, feld)?;
    wert.as_str().ok_or_else(|| falsch(feld))
}

fn falsch(feld: &str) -> String {
    format!("In der Übergabe ist die Angabe „{feld}“ unbrauchbar.")
}

/// Steuerzeichen, Zeilenumbrüche und Zeichen, die Text rückwärts zeigen. Damit sähe ein Name oder
/// Ordner anders aus, als er ist.
fn unsichtbar(zeichen: char) -> bool {
    zeichen.is_control()
        || matches!(zeichen, '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
}

/// Der Name ist nur zum Lesen da, ein Pfad entsteht nie daraus. Deshalb darf `/` darin stehen.
fn name(text: &str) -> Result<String, String> {
    if text.contains(unsichtbar) {
        return Err("Der Name in der Übergabe enthält unsichtbare Zeichen.".into());
    }
    let text = text.trim();
    if text.is_empty() {
        return Err("Der Name in der Übergabe ist leer.".into());
    }
    if text.chars().count() > NAME_LAENGE {
        return Err(format!(
            "Der Name in der Übergabe ist zu lang. Erlaubt sind {NAME_LAENGE} Zeichen."
        ));
    }
    Ok(text.to_owned())
}

/// Nimmt nur Pfade, wie sie auch aus dem Dialog von Windows kommen: vollständig und ohne Umwege.
/// Ob dort geschrieben werden kann, zeigt sich wie bei jeder Auswahl erst am Datenträger.
fn zielordner(text: &str) -> Result<String, String> {
    if text.chars().count() > PFAD_LAENGE {
        return Err(format!(
            "Der Pfad des Zielordners ist zu lang. Erlaubt sind {PFAD_LAENGE} Zeichen."
        ));
    }
    let ungueltig = || "Den Zielordner aus der Übergabe kann es so nicht geben.".to_owned();
    if text.contains(unsichtbar) {
        return Err(ungueltig());
    }
    // Woanders als unter Windows läuft das Programm nur für Prüfungen
    let (vorn, trenner, pfad) = if cfg!(not(windows)) && text.starts_with('/') {
        (1, '/', text.to_owned())
    } else {
        let pfad = text.replace('/', "\\");
        let vorn = match pfad.as_bytes() {
            [b, b':', b'\\', ..] if b.is_ascii_alphabetic() => 3,
            [b'\\', b'\\', ..] => 2,
            _ => {
                return Err(
                    "Der Zielordner in der Übergabe braucht den ganzen Pfad, zum Beispiel D:\\Fotos\\Flur."
                        .into(),
                );
            }
        };
        (vorn, '\\', pfad)
    };
    let (anfang, rest) = pfad.split_at(vorn);
    let rest = rest.strip_suffix(trenner).unwrap_or(rest);
    let gueltig = |teil: &str| {
        let verboten = |c: char| r#"<>:"/\|?*"#.contains(c);
        !teil.contains(verboten) && erlaubt(teil) == teil
    };
    let teile = if rest.is_empty() {
        0
    } else if rest.split(trenner).all(gueltig) {
        rest.split(trenner).count()
    } else {
        return Err(ungueltig());
    };
    // Im Netz gehören Rechner und Freigabe dazu
    if vorn == 2 && teile < 2 {
        return Err(ungueltig());
    }
    Ok(format!("{anfang}{rest}"))
}

fn seitenverhaeltnis(wert: &Value) -> Result<[f64; 2], String> {
    let zahlen: Option<Vec<f64>> = wert
        .as_array()
        .and_then(|liste| liste.iter().map(Value::as_f64).collect());
    let Some([a, b]) = zahlen.as_deref() else {
        return Err(falsch("seitenverhaeltnis"));
    };
    let gueltig = *a > 0.0 && *b > 0.0 && a.max(*b) / a.min(*b) <= SCHMALSTES;
    if !gueltig || !a.is_finite() || !b.is_finite() {
        return Err(
            "Das Seitenverhältnis in der Übergabe geht nicht. Höchstens 10 zu 1, beide Zahlen über 0."
                .into(),
        );
    }
    Ok([*a, *b])
}

fn anzahl(wert: Option<&Value>) -> Result<Option<u32>, String> {
    let Some(wert) = wert.filter(|wert| !wert.is_null()) else {
        return Ok(None);
    };
    let zahl = wert.as_u64().and_then(|zahl| u32::try_from(zahl).ok());
    match zahl {
        Some(1..=9999) => Ok(zahl),
        _ => Err("Die Anzahl in der Übergabe muss eine ganze Zahl von 1 bis 9999 sein.".into()),
    }
}
