//! Wertet Fotos aus. Gerechnet wird auf der Vorschau, das Original wird dafür nicht noch einmal gelesen.

mod ausschnitt;
mod farben;
mod horizont;
mod schaerfe;

pub use ausschnitt::{Gesicht, ausschnitt};
pub use farben::farben;
pub use horizont::horizont;
pub use schaerfe::{SEITE as SEITE_SCHAERFE, Urteil, schaerfe, vergleichen};

use image::RgbImage;

/// Reicht für Gesichter, die im Rahmen noch als solche zu erkennen sind.
const SEITE_GESICHTER: u32 = 640;

/// Sucht Gesichter in einem Graustufenbild (ein Byte je Punkt, Breite, Höhe), unter Windows
/// `system::gesichter::finden`. Liefert Lage und Größe in Punkten: x, y, Breite, Höhe.
/// `None`, wenn es keine Erkennung gibt oder sie scheitert.
pub type Gesichtssucher<'a> = &'a (dyn Fn(&[u8], u32, u32) -> Option<Vec<[u32; 4]>> + Sync);

/// Alles, was das Programm von allein über ein Foto weiß.
#[derive(Debug, Clone, PartialEq)]
pub struct Auswertung {
    pub gesichter: Vec<Gesicht>,
    /// nur zum Vergleich ähnlicher Fotos, siehe [`vergleichen`]
    pub schaerfe: f32,
    /// siehe [`horizont`]
    pub horizont: Option<f32>,
    pub farben: Vec<[u8; 3]>,
}

pub fn auswerten(bild: &RgbImage, sucher: Gesichtssucher) -> Auswertung {
    let ((gesichter, schaerfe), (horizont, farben)) = rayon::join(
        || rayon::join(|| gesichter(bild, sucher), || schaerfe(bild)),
        || (horizont(bild), farben(bild)),
    );
    Auswertung {
        gesichter,
        schaerfe,
        horizont,
        farben,
    }
}

/// Ohne Erkennung ist die Liste leer, der Ausschnitt richtet sich dann nach Hauttönen und Kanten.
pub fn gesichter(bild: &RgbImage, sucher: Gesichtssucher) -> Vec<Gesicht> {
    let klein = klein(bild, SEITE_GESICHTER);
    let grau: Vec<u8> = klein.pixels().map(|p| helligkeit(p.0) as u8).collect();
    let (b, h) = klein.dimensions();
    let anteil = |wert: u32, ganz: u32| (wert as f32 / ganz as f32).min(1.0);
    sucher(&grau, b, h)
        .unwrap_or_default()
        .into_iter()
        .map(|[x, y, breite, hoehe]| Gesicht {
            x: anteil(x, b),
            y: anteil(y, h),
            breite: anteil(breite, b),
            hoehe: anteil(hoehe, h),
        })
        .collect()
}

/// Helligkeit von 0 bis 255.
fn helligkeit([r, g, b]: [u8; 3]) -> f32 {
    f32::from(r) * 0.299 + f32::from(g) * 0.587 + f32::from(b) * 0.114
}

/// Verkleinert auf höchstens `seite` Punkte an der längeren Seite.
fn klein(bild: &RgbImage, seite: u32) -> RgbImage {
    let ziel = crate::laden::passend(bild.dimensions(), seite);
    crate::groesse::verkleinert(bild, ziel)
}
