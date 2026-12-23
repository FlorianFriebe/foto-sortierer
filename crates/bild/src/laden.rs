//! Liest Fotos aller Formate: richtig herum, in sRGB, in der Größe, die gebraucht wird.

use std::io::{Cursor, ErrorKind};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use image::error::ImageFormatHint;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageError, ImageFormat, ImageReader, RgbImage};
use thiserror::Error;
use zune_core::bytestream::ZCursor;
use zune_core::colorspace::ColorSpace;
use zune_core::options::DecoderOptions;
use zune_jpeg::errors::DecodeErrors;
use zune_jpeg::{JpegDecoder, JpegScale};

use crate::aufnahme::{self, Angaben, Aufnahme};
use crate::farben::{self, Quelle};
use crate::groesse::verkleinert;

/// So viel Speicher darf ein einzelnes Foto beim Lesen höchstens brauchen.
pub const SPEICHERGRENZE: u64 = 512 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct Foto {
    /// Aufrecht und in sRGB, Durchsichtiges liegt auf Schwarz.
    pub bild: RgbImage,
    /// Breite und Höhe des Originals, so wie es aufrecht aussieht.
    pub groesse: (u32, u32),
    pub aufnahme: Aufnahme,
}

/// Warum ein Foto nicht erscheint, als Satz für den Besitzer.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Ladefehler {
    #[error("Die Datei ist nicht mehr da.")]
    NichtDa,
    #[error("Kein Zugriff auf die Datei.")]
    KeinZugriff,
    #[error("Die Datei lässt sich nicht lesen: {0}")]
    Lesen(String),
    #[error("Die Datei ist leer.")]
    Leer,
    #[error("Dieses Dateiformat kann das Programm nicht lesen.")]
    Format,
    #[error("Die Datei ist unvollständig, vermutlich beim Kopieren abgebrochen.")]
    Unvollstaendig,
    #[error("Die Datei ist beschädigt.")]
    Beschaedigt,
    #[error("Das Foto ist zu groß, es bräuchte mehr als 512 MB Arbeitsspeicher.")]
    ZuGross,
    #[error("Für {format}-Fotos braucht Windows die „{name}“ aus dem Microsoft Store.")]
    ErweiterungFehlt {
        format: &'static str,
        name: &'static str,
        link: &'static str,
    },
}

impl Ladefehler {
    /// Seite, auf der sich das Problem beheben lässt.
    pub fn link(&self) -> Option<&'static str> {
        match self {
            Self::ErweiterungFehlt { link, .. } => Some(link),
            _ => None,
        }
    }
}

/// Was Windows aus einer Datei gelesen hat, die das Programm selbst nicht lesen kann.
#[derive(Debug, Clone)]
pub struct Fremdbild {
    pub breite: u32,
    pub hoehe: u32,
    /// Rot, Grün, Blau hintereinander, ohne Lücken, schon aufrecht
    pub rgb: Vec<u8>,
    pub farbprofil: Option<Vec<u8>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fremdfehler {
    /// Windows kennt das Dateiformat nicht.
    KeinLeser,
    /// Windows kennt das Dateiformat, aber nicht die Verpackung der Bildpunkte darin.
    KeineEntschluesselung,
    ZuGross,
    Beschaedigt,
}

/// Liest HEIC und AVIF, unter Windows `system::wic::lesen`. Bekommt den Inhalt der Datei und die Speichergrenze.
pub type Fremdleser<'a> = &'a (dyn Fn(&[u8], u64) -> Result<Fremdbild, Fremdfehler> + Sync);

/// Wie groß ein Foto gebraucht wird. Vergrößert wird nie.
#[derive(Clone, Copy)]
pub enum Bedarf<'a> {
    Voll,
    /// So viele Punkte darf die längere Seite höchstens haben.
    Hoechstens(u32),
    /// So viele Punkte muss die längere Seite mindestens haben, berechnet aus Breite und Höhe des
    /// aufrechten Originals. Zum Weiterrechnen: Das Foto wird nur beim Entpacken verkleinert, wo
    /// es nichts kostet, und nicht ein zweites Mal weichgezeichnet.
    Mindestens(&'a (dyn Fn((u32, u32)) -> u32 + Sync)),
}

impl Bedarf<'_> {
    fn seite(&self, aufrecht: (u32, u32)) -> u32 {
        match self {
            Self::Voll => u32::MAX,
            Self::Hoechstens(seite) => (*seite).max(1),
            Self::Mindestens(seite) => seite(aufrecht).max(1),
        }
    }
}

