//! Vorschlag, um den Horizont gerade zu richten, aus dem Vorgänger übernommen.

use image::RgbImage;

const SEITE: u32 = 480;
/// Weiter gekippte Fotos sind meist Absicht.
const HOECHSTENS: f32 = 10.0;
/// Gesucht wird in Vierteln von einem Grad.
const SCHRITTE: usize = 81;
/// Darunter gilt das Foto schon als gerade.
const GERADE: f32 = 0.4;

struct Kante {
    x: f32,
    y: f32,
    staerke: f32,
    waagrecht: bool,
}

/// Um wie viel Grad im Uhrzeigersinn das Foto gedreht werden sollte, höchstens ±10.
/// `Some(0.0)` heißt „ist schon gerade“, `None` „kein klarer Horizont“.
pub fn horizont(bild: &RgbImage) -> Option<f32> {
    let bild = super::klein(bild, SEITE);
    let (b, h) = (bild.width() as usize, bild.height() as usize);
    let kanten = kanten(&bild);
    if kanten.len() < 50 {
        return None;
    }
    // Für jeden Winkel die Kanten auf Linien schieben. Fallen sie genau übereinander,
    // wird die Verteilung spitz und die Summe der Quadrate hoch.
    let faecher = b + h * 2 + 2;
    let mut linien = vec![0_f32; faecher * 2];
    let punkte: Vec<f64> = (0..SCHRITTE)
        .map(|schritt| {
            let steigung = winkel(schritt).to_radians().tan();
            linien.fill(0.0);
            for k in &kanten {
                let (ort, ab) = if k.waagrecht {
                    (k.y - k.x * steigung + b as f32 * 0.2, 0)
                } else {
                    (k.x + k.y * steigung + h as f32 * 0.2, faecher)
                };
                let ort = ort.round();
                if ort >= 0.0 && (ort as usize) < faecher {
                    linien[ab + ort as usize] += k.staerke;
                }
            }
            linien.iter().map(|l| f64::from(*l).powi(2)).sum()
        })
        .collect();
    let (bester, spitze) = punkte
        .iter()
        .copied()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    let mut sortiert = punkte.clone();
    sortiert.sort_by(f64::total_cmp);
    let mitte = sortiert[SCHRITTE / 2];
    // Ganz am Rand läge die wahre Neigung vermutlich noch weiter außen
    let am_rand = bester == 0 || bester == SCHRITTE - 1;
    if mitte <= 0.0 || spitze / mitte < 1.25 || am_rand {
        return None;
    }
    let neigung = winkel(bester);
    Some(if neigung.abs() < GERADE {
        0.0
    } else {
        -neigung
    })
}

fn winkel(schritt: usize) -> f32 {
    schritt as f32 / 4.0 - HOECHSTENS
}

fn kanten(bild: &RgbImage) -> Vec<Kante> {
    let (b, h) = (bild.width() as usize, bild.height() as usize);
    let g: Vec<f32> = bild.pixels().map(|p| super::helligkeit(p.0)).collect();
    let mut kanten = Vec::new();
    for y in 1..h.saturating_sub(1) {
        for x in 1..b.saturating_sub(1) {
            let i = y * b + x;
            let quer = (g[i - b + 1] + 2.0 * g[i + 1] + g[i + b + 1])
                - (g[i - b - 1] + 2.0 * g[i - 1] + g[i + b - 1]);
            let hoch = (g[i + b - 1] + 2.0 * g[i + b] + g[i + b + 1])
                - (g[i - b - 1] + 2.0 * g[i - b] + g[i - b + 1]);
            let (quer, hoch) = (quer.abs(), hoch.abs());
            if quer.max(hoch) >= 60.0 {
                kanten.push(Kante {
                    x: x as f32,
                    y: y as f32,
                    staerke: quer.max(hoch),
                    waagrecht: hoch > quer,
                });
            }
        }
    }
    kanten
}
