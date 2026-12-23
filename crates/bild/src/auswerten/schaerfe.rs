//! Wie scharf ein Foto ist. Die Zahl taugt nur zum Vergleich ähnlicher Fotos:
//! Ein glatter Himmel ist auch gestochen scharf arm an Kanten.

use image::RgbImage;
use rayon::prelude::*;

/// Längere Seite, auf der gemessen wird. Größer muss das Foto dafür nicht geladen werden.
pub const SEITE: u32 = 1024;
/// Kacheln je Richtung. Gewertet wird das schärfste Viertel, damit ein
/// absichtlich unscharfer Hintergrund nicht als verwackelt gilt.
const KACHELN: usize = 8;
/// Unter diesem Anteil am schärfsten Foto der Gruppe gilt eines als verwackelt.
const VERWACKELT: f32 = 0.45;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Urteil {
    /// „Am schärfsten“
    AmSchaerfsten,
    /// ohne Hinweis
    Gut,
    /// „Leicht verwackelt“
    Verwackelt,
}

/// Streuung der Kanten in den schärfsten Teilen des Fotos.
///
/// Der Laplace-Filter wird nach vier Richtungen getrennt gerechnet: Wackeln verwischt meist nur
/// eine davon, die anderen bleiben scharf und würden es im gemeinsamen Wert verdecken.
pub fn schaerfe(bild: &RgbImage) -> f32 {
    let bild = super::klein(bild, SEITE);
    let (b, h) = (bild.width() as usize, bild.height() as usize);
    if b < 3 || h < 3 {
        return 0.0;
    }
    let grau: Vec<f32> = bild.pixels().map(|p| super::helligkeit(p.0)).collect();
    // Abstand zum Nachbarn: waagrecht, senkrecht, beide Schrägen
    let produkt: f64 = [1, b, b + 1, b - 1]
        .par_iter()
        .map(|schritt| schaerfste_teile(&grau, b, h, *schritt).max(0.01))
        .product();
    produkt.powf(0.25) as f32
}

fn schaerfste_teile(grau: &[f32], b: usize, h: usize, schritt: usize) -> f64 {
    // je Kachel: Summe, Summe der Quadrate, Anzahl
    let mut kacheln = [(0_f64, 0_f64, 0_u32); KACHELN * KACHELN];
    for y in 1..h - 1 {
        for x in 1..b - 1 {
            let i = y * b + x;
            let wert = f64::from(grau[i - schritt] + grau[i + schritt] - 2.0 * grau[i]);
            let kachel = &mut kacheln[y * KACHELN / h * KACHELN + x * KACHELN / b];
            kachel.0 += wert;
            kachel.1 += wert * wert;
            kachel.2 += 1;
        }
    }
    let mut streuung: Vec<f64> = kacheln
        .iter()
        .filter(|k| k.2 > 0)
        .map(|(summe, quadrate, anzahl)| {
            let anzahl = f64::from(*anzahl);
            quadrate / anzahl - (summe / anzahl).powi(2)
        })
        .collect();
    streuung.sort_by(|a, b| b.total_cmp(a));
    let viertel = streuung.len().div_ceil(4);
    streuung.iter().take(viertel).sum::<f64>() / viertel as f64
}

/// Vergleicht die Schärfe ähnlicher Fotos. Ein einzelnes Foto bekommt kein Urteil.
pub fn vergleichen(schaerfen: &[f32]) -> Vec<Urteil> {
    let bestes = schaerfen
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1).then(b.0.cmp(&a.0)));
    let Some((bestes, &hoechste)) = bestes.filter(|_| schaerfen.len() > 1) else {
        return vec![Urteil::Gut; schaerfen.len()];
    };
    let urteil = |(i, wert): (usize, &f32)| {
        if i == bestes {
            Urteil::AmSchaerfsten
        } else if *wert < hoechste * VERWACKELT {
            Urteil::Verwackelt
        } else {
            Urteil::Gut
        }
    };
    schaerfen.iter().enumerate().map(urteil).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urteil_nur_im_vergleich() {
        use Urteil::{AmSchaerfsten, Gut, Verwackelt};
        assert!(vergleichen(&[]).is_empty());
        assert_eq!(vergleichen(&[3.0]), [Gut]);
        assert_eq!(
            vergleichen(&[80.0, 100.0, 20.0]),
            [Gut, AmSchaerfsten, Verwackelt]
        );
        // Gleichstand: das erste
        assert_eq!(vergleichen(&[5.0, 5.0]), [AmSchaerfsten, Gut]);
    }
}