/// Liest ein Foto in der Größe, die gebraucht wird.
pub fn laden(pfad: &Path, bedarf: Bedarf, fremd: Fremdleser) -> Result<Foto, Ladefehler> {
    let angaben = std::fs::metadata(pfad).map_err(dateifehler)?;
    if angaben.len() > SPEICHERGRENZE {
        return Err(Ladefehler::ZuGross);
    }
    let daten = std::fs::read(pfad).map_err(dateifehler)?;
    let geaendert = angaben.modified().map_err(dateifehler)?;
    let (bild, groesse, angaben) = aus_daten(&daten, bedarf, fremd)?;
    Ok(Foto {
        bild,
        groesse,
        aufnahme: aufnahme::zusammen(&angaben, geaendert),
    })
}

fn dateifehler(f: std::io::Error) -> Ladefehler {
    match f.kind() {
        ErrorKind::NotFound => Ladefehler::NichtDa,
        ErrorKind::PermissionDenied => Ladefehler::KeinZugriff,
        _ => Ladefehler::Lesen(f.to_string()),
    }
}

/// Bildpunkte, wie sie in der Datei stehen: noch nicht aufrecht, noch im eigenen Farbraum.
struct Roh {
    bild: RgbImage,
    groesse: (u32, u32),
    farbprofil: Option<Vec<u8>>,
    aufrecht: bool,
}

/// Längere Seite, die gebraucht wird, aus Breite und Höhe in der Datei.
type Seite<'a> = &'a dyn Fn((u32, u32)) -> u32;

type Gelesen = (RgbImage, (u32, u32), Angaben);

fn aus_daten(daten: &[u8], bedarf: Bedarf, fremd: Fremdleser) -> Result<Gelesen, Ladefehler> {
    // Kaputte Dateien können fremde Leser aus dem Tritt bringen. Das darf nur dieses Foto treffen.
    catch_unwind(AssertUnwindSafe(|| {
        let angaben = aufnahme::angaben(daten);
        let gekippt = angaben.ausrichtung.is_some_and(|a| a >= 5);
        let seite = |(b, h)| bedarf.seite(if gekippt { (h, b) } else { (b, h) });
        let roh = entpacken(daten, &seite, fremd)?;
        let hoechstens = match bedarf {
            Bedarf::Hoechstens(seite) => seite.max(1),
            _ => u32::MAX,
        };
        Ok(fertig(roh, hoechstens, angaben))
    }))
    .unwrap_or(Err(Ladefehler::Beschaedigt))
}

fn fertig(roh: Roh, seite: u32, angaben: Angaben) -> Gelesen {
    let (mut breite, mut hoehe) = roh.groesse;
    let mut bild = roh.bild;
    if bild.width().max(bild.height()) > seite {
        bild = verkleinert(&bild, passend(roh.groesse, seite));
    }
    let quelle = match &roh.farbprofil {
        Some(profil) => Some(Quelle::Profil(profil)),
        None if angaben.adobe_rgb => Some(Quelle::AdobeRgb),
        None => None,
    };
    if let Some(quelle) = quelle {
        let reihe = bild.width() as usize;
        farben::nach_srgb(&mut bild, reihe, &quelle);
    }
    let lage = angaben.ausrichtung.and_then(Orientation::from_exif);
    if let Some(lage) = lage.filter(|_| !roh.aufrecht) {
        let mut gedreht = DynamicImage::ImageRgb8(bild);
        gedreht.apply_orientation(lage);
        bild = gedreht.into_rgb8();
        if lage.to_exif() >= 5 {
            (breite, hoehe) = (hoehe, breite);
        }
    }
    (bild, (breite, hoehe), angaben)
}

