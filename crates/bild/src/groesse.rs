//! Fotos in eine andere Größe rechnen.

use fast_image_resize::images::{TypedImage, TypedImageRef};
use fast_image_resize::pixels::U8x3;
use fast_image_resize::{FilterType, ResizeAlg, ResizeOptions, Resizer};
use image::{RgbImage, imageops};

pub(crate) fn verkleinert(bild: &RgbImage, ziel: (u32, u32)) -> RgbImage {
    if bild.dimensions() == ziel {
        return bild.clone();
    }
    let (b, h) = (f64::from(bild.width()), f64::from(bild.height()));
    teil(bild, [0.0, 0.0, b, h], ziel)
}

/// Winzige Fassung für den Fingerabdruck, weicher gerechnet.
pub(crate) fn winzig(bild: &RgbImage, ziel: (u32, u32)) -> RgbImage {
    let (b, h) = (f64::from(bild.width()), f64::from(bild.height()));
    gerechnet(bild, [0.0, 0.0, b, h], ziel, FilterType::Bilinear)
}

/// Rechteckiger Teil des Fotos (x, y, Breite, Höhe in Punkten, auch Bruchteile) in neuer Größe.
pub(crate) fn teil(bild: &RgbImage, ausschnitt: [f64; 4], ziel: (u32, u32)) -> RgbImage {
    gerechnet(bild, ausschnitt, ziel, FilterType::Lanczos3)
}

fn gerechnet(
    bild: &RgbImage,
    [x, y, breite, hoehe]: [f64; 4],
    ziel: (u32, u32),
    filter: FilterType,
) -> RgbImage {
    let mut neu = RgbImage::new(ziel.0, ziel.1);
    let geklappt = (|| {
        // Nur für RGB übersetzen: Die allgemeine Fassung bringt alle Farbformate mit
        // und macht das Übersetzen dieses Pakets um Minuten langsamer.
        let von = TypedImageRef::<U8x3>::from_buffer(bild.width(), bild.height(), bild).ok()?;
        let mut nach = TypedImage::<U8x3>::from_buffer(ziel.0, ziel.1, &mut neu).ok()?;
        let art = ResizeOptions::new()
            .crop(x, y, breite, hoehe)
            .resize_alg(ResizeAlg::Convolution(filter));
        Resizer::new().resize_typed(&von, &mut nach, &art).ok()
    })();
    if geklappt.is_some() {
        return neu;
    }
    let ganz = |wert: f64, hoechstens: u32| (wert.round() as u32).min(hoechstens);
    let links = ganz(x, bild.width().saturating_sub(1));
    let oben = ganz(y, bild.height().saturating_sub(1));
    let b = ganz(breite, bild.width() - links).max(1);
    let h = ganz(hoehe, bild.height() - oben).max(1);
    let ausschnitt = imageops::crop_imm(bild, links, oben, b, h).to_image();
    imageops::resize(&ausschnitt, ziel.0, ziel.1, imageops::FilterType::Triangle)
}
