//! Findet Gesichter mit der Erkennung, die in Windows steckt. Alles bleibt auf dem Rechner.

use thiserror::Error;

/// Lage eines Gesichts in Bildpunkten.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gesicht {
    pub x: u32,
    pub y: u32,
    pub breite: u32,
    pub hoehe: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Fehler {
    #[error("Auf diesem Rechner gibt es keine Gesichtserkennung.")]
    Fehlt,
    #[error("Die Gesichtserkennung ist gescheitert: {0}")]
    Gescheitert(String),
}

/// Außerhalb von Windows gibt es keine Erkennung.
#[cfg(not(windows))]
pub fn finden(_grau: &[u8], _breite: u32, _hoehe: u32) -> Result<Vec<Gesicht>, Fehler> {
    Err(Fehler::Fehlt)
}

#[cfg(windows)]
pub use hier::finden;

#[cfg(windows)]
mod hier {
    use super::{Fehler, Gesicht};
    use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::FaceAnalysis::FaceDetector;
    use windows::Security::Cryptography::CryptographicBuffer;
    use windows::core::Error;

    /// Sucht in einem Graustufenbild mit einem Byte je Punkt, ohne Lücken zwischen den Zeilen.
    pub fn finden(grau: &[u8], breite: u32, hoehe: u32) -> Result<Vec<Gesicht>, Fehler> {
        if grau.len() as u64 != u64::from(breite) * u64::from(hoehe) || grau.is_empty() {
            return Err(Fehler::Gescheitert("falsche Bildgröße".into()));
        }
        // Fehlt der Baustein ganz, scheitert schon die Frage danach
        if !FaceDetector::IsSupported().unwrap_or(false) {
            return Err(Fehler::Fehlt);
        }
        suchen(grau, breite, hoehe).map_err(|f| Fehler::Gescheitert(f.to_string()))
    }

    fn suchen(grau: &[u8], breite: u32, hoehe: u32) -> Result<Vec<Gesicht>, Error> {
        let puffer = CryptographicBuffer::CreateFromByteArray(grau)?;
        let bild = SoftwareBitmap::CreateCopyFromBuffer(
            &puffer,
            BitmapPixelFormat::Gray8,
            breite.try_into()?,
            hoehe.try_into()?,
        )?;
        let sucher = FaceDetector::CreateAsync()?.join()?;
        let gefunden = sucher.DetectFacesAsync(&bild)?.join()?;
        gefunden
            .into_iter()
            .map(|gesicht| {
                let ort = gesicht.FaceBox()?;
                Ok(Gesicht {
                    x: ort.X,
                    y: ort.Y,
                    breite: ort.Width,
                    hoehe: ort.Height,
                })
            })
            .collect()
    }
}