/// Größe mit höchstens `seite` Punkten an der längeren Seite.
pub(crate) fn passend((breite, hoehe): (u32, u32), seite: u32) -> (u32, u32) {
    let lang = breite.max(hoehe);
    if lang <= seite {
        return (breite, hoehe);
    }
    let faktor = f64::from(seite) / f64::from(lang);
    let kurz = |x: u32| ((f64::from(x) * faktor).round() as u32).max(1);
    (kurz(breite), kurz(hoehe))
}

/// Der Inhalt entscheidet, welcher Leser drankommt, nicht die Endung.
fn entpacken(daten: &[u8], seite: Seite, fremd: Fremdleser) -> Result<Roh, Ladefehler> {
    if daten.is_empty() {
        return Err(Ladefehler::Leer);
    }
    if daten.starts_with(&[0xff, 0xd8]) {
        return match jpeg(daten, seite) {
            Err(Ladefehler::Format) => ueber_windows(daten, None, fremd),
            ergebnis => ergebnis,
        };
    }
    if let Some(format) = heif(daten) {
        return ueber_windows(daten, Some(format), fremd);
    }
    match andere(daten) {
        Err(Ladefehler::Format) => ueber_windows(daten, None, fremd),
        ergebnis => ergebnis,
    }
}

fn jpeg(daten: &[u8], seite: Seite) -> Result<Roh, Ladefehler> {
    match jpeg_entpacken(daten, seite, true) {
        Err(Ladefehler::Unvollstaendig) if fehlt_nur_das_ende(daten) => {
            jpeg_entpacken(daten, seite, false)
        }
        ergebnis => ergebnis,
    }
}

fn jpeg_leser(daten: &[u8]) -> JpegDecoder<ZCursor<&[u8]>> {
    let vorgaben = DecoderOptions::default()
        .set_strict_mode(false)
        .set_max_width(usize::MAX)
        .set_max_height(usize::MAX)
        .jpeg_set_out_colorspace(ColorSpace::RGB);
    JpegDecoder::new_with_options(ZCursor::new(daten), vorgaben)
}

/// Mit `streng` melden sich abgebrochene Dateien, sonst wird der Rest grau aufgefüllt.
fn jpeg_entpacken(daten: &[u8], seite: Seite, streng: bool) -> Result<Roh, Ladefehler> {
    let mut leser = jpeg_leser(daten);
    leser.decode_headers().map_err(jpegfehler)?;
    let (breite, hoehe) = leser.dimensions().ok_or(Ladefehler::Beschaedigt)?;
    let farbprofil = leser.icc_profile();
    leser.set_incremental_mode(streng);

    let stufe = stufe(
        breite.max(hoehe),
        seite((breite as u32, hoehe as u32)) as usize,
    )
    .filter(|s| leser.scaled_output_buffer_size(*s).is_some());
    let (b, h) = stufe
        .and_then(|s| leser.scaled_dimensions(s))
        .unwrap_or((breite, hoehe));
    let menge = b as u64 * h as u64 * 3;
    if menge > SPEICHERGRENZE {
        return Err(Ladefehler::ZuGross);
    }
    let mut rgb = vec![0; menge as usize];
    let ergebnis = match stufe {
        Some(stufe) => leser.decode_scaled_into(stufe, &mut rgb),
        None => leser.decode_into(&mut rgb),
    };
    ergebnis.map_err(jpegfehler)?;
    Ok(Roh {
        bild: RgbImage::from_raw(b as u32, h as u32, rgb).ok_or(Ladefehler::Beschaedigt)?,
        groesse: (breite as u32, hoehe as u32),
        farbprofil,
        aufrecht: false,
    })
}

