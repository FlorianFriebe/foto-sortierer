//! Was neben den Bildpunkten im Foto steht: Aufnahmezeit, Ausrichtung, Farbraum.

use std::fs::File;
use std::io::{BufRead, BufReader, Cursor, Read, Seek, SeekFrom};
use std::panic::{AssertUnwindSafe, catch_unwind};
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
    let datei = File::open(pfad)?;
    let geaendert = datei.metadata()?.modified()?;
    let angaben = aus_exif(&mut BufReader::new(datei));
    Ok(zusammen(&angaben, geaendert))
}

/// Was sich ohne Entpacken über ein Foto sagen lässt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kopf {
    pub aufnahme: Aufnahme,
    /// Breite und Höhe, so wie das Foto aufrecht aussieht. Bei HEIC und AVIF erst nach dem Laden.
    pub groesse: Option<(u32, u32)>,
}

/// Liest nur den Anfang der Datei, für die Reihenfolge und für Quer oder Hochkant.
pub fn kopf(pfad: &Path) -> std::io::Result<Kopf> {
    let datei = File::open(pfad)?;
    let geaendert = datei.metadata()?.modified()?;
    let mut quelle = BufReader::new(datei);
    // Kaputte Dateien können fremde Leser aus dem Tritt bringen. Das darf nur dieses Foto treffen.
    let angaben = catch_unwind(AssertUnwindSafe(|| aus_exif(&mut quelle))).unwrap_or_default();
    let masse = catch_unwind(AssertUnwindSafe(|| masse(&mut quelle)));
    let gedreht = angaben.ausrichtung.is_some_and(|a| a >= 5);
    Ok(Kopf {
        aufnahme: zusammen(&angaben, geaendert),
        groesse: masse
            .ok()
            .flatten()
            .map(|(b, h)| if gedreht { (h, b) } else { (b, h) }),
    })
}

fn masse(quelle: &mut BufReader<File>) -> Option<(u32, u32)> {
    quelle.rewind().ok()?;
    if quelle.fill_buf().ok()?.starts_with(&[0xff, 0xd8]) {
        return jpeg_masse(quelle);
    }
    let leser = image::ImageReader::new(quelle).with_guessed_format().ok()?;
    leser.into_dimensions().ok()
}

/// Springt von Abschnitt zu Abschnitt bis zu dem mit den Maßen. Eingebettete Vorschaubilder
/// liegen innerhalb eines Abschnitts und stören dadurch nicht.
fn jpeg_masse(quelle: &mut (impl Read + Seek)) -> Option<(u32, u32)> {
    quelle.seek(SeekFrom::Start(2)).ok()?;
    loop {
        let mut marke = [0; 2];
        quelle.read_exact(&mut marke).ok()?;
        // vor einer Marke dürfen beliebig viele ff stehen
        while marke == [0xff, 0xff] {
            quelle.read_exact(&mut marke[1..]).ok()?;
        }
        let art = match marke {
            [0xff, art] => art,
            _ => return None,
        };
        if matches!(art, 0x01 | 0xd0..=0xd7) {
            continue;
        }
        let mut laenge = [0; 2];
        quelle.read_exact(&mut laenge).ok()?;
        let laenge = u16::from_be_bytes(laenge);
        match art {
            // Beginn der Bildpunkte oder Ende, die Maße fehlen
            0xd9 | 0xda => return None,
            // alle Arten von „Start of Frame“, c4, c8 und cc bedeuten etwas anderes
            0xc0..=0xcf if !matches!(art, 0xc4 | 0xc8 | 0xcc) => {
                let mut feld = [0; 5];
                quelle.read_exact(&mut feld).ok()?;
                let zahl = |a, b| u32::from(u16::from_be_bytes([a, b]));
                return Some((zahl(feld[3], feld[4]), zahl(feld[1], feld[2])));
            }
            _ => quelle
                .seek_relative(i64::from(laenge.checked_sub(2)?))
                .ok()?,
        }
    }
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

fn aus_exif<R: BufRead + Seek>(quelle: &mut R) -> Angaben {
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
