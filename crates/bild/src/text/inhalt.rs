//! Was im Bild steht: „Datum · Ort“ und darunter die Notiz.

use chrono::{Datelike, NaiveDate};
use kern::auswahl::{Datumsformat, TextEinst, TextStil};

const MONATE: [&str; 12] = [
    "Januar",
    "Februar",
    "März",
    "April",
    "Mai",
    "Juni",
    "Juli",
    "August",
    "September",
    "Oktober",
    "November",
    "Dezember",
];

/// Was von einem Foto bekannt ist. Leeres fällt weg.
#[derive(Debug, Clone, Copy, Default)]
pub struct Angaben<'a> {
    pub datum: Option<NaiveDate>,
    pub ort: &'a str,
    pub notiz: &'a str,
}

/// Der Text für ein Foto, Großbuchstaben nach `stil`. `None`, wenn nichts im Bild stehen soll.
pub fn inhalt(einst: &TextEinst, stil: &TextStil, angaben: &Angaben) -> Option<String> {
    if !einst.an {
        return None;
    }
    let datum = angaben
        .datum
        .filter(|_| einst.datum)
        .map(|tag| datum(tag, einst.datumsformat));
    let ort = Some(angaben.ort.trim()).filter(|ort| einst.ort && !ort.is_empty());
    let kurz: Vec<_> = datum.as_deref().into_iter().chain(ort).collect();
    let kurz = kurz.join(" · ");
    let notiz = if einst.notiz {
        angaben.notiz.trim()
    } else {
        ""
    };
    let zeilen: Vec<_> = [kurz.as_str(), notiz]
        .into_iter()
        .filter(|zeile| !zeile.is_empty())
        .collect();
    let text = zeilen.join("\n");
    if text.is_empty() {
        None
    } else if stil.grossbuchstaben {
        Some(text.to_uppercase())
    } else {
        Some(text)
    }
}

/// Datum auf Deutsch in einem der vier Formate.
pub fn datum(tag: NaiveDate, format: Datumsformat) -> String {
    let monat = MONATE[tag.month0() as usize];
    match format {
        Datumsformat::Lang => format!("{}. {monat} {}", tag.day(), tag.year()),
        Datumsformat::Kurz => format!("{:02}.{:02}.{}", tag.day(), tag.month(), tag.year()),
        Datumsformat::Monat => format!("{monat} {}", tag.year()),
        Datumsformat::Jahr => tag.year().to_string(),
    }
}
