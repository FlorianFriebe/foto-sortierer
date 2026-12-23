//! Packt das fertige Bild als JPEG in den Speicher. Auf die Platte schreibt es `ablage`.

use std::sync::LazyLock;

use chrono::NaiveDateTime;
use image::RgbImage;
use jpeg_encoder::{ColorType, Encoder, SamplingFactor};
use thiserror::Error;

use crate::groesse::verkleinert;

/// So weit sinkt die Qualität für die Höchstgröße, danach werden es weniger Pixel.
const QUALITAET_MINDESTENS: u8 = 60;

/// Höher kann JPEG nicht zählen.
const SEITE_HOECHSTENS: u32 = 65_535;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Packen {
    /// 40 bis 100 %
    pub qualitaet: u8,
    /// in Bytes
    pub hoechstens: Option<u64>,
    /// kommt als Aufnahmedatum in die Datei
    pub aufnahme: NaiveDateTime,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gepackt {
    pub daten: Vec<u8>,
    pub groesse: (u32, u32),
    pub qualitaet: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Packfehler {
    #[error("Das Bild ist für JPEG zu groß.")]
    ZuGross,
    #[error("In {0} Bytes passt kein Bild.")]
    GrenzeZuKlein(u64),
    #[error("Das Bild lässt sich nicht speichern: {0}")]
    Gescheitert(String),
}

/// Passt das Bild nicht in die Höchstgröße, sinkt erst die Qualität, dann die Pixelzahl.
pub fn packen(bild: &RgbImage, wie: &Packen) -> Result<Gepackt, Packfehler> {
    if bild.width().max(bild.height()) > SEITE_HOECHSTENS {
        return Err(Packfehler::ZuGross);
    }
    let exif = exif(wie.aufnahme);
    let beste = wie.qualitaet.clamp(40, 100);
    let grenze = wie.hoechstens.unwrap_or(u64::MAX);
    let versuch = |bild: &RgbImage, qualitaet| {
        Ok(Gepackt {
            daten: jpeg(bild, qualitaet, &exif)?,
            groesse: bild.dimensions(),
            qualitaet,
        })
    };
    let passt = |g: &Gepackt| g.daten.len() as u64 <= grenze;

    let erster = versuch(bild, beste)?;
    if passt(&erster) {
        return Ok(erster);
    }
    let wenigste = beste.min(QUALITAET_MINDESTENS);
    let mut letzter = if wenigste < beste {
        versuch(bild, wenigste)?
    } else {
        erster
    };
    if passt(&letzter) {
        // Dazwischen die höchste Qualität suchen, die noch passt
        let (mut unten, mut oben) = (wenigste, beste);
        while oben - unten > 1 {
            let mitte = unten.midpoint(oben);
            let g = versuch(bild, mitte)?;
            if passt(&g) {
                (unten, letzter) = (mitte, g);
            } else {
                oben = mitte;
            }
        }
        return Ok(letzter);
    }
    // Immer vom fertigen Bild aus, damit es nicht mit jedem Versuch weicher wird
    let verkleinern = |anteil: f64| {
        let kleiner = |x: u32| ((f64::from(x) * anteil) as u32).max(1);
        let ziel = (kleiner(bild.width()), kleiner(bild.height()));
        versuch(&verkleinert(bild, ziel), wenigste)
    };
    let (mut anteil, mut zu_gross) = (1.0, 1.0);
    while !passt(&letzter) {
        if letzter.groesse.0.max(letzter.groesse.1) <= 16 {
            return Err(Packfehler::GrenzeZuKlein(grenze));
        }
        zu_gross = anteil;
        // Die Größe wächst etwa mit der Fläche. Etwas Luft spart weitere Versuche.
        let faktor = (grenze as f64 / letzter.daten.len() as f64).sqrt() * 0.98;
        anteil *= faktor.clamp(0.25, 0.95);
        letzter = verkleinern(anteil)?;
    }
    // Zu vorsichtig geschätzt? Dann so viele Pixel zurückholen, wie noch passen.
    for _ in 0..4 {
        if letzter.daten.len() as f64 > grenze as f64 * 0.9 {
            break;
        }
        let mitte = f64::midpoint(anteil, zu_gross);
        let g = verkleinern(mitte)?;
        if passt(&g) {
            (anteil, letzter) = (mitte, g);
        } else {
            zu_gross = mitte;
        }
    }
    Ok(letzter)
}

fn jpeg(bild: &RgbImage, qualitaet: u8, exif: &[u8]) -> Result<Vec<u8>, Packfehler> {
    let gescheitert = |f: jpeg_encoder::EncodingError| Packfehler::Gescheitert(f.to_string());
    let mut daten = Vec::with_capacity(bild.len() / 8);
    let mut packer = Encoder::new(&mut daten, qualitaet);
    // Ab 90 % behalten auch die Farben ihre volle Auflösung
    packer.set_sampling_factor(if qualitaet >= 90 {
        SamplingFactor::F_1_1
    } else {
        SamplingFactor::F_2_2
    });
    packer.set_optimized_huffman_tables(true);
    packer
        .add_app_segment(1, exif.to_vec())
        .map_err(gescheitert)?;
    if !SRGB.is_empty() {
        packer.add_icc_profile(&SRGB).map_err(gescheitert)?;
    }
    let (b, h) = (bild.width() as u16, bild.height() as u16);
    packer
        .encode(bild, b, h, ColorType::Rgb)
        .map_err(gescheitert)?;
    Ok(daten)
}

/// Beim Lesen wird jedes Foto nach sRGB umgerechnet, also gehört dieses Profil in die Datei.
static SRGB: LazyLock<Vec<u8>> = LazyLock::new(|| {
    moxcms::ColorProfile::new_srgb()
        .encode()
        .unwrap_or_default()
});

/// Kleinste sinnvolle Aufnahmedaten: aufrecht und mit Datum.
fn exif(zeit: NaiveDateTime) -> Vec<u8> {
    const DATUM_1: u32 = 50;
    const UNTERTAFEL: u32 = 70;
    const DATUM_2: u32 = 88;
    let datum = format!("{}\0", zeit.format("%Y:%m:%d %H:%M:%S"));
    let laenge = datum.len() as u32;
    let mut t = b"Exif\0\0II*\0\x08\0\0\0".to_vec();
    let eintrag = |t: &mut Vec<u8>, feld: u16, art: u16, anzahl: u32, wert: u32| {
        t.extend(feld.to_le_bytes());
        t.extend(art.to_le_bytes());
        t.extend(anzahl.to_le_bytes());
        t.extend(wert.to_le_bytes());
    };
    t.extend(3_u16.to_le_bytes());
    eintrag(&mut t, 0x0112, 3, 1, 1); // Ausrichtung: aufrecht
    eintrag(&mut t, 0x0132, 2, laenge, DATUM_1);
    eintrag(&mut t, 0x8769, 4, 1, UNTERTAFEL);
    t.extend(0_u32.to_le_bytes());
    t.extend(datum.as_bytes());
    t.extend(1_u16.to_le_bytes());
    eintrag(&mut t, 0x9003, 2, laenge, DATUM_2); // Aufnahmedatum
    t.extend(0_u32.to_le_bytes());
    t.extend(datum.as_bytes());
    t
}
