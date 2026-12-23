//! Was neben den Bildpunkten im Foto steht: Aufnahmezeit, Ausrichtung, Farbraum.

use std::io::Cursor;
use std::path::Path;
use std::time::SystemTime;

use chrono::{DateTime, Local, NaiveDateTime};
use exif::{In, Tag, Value};

/// Wann das Foto entstanden ist, in der Ortszeit der Kamera.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Aufnahme {
    pub zeit: NaiveDateTime,
    /// `false` heißt „kein Datum“: Die Zeit ist nur die letzte Änderung der Datei.
    pub aus_foto: bool,
}

/// Aus den EXIF-Daten. Fehlen sie oder sind sie unbrauchbar, gelten die Vorgaben.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Angaben {
    pub zeit: Option<NaiveDateTime>,
    /// 1 bis 8, wie in EXIF
    pub ausrichtung: Option<u8>,
    /// Kameras melden Adobe RGB oft nur hier und legen kein Farbprofil bei.
    pub adobe_rgb: bool,
}

/// Liest nur die Aufnahmezeit, ohne das Bild zu entpacken.
pub fn aufnahme(pfad: &Path) -> std::io::Result<Aufnahme> {
    let datei = std::fs::File::open(pfad)?;
    let geaendert = datei.metadata()?.modified()?;
    let angaben = aus_exif(&mut std::io::BufReader::new(datei));
    Ok(zusammen(&angaben, geaendert))
}

pub(crate) fn zusammen(angaben: &Angaben, geaendert: SystemTime) -> Aufnahme {
    match angaben.zeit {
        Some(zeit) => Aufnahme {
            zeit,
            aus_foto: true,
        },
        None => Aufnahme {
            zeit: DateTime::<Local>::from(geaendert).naive_local(),
            aus_foto: false,
        },
    }
}

pub(crate) fn angaben(daten: &[u8]) -> Angaben {
    aus_exif(&mut Cursor::new(daten))
}

fn aus_exif<R: std::io::BufRead + std::io::Seek>(quelle: &mut R) -> Angaben {
    // Ein einzelnes kaputtes Feld soll die übrigen nicht mitreißen.
    let exif = exif::Reader::new()
        .continue_on_error(true)
        .read_from_container(quelle)
        .or_else(|f| f.distill_partial_result(|_| {}));
    let Ok(exif) = exif else {
        return Angaben::default();
    };
    let zeit = [Tag::DateTimeOriginal, Tag::DateTimeDigitized, Tag::DateTime]
        .into_iter()
        .find_map(|feld| datum(&exif.get_field(feld, In::PRIMARY)?.value));
    let ausrichtung = exif
        .get_field(Tag::Orientation, In::PRIMARY)
        .and_then(|f| f.value.get_uint(0))
        .and_then(|w| u8::try_from(w).ok())
        .filter(|w| (1..=8).contains(w));
    let adobe_rgb = exif
        .get_field(Tag::InteroperabilityIndex, In::PRIMARY)
        .is_some_and(
            |f| matches!(&f.value, Value::Ascii(t) if t.first().is_some_and(|t| t.starts_with(b"R03"))),
        );
    Angaben {
        zeit,
        ausrichtung,
        adobe_rgb,
    }
}

fn datum(wert: &Value) -> Option<NaiveDateTime> {
    let Value::Ascii(texte) = wert else {
        return None;
    };
    let text = String::from_utf8_lossy(texte.first()?);
    let text = text.trim_matches(|z: char| z.is_whitespace() || z == '\0');
    NaiveDateTime::parse_from_str(text, "%Y:%m:%d %H:%M:%S").ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(t: &str) -> Value {
        Value::Ascii(vec![t.as_bytes().to_vec()])
    }

    #[test]
    fn datum_aus_exif() {
        let erwartet = "2025-07-12T14:30:05".parse().unwrap();
        assert_eq!(datum(&text("2025:07:12 14:30:05")), Some(erwartet));
        assert_eq!(datum(&text("2025:07:12 14:30:05\0 ")), Some(erwartet));
        for unsinn in [
            "",
            "    :  :     :  :  ",
            "0000:00:00 00:00:00",
            "2025:02:30 10:00:00",
            "gestern",
        ] {
            assert_eq!(datum(&text(unsinn)), None, "{unsinn}");
        }
    }
}