/// Manche Programme lassen die Endmarke weg. Das Bild ist trotzdem ganz, wenn mit angefügter
/// Endmarke selbst der strenge Leser nichts vermisst.
fn fehlt_nur_das_ende(daten: &[u8]) -> bool {
    let mut ergaenzt = daten.to_vec();
    ergaenzt.extend([0xff, 0xd9]);
    let mut leser = jpeg_leser(&ergaenzt);
    let vorgaben = leser.options().set_strict_mode(true);
    leser.set_options(vorgaben);
    if leser.decode_headers().is_err() {
        return false;
    }
    // Die kleinste Stufe genügt, gelesen wird dafür trotzdem die ganze Datei
    let Some(menge) = leser.scaled_output_buffer_size(JpegScale::Eighth) else {
        return false;
    };
    let mut rgb = vec![0; menge];
    leser
        .decode_scaled_into(JpegScale::Eighth, &mut rgb)
        .is_ok()
}

/// Kleinste Stufe, in der JPEG gleich verkleinert entpackt werden kann und die noch reicht.
fn stufe(lang: usize, seite: usize) -> Option<JpegScale> {
    [
        JpegScale::Eighth,
        JpegScale::Quarter,
        JpegScale::ThreeEighths,
        JpegScale::Half,
        JpegScale::FiveEighths,
        JpegScale::ThreeQuarters,
        JpegScale::SevenEighths,
    ]
    .into_iter()
    .find(|s| lang * s.numerator() / s.denominator() >= seite)
}

fn jpegfehler(f: DecodeErrors) -> Ladefehler {
    match f {
        f if f.is_recoverable_eof() => Ladefehler::Unvollstaendig,
        DecodeErrors::Unsupported(_) => Ladefehler::Format,
        _ => Ladefehler::Beschaedigt,
    }
}

fn andere(daten: &[u8]) -> Result<Roh, Ladefehler> {
    let mut leser = ImageReader::new(Cursor::new(daten))
        .with_guessed_format()
        .map_err(|_| Ladefehler::Beschaedigt)?;
    if leser.format().is_none_or(|f| !lesbar(f)) {
        return Err(Ladefehler::Format);
    }
    let mut grenzen = image::Limits::default();
    grenzen.max_alloc = Some(SPEICHERGRENZE);
    leser.limits(grenzen);
    let mut leser = leser.into_decoder().map_err(bildfehler)?;
    if leser.total_bytes() > SPEICHERGRENZE {
        return Err(Ladefehler::ZuGross);
    }
    let farbprofil = leser.icc_profile().ok().flatten();
    let bild = DynamicImage::from_decoder(leser).map_err(bildfehler)?;
    let bild = auf_schwarz(bild);
    Ok(Roh {
        groesse: bild.dimensions(),
        bild,
        farbprofil,
        aufrecht: false,
    })
}

fn lesbar(format: ImageFormat) -> bool {
    use ImageFormat::{Bmp, Gif, Png, Tiff, WebP};
    matches!(format, Bmp | Gif | Png | Tiff | WebP)
}

fn auf_schwarz(bild: DynamicImage) -> RgbImage {
    if !bild.color().has_alpha() {
        return bild.into_rgb8();
    }
    let mit = bild.into_rgba8();
    let mut ohne = RgbImage::new(mit.width(), mit.height());
    for (neu, alt) in ohne.pixels_mut().zip(mit.pixels()) {
        let [r, g, b, deckung] = alt.0.map(u16::from);
        neu.0 = [r, g, b].map(|f| ((f * deckung + 127) / 255) as u8);
    }
    ohne
}

fn bildfehler(f: ImageError) -> Ladefehler {
    match f {
        ImageError::Limits(_) => Ladefehler::ZuGross,
        ImageError::Unsupported(f) if !matches!(f.format_hint(), ImageFormatHint::Unknown) => {
            Ladefehler::Format
        }
        ImageError::IoError(f) if f.kind() == ErrorKind::UnexpectedEof => {
            Ladefehler::Unvollstaendig
        }
        _ => Ladefehler::Beschaedigt,
    }
}

#[derive(Clone, Copy)]
enum Heif {
    Heic,
    Avif,
}

