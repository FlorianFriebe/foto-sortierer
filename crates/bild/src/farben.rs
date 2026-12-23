//! Rechnet fremde Farbprofile nach sRGB um.

use moxcms::{ColorProfile, DataColorSpace, Layout, TransformOptions};
use rayon::prelude::*;

/// Woher die Farbwerte stammen, wenn sie nicht schon sRGB sind.
pub(crate) enum Quelle<'a> {
    Profil(&'a [u8]),
    AdobeRgb,
}

/// Rechnet RGB-Werte an Ort und Stelle um. Mit einem unlesbaren Profil bleiben sie, wie sie sind:
/// Leicht falsche Farben sind besser als kein Foto.
pub(crate) fn nach_srgb(rgb: &mut [u8], breite: usize, quelle: &Quelle) {
    let profil = match quelle {
        Quelle::Profil(daten) => match ColorProfile::new_from_slice(daten) {
            Ok(profil) => profil,
            Err(_) => return,
        },
        Quelle::AdobeRgb => ColorProfile::new_adobe_rgb(),
    };
    let grau = match profil.color_space {
        DataColorSpace::Rgb => false,
        DataColorSpace::Gray => true,
        // CMYK hat der Leser schon nach RGB gebracht
        _ => return,
    };
    let von = if grau { Layout::Gray } else { Layout::Rgb };
    let Ok(weg) = profil.create_transform_8bit(
        von,
        &ColorProfile::new_srgb(),
        Layout::Rgb,
        TransformOptions::default(),
    ) else {
        return;
    };
    if breite == 0 || ist_srgb(&*weg, grau) {
        return;
    }
    rgb.par_chunks_mut(breite * 3 * 16).for_each_init(
        || vec![0; breite * 3 * 16],
        |puffer, streifen| {
            puffer[..streifen.len()].copy_from_slice(streifen);
            // Geht die Rechnung nicht auf, bleiben die alten Werte stehen
            if !umrechnen(&*weg, grau, &puffer[..streifen.len()], streifen) {
                streifen.copy_from_slice(&puffer[..streifen.len()]);
            }
        },
    );
}

type Weg = dyn moxcms::TransformExecutor<u8> + Send + Sync;

fn umrechnen(weg: &Weg, grau: bool, von: &[u8], nach: &mut [u8]) -> bool {
    if grau {
        let werte: Vec<u8> = von.iter().step_by(3).copied().collect();
        weg.transform(&werte, nach).is_ok()
    } else {
        weg.transform(von, nach).is_ok()
    }
}

/// Die meisten Profile beschreiben sRGB selbst. Dann bleibt das Foto unberührt.
fn ist_srgb(weg: &Weg, grau: bool) -> bool {
    let stufen = [0u8, 32, 64, 128, 192, 255];
    let mut probe = Vec::new();
    for r in stufen {
        for g in stufen {
            for b in stufen {
                probe.extend(if grau { [r, r, r] } else { [r, g, b] });
            }
        }
    }
    let mut ergebnis = vec![0; probe.len()];
    umrechnen(weg, grau, &probe, &mut ergebnis)
        && probe
            .iter()
            .zip(&ergebnis)
            .all(|(a, b)| a.abs_diff(*b) <= 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eigenes_profil_gilt_als_srgb() {
        let profil = ColorProfile::new_srgb().encode().unwrap();
        let profil = ColorProfile::new_from_slice(&profil).unwrap();
        let ziel = ColorProfile::new_srgb();
        let uhr = std::time::Instant::now();
        let weg = profil
            .create_transform_8bit(Layout::Rgb, &ziel, Layout::Rgb, TransformOptions::default())
            .unwrap();
        println!("{:?}", uhr.elapsed());
        assert!(ist_srgb(&*weg, false));
        println!("{:?}", uhr.elapsed());
    }
}