/// HEIC und AVIF nennen ihre Art am Anfang der Datei.
fn heif(daten: &[u8]) -> Option<Heif> {
    if daten.get(4..8)? != b"ftyp" {
        return None;
    }
    let ende = u32::from_be_bytes(daten.get(..4)?.try_into().ok()?) as usize;
    let arten = daten.get(8..ende.min(daten.len()).min(256))?;
    let arten = arten.as_chunks::<4>().0;
    let hat = |gesucht: &[&[u8; 4]]| arten.iter().any(|a| gesucht.contains(&a));
    if hat(&[b"avif", b"avis"]) {
        Some(Heif::Avif)
    } else if hat(&[
        b"heic", b"heix", b"heim", b"heis", b"hevc", b"hevx", b"mif1", b"msf1",
    ]) {
        Some(Heif::Heic)
    } else {
        None
    }
}

fn ueber_windows(daten: &[u8], format: Option<Heif>, fremd: Fremdleser) -> Result<Roh, Ladefehler> {
    let bild = fremd(daten, SPEICHERGRENZE).map_err(|f| match (f, format) {
        (Fremdfehler::ZuGross, _) => Ladefehler::ZuGross,
        (_, None) => Ladefehler::Format,
        (Fremdfehler::Beschaedigt, _) => Ladefehler::Beschaedigt,
        (f, Some(format)) => erweiterung(f, format),
    })?;
    let groesse = (bild.breite, bild.hoehe);
    Ok(Roh {
        bild: RgbImage::from_raw(bild.breite, bild.hoehe, bild.rgb)
            .ok_or(Ladefehler::Beschaedigt)?,
        groesse,
        farbprofil: bild.farbprofil,
        // Bei HEIC und AVIF steht die Drehung im Bild selbst, Windows wendet sie an.
        aufrecht: format.is_some(),
    })
}

fn erweiterung(fehler: Fremdfehler, format: Heif) -> Ladefehler {
    let art = match format {
        Heif::Heic => "HEIC",
        Heif::Avif => "AVIF",
    };
    let (name, link) = match (fehler, format) {
        (Fremdfehler::KeinLeser, _) => (
            "HEIF-Bilderweiterungen",
            "https://apps.microsoft.com/detail/9pmmsr1cgpwg",
        ),
        (_, Heif::Heic) => (
            "HEVC-Videoerweiterungen",
            "https://apps.microsoft.com/detail/9nmzlz57r3t7",
        ),
        (_, Heif::Avif) => (
            "AV1 Video Extension",
            "https://apps.microsoft.com/detail/9mvzqvxjbq9v",
        ),
    };
    Ladefehler::ErweiterungFehlt {
        format: art,
        name,
        link,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stufe_reicht_immer_und_ist_die_kleinste() {
        assert_eq!(stufe(6000, 2048), Some(JpegScale::ThreeEighths));
        assert_eq!(stufe(6000, 360), Some(JpegScale::Eighth));
        assert_eq!(stufe(2048, 2048), None);
        assert_eq!(stufe(480, usize::MAX), None);
    }

    #[test]
    fn groesse_passt_und_waechst_nie() {
        assert_eq!(passend((6000, 4000), 2048), (2048, 1365));
        assert_eq!(passend((4000, 6000), 2048), (1365, 2048));
        assert_eq!(passend((300, 200), 2048), (300, 200));
        assert_eq!(passend((30000, 2), 360), (360, 1));
    }

    #[test]
    fn erkennt_heic_und_avif_am_inhalt() {
        let kopf = |arten: &[u8]| {
            let mut d = (8 + arten.len() as u32).to_be_bytes().to_vec();
            d.extend(b"ftyp");
            d.extend(arten);
            d
        };
        assert!(matches!(
            heif(&kopf(b"heic\0\0\0\0mif1heic")),
            Some(Heif::Heic)
        ));
        assert!(matches!(
            heif(&kopf(b"mif1\0\0\0\0mif1avif")),
            Some(Heif::Avif)
        ));
        assert!(heif(&kopf(b"isom\0\0\0\0mp42")).is_none());
        assert!(heif(b"\0\0\0\0ftyp").is_none());
        assert!(heif(b"kurz").is_none());
    }
}
