//! Gesetzten Text ins Bild malen.

use std::cell::RefCell;

use image::RgbImage;
use kern::auswahl::{Farbe, Hintergrund};
use rayon::prelude::*;
use swash::FontRef;
use swash::scale::image::{Content, Image};
use swash::scale::{Render, ScaleContext, Source, StrikeWith};
use swash::zeno::Vector;

use super::Satz;
use super::umbruch::Lauf;
use super::weich::Weich;

/// So viel wird künstlich fette Schrift auf jeder Seite dicker, wie im Browser.
const FETTER: f32 = 1.0 / 64.0;
/// Ecken des Kastens, als Vielfaches der Schriftgröße
const ECKE: f32 = 0.5;
/// So viele Punkte werden in einem Zug mit der Unschärfe gemischt.
const BLOCK: usize = 64;

thread_local! {
    static STIFT: RefCell<ScaleContext> = RefCell::new(ScaleContext::new());
}

/// Ausschnitt des Bildes in Punkten.
#[derive(Clone, Copy)]
struct Feld {
    x: usize,
    y: usize,
    breite: usize,
    hoehe: usize,
}

impl Satz {
    /// Malt Hintergrund und Text. Das Bild hat das Seitenverhältnis, für das gesetzt wurde.
    pub fn zeichnen(&self, bild: &mut RgbImage) {
        if bild.width() == 0 || bild.height() == 0 {
            return;
        }
        let punkte = bild.width() as f32 / self.bild[0];
        self.hintergrund(bild, punkte);

        let schrift = self.groesse * punkte;
        let zeichen = self.zeichen(punkte);
        let staerke = f32::from(self.stil.staerke) / 100.0;
        // Verschiebung nach unten, Weite der Unschärfe, Deckkraft
        let schatten: &[[f32; 3]] = match self.stil.hintergrund {
            Hintergrund::Schatten => &[
                [0.06, 0.2 + staerke * 0.5, staerke],
                [0.0, 0.12, staerke * 0.7],
            ],
            Hintergrund::Unschaerfe => &[[0.0, 0.5, 0.35]],
            Hintergrund::Ohne | Hintergrund::Verlauf | Hintergrund::Kasten => &[],
        };
        let rand = (schrift * 1.2).ceil() as usize;
        let feld = self.feld(bild, punkte, rand);
        let deckung = deckung(&zeichen, feld);
        let schatten: Vec<_> = schatten
            .iter()
            .filter(|[_, _, staerke]| *staerke > 0.0)
            .map(|[unten, weite, staerke]| {
                let unten = unten * schrift;
                let ganz = unten.floor();
                let (ganz, teil) = (ganz as usize, unten - ganz);
                let zeile = |y: Option<usize>| {
                    let ab = y? * feld.breite;
                    Some(&deckung[ab..ab + feld.breite])
                };
                // Bei CSS ist die Unschärfe doppelt so breit wie die Weite der Glockenkurve
                let weich = Weich::neu(feld.breite, feld.hoehe, weite * schrift / 2.0, |y| {
                    let hier = zeile(y.checked_sub(ganz));
                    let darueber = zeile(y.checked_sub(ganz + 1));
                    move |x| {
                        let an = |zeile: Option<&[f32]>| zeile.map_or(0.0, |zeile| zeile[x]);
                        [an(hier) * (1.0 - teil) + an(darueber) * teil]
                    }
                });
                (weich, *staerke)
            })
            .collect();
        let farbe = self.stil.farbe;
        zeilen(bild, feld, |y, punkte| {
            for (weich, staerke) in &schatten {
                let reihe = weich.reihe(y);
                for (x, punkt) in punkte.iter_mut().enumerate() {
                    mischen(punkt, [0; 3], reihe(x)[0] * staerke);
                }
            }
            for (punkt, deckung) in punkte.iter_mut().zip(&deckung[y * feld.breite..]) {
                mischen(punkt, farbe, *deckung);
            }
        });
        for z in zeichen.iter().filter(|z| z.bunt()) {
            z.auflegen(bild);
        }
    }

    /// Die Textbox mit etwas Rand für den Schatten, höchstens das ganze Bild.
    fn feld(&self, bild: &RgbImage, punkte: f32, rand: usize) -> Feld {
        let [x, y, breite, hoehe] = self.kasten;
        let (b, h) = (bild.width() as usize, bild.height() as usize);
        let [x, breite] = [x, breite].map(|w| w * self.bild[0] * punkte);
        let [y, hoehe] = [y, hoehe].map(|w| w * self.bild[1] * punkte);
        let links = (x as usize).saturating_sub(rand).min(b - 1);
        let oben = (y as usize).saturating_sub(rand).min(h - 1);
        Feld {
            x: links,
            y: oben,
            breite: ((x + breite).ceil() as usize + rand).min(b) - links,
            hoehe: ((y + hoehe).ceil() as usize + rand).min(h) - oben,
        }
    }

    fn zeichen(&self, punkte: f32) -> Vec<Zeichen> {
        let schrift = self.groesse * punkte;
        self.zeilen
            .par_iter()
            .flat_map_iter(|zeile| {
                let [x, y] = zeile.ort.map(|w| w * punkte);
                zeile
                    .zeile
                    .laeufe
                    .iter()
                    .flat_map(move |lauf| gemalt(lauf, schrift, [x, y], zeile.luft))
            })
            .collect()
    }

    fn hintergrund(&self, bild: &mut RgbImage, punkte: f32) {
        let staerke = f32::from(self.stil.staerke) / 100.0;
        let (breite, hoehe) = (bild.width() as usize, bild.height() as usize);
        let farbe = self.stil.hintergrundfarbe;
        match self.stil.hintergrund {
            Hintergrund::Ohne | Hintergrund::Schatten => {}
            Hintergrund::Verlauf => {
                let feld = self.verlaufsfeld(breite, hoehe);
                zeilen(bild, feld, |y, punkte| {
                    let deckung = self.verlauf((y + feld.y) as f32 + 0.5, hoehe as f32);
                    for punkt in punkte {
                        mischen(punkt, farbe, deckung * staerke);
                    }
                });
            }
            Hintergrund::Unschaerfe => {
                let weite = staerke * 3.5 * punkte;
                let feld = self.verlaufsfeld(breite, hoehe);
                if weite < 0.05 || feld.hoehe == 0 {
                    return;
                }
                // Was knapp daneben liegt, fließt mit ein
                let rand = (weite * 3.0).ceil() as usize;
                let oben = feld.y.saturating_sub(rand);
                let unten = (feld.y + feld.hoehe + rand).min(hoehe);
                let daten = bild.as_raw().as_chunks::<3>().0;
                let weich = Weich::neu(breite, unten - oben, weite, |y| {
                    let reihe = &daten[(y + oben) * breite..][..breite];
                    move |x| reihe[x].map(f32::from)
                });
                zeilen(bild, feld, |y, punkte| {
                    let deckung = self.verlauf((y + feld.y) as f32 + 0.5, hoehe as f32);
                    let reihe = weich.reihe(y + feld.y - oben);
                    // Erst alle Farben eines Blocks holen, dann mischen: So rechnet der Prozessor
                    // mehrere Werte auf einmal
                    let mut farben = [[0.0; 3]; BLOCK];
                    for (i, block) in punkte.chunks_mut(BLOCK).enumerate() {
                        for (j, farbe) in farben[..block.len()].iter_mut().enumerate() {
                            *farbe = reihe(i * BLOCK + j);
                        }
                        let werte = block.as_flattened_mut().iter_mut();
                        for (wert, neu) in werte.zip(farben.as_flattened()) {
                            *wert = gemischt(*wert, *neu, deckung);
                        }
                    }
                });
            }
            Hintergrund::Kasten => {
                let polster = super::polster(&self.stil, self.groesse);
                let [x, y, b, h] = self.innen;
                let halb = [b / 2.0 + polster[0], h / 2.0 + polster[1]].map(|w| w * punkte);
                let mitte = [x + b / 2.0, y + h / 2.0].map(|w| w * punkte);
                let ecke = (ECKE * self.groesse * punkte).min(halb[0]).min(halb[1]);
                let feld = self.feld(bild, punkte, 1);
                zeilen(bild, feld, |y, punkte| {
                    let dy = ((y + feld.y) as f32 + 0.5 - mitte[1]).abs() - halb[1] + ecke;
                    for (x, punkt) in punkte.iter_mut().enumerate() {
                        let dx = ((x + feld.x) as f32 + 0.5 - mitte[0]).abs() - halb[0] + ecke;
                        let abstand = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - ecke;
                        mischen(punkt, farbe, (0.5 - abstand).clamp(0.0, 1.0) * staerke);
                    }
                });
            }
        }
    }

    /// Zeilen des Bildes, in denen der Verlauf zu sehen ist.
    fn verlaufsfeld(&self, breite: usize, hoehe: usize) -> Feld {
        let weit = f32::from(self.stil.hoehe) / 100.0 * hoehe as f32;
        let ganz = hoehe as f32;
        let (oben, unten) = match self.platz[1] {
            y if y < 0.34 => (0.0, weit),
            y if y > 0.66 => (ganz - weit, ganz),
            _ => ((ganz - weit) / 2.0, (ganz + weit) / 2.0),
        };
        let oben = oben.max(0.0) as usize;
        Feld {
            x: 0,
            y: oben,
            breite,
            hoehe: (unten.ceil() as usize).min(hoehe) - oben,
        }
    }

    /// Wie stark das Bild in dieser Höhe weichgezeichnet ist, 0 bis 1.
    pub(super) fn weichgezeichnet(&self, y: f32, hoehe: f32) -> f32 {
        self.verlauf(y, hoehe).clamp(0.0, 1.0)
    }

    /// Deckkraft des Verlaufs in einer Höhe: am Rand voll, nach der Hälfte noch 55 %.
    /// In der Mitte des Bildes fällt er nach beiden Seiten gerade ab.
    fn verlauf(&self, y: f32, hoehe: f32) -> f32 {
        let weit = f32::from(self.stil.hoehe) / 100.0;
        let ort = y / hoehe;
        let vom_rand = match self.platz[1] {
            y if y < 0.34 => ort,
            y if y > 0.66 => 1.0 - ort,
            _ => return (1.0 - (ort - 0.5).abs() / (weit / 2.0).max(1e-6)).max(0.0),
        };
        let t = vom_rand / weit.max(1e-6);
        if t < 0.5 {
            1.0 - 0.9 * t
        } else {
            (1.1 * (1.0 - t)).max(0.0)
        }
    }
}

/// Ein gemalter Buchstabe und sein Platz im Bild.
struct Zeichen {
    bild: Image,
    x: i32,
    y: i32,
}

impl Zeichen {
    fn bunt(&self) -> bool {
        self.bild.content == Content::Color
    }

    fn auflegen(&self, ziel: &mut RgbImage) {
        let breite = self.bild.placement.width.max(1) as usize;
        for (j, reihe) in self.bild.data.chunks_exact(breite * 4).enumerate() {
            for (i, [r, g, b, a]) in reihe.as_chunks::<4>().0.iter().enumerate() {
                let (Ok(x), Ok(y)) = (
                    u32::try_from(self.x + i as i32),
                    u32::try_from(self.y + j as i32),
                ) else {
                    continue;
                };
                if let Some(punkt) = ziel.get_pixel_mut_checked(x, y) {
                    mischen(&mut punkt.0, [*r, *g, *b], f32::from(*a) / 255.0);
                }
            }
        }
    }
}

fn gemalt(lauf: &Lauf, schrift: f32, [x, y]: [f32; 2], luft: f32) -> Vec<Zeichen> {
    let Some(art) = FontRef::from_index(lauf.schrift.data.data(), lauf.schrift.index as usize)
    else {
        return Vec::new();
    };
    STIFT.with_borrow_mut(|stift| {
        let mut maler = stift
            .builder(art)
            .size(schrift)
            .normalized_coords(&lauf.achsen)
            .build();
        let dicker = if lauf.fetter { FETTER * schrift } else { 0.0 };
        lauf.zeichen
            .iter()
            .filter_map(|z| {
                let x = x + (z.ort[0] + luft * z.luecken as f32) * schrift - dicker;
                let y = y + z.ort[1] * schrift + dicker;
                let bild = Render::new(&[
                    Source::ColorOutline(0),
                    Source::ColorBitmap(StrikeWith::BestFit),
                    Source::Outline,
                ])
                .embolden(dicker)
                .offset(Vector::new(x - x.floor(), y.ceil() - y))
                .render(&mut maler, z.nummer)?;
                Some(Zeichen {
                    x: x.floor() as i32 + bild.placement.left,
                    y: y.ceil() as i32 - bild.placement.top,
                    bild,
                })
            })
            .collect()
    })
}

/// Wie stark die Schrift jeden Punkt des Feldes bedeckt, 0 bis 1.
fn deckung(zeichen: &[Zeichen], feld: Feld) -> Vec<f32> {
    let mut deckung = vec![0.0_f32; feld.breite * feld.hoehe];
    for z in zeichen {
        let breite = z.bild.placement.width.max(1) as usize;
        let je = if z.bunt() { 4 } else { 1 };
        for (j, reihe) in z.bild.data.chunks_exact(breite * je).enumerate() {
            let y = z.y + j as i32 - feld.y as i32;
            if y < 0 || y >= feld.hoehe as i32 {
                continue;
            }
            let zeile = &mut deckung[y as usize * feld.breite..][..feld.breite];
            for (i, wert) in reihe.iter().skip(je - 1).step_by(je).enumerate() {
                let x = z.x + i as i32 - feld.x as i32;
                if let Some(ziel) = usize::try_from(x).ok().and_then(|x| zeile.get_mut(x)) {
                    *ziel = ziel.max(f32::from(*wert) / 255.0);
                }
            }
        }
    }
    deckung
}

/// Ruft `malen` für jede Zeile des Feldes auf.
fn zeilen(bild: &mut RgbImage, feld: Feld, malen: impl Fn(usize, &mut [[u8; 3]]) + Sync) {
    let reihe = bild.width() as usize * 3;
    bild.par_chunks_mut(reihe)
        .skip(feld.y)
        .take(feld.hoehe)
        .enumerate()
        .for_each(|(y, zeile)| {
            let punkte = zeile.as_chunks_mut::<3>().0;
            malen(y, &mut punkte[feld.x..feld.x + feld.breite]);
        });
}

fn mischen(punkt: &mut [u8; 3], farbe: Farbe, deckung: f32) {
    if deckung > 0.0 {
        for (wert, neu) in punkt.iter_mut().zip(farbe) {
            *wert = gemischt(*wert, f32::from(neu), deckung);
        }
    }
}

/// `neu` liegt zwischen 0 und 255, `deckung` zwischen 0 und 1.
fn gemischt(alt: u8, neu: f32, deckung: f32) -> u8 {
    let alt = f32::from(alt);
    abgeschnitten(alt + (neu - alt) * deckung + 0.5)
}

/// Dasselbe wie `wert as u8` für 0 bis unter 256. Mit `as` rechnet der Prozessor jeden Wert
/// einzeln, so mehrere auf einmal.
fn abgeschnitten(wert: f32) -> u8 {
    // Ab hier gibt es keine Nachkommastellen mehr, die Ganzzahl steht in den unteren Bits
    const GANZ: f32 = 8_388_608.0;
    let gerundet = wert + GANZ;
    let zu_viel = u32::from(gerundet - GANZ > wert);
    gerundet.to_bits().wrapping_sub(zu_viel) as u8
}

#[cfg(test)]
mod tests {
    use image::Rgb;
    use kern::auswahl::TextStil;

    use super::super::setzen;
    use super::*;

    #[test]
    fn abgeschnitten_wie_umgewandelt() {
        // Jede Zahl von 0,25 bis unter 256. Beim Mischen kommt mindestens 0,5 heraus.
        let falsch = (0.25_f32.to_bits()..256.0_f32.to_bits())
            .into_par_iter()
            .map(f32::from_bits)
            .find_any(|wert| abgeschnitten(*wert) != *wert as u8);
        assert_eq!(falsch, None);
    }

    /// Der unscharfe Hintergrund, jeder Punkt für sich gemischt.
    fn einzeln(satz: &Satz, bild: &mut RgbImage, punkte: f32) {
        let (breite, hoehe) = (bild.width() as usize, bild.height() as usize);
        let weite = f32::from(satz.stil.staerke) / 100.0 * 3.5 * punkte;
        let feld = satz.verlaufsfeld(breite, hoehe);
        if weite < 0.05 || feld.hoehe == 0 {
            return;
        }
        let rand = (weite * 3.0).ceil() as usize;
        let oben = feld.y.saturating_sub(rand);
        let unten = (feld.y + feld.hoehe + rand).min(hoehe);
        let foto = bild.clone();
        let weich = Weich::neu(breite, unten - oben, weite, |y| {
            let foto = &foto;
            move |x| foto.get_pixel(x as u32, (y + oben) as u32).0.map(f32::from)
        });
        for y in feld.y..feld.y + feld.hoehe {
            let deckung = satz.verlauf(y as f32 + 0.5, hoehe as f32);
            let reihe = weich.reihe(y - oben);
            for x in 0..breite {
                let punkt = &mut bild.get_pixel_mut(x as u32, y as u32).0;
                for (wert, neu) in punkt.iter_mut().zip(reihe(x)) {
                    let alt = f32::from(*wert);
                    *wert = (alt + (neu - alt) * deckung + 0.5) as u8;
                }
            }
        }
    }

    #[test]
    fn unschaerfe_wie_einzeln_gemischt() {
        // Schmaler als ein Block, genau einer, knapp daneben und mehrere
        for (breite, hoehe) in [(1, 1), (7, 40), (64, 48), (65, 90), (331, 217), (640, 360)] {
            // Harte Kanten, dazu ganz Schwarz und ganz Weiß
            let foto = RgbImage::from_fn(breite, hoehe, |x, y| {
                let bunt = [(x * 7 + y * 3) % 256, x * y % 256, 255 - y % 256];
                Rgb(match (x / 9 + y / 5) % 3 {
                    0 => [0; 3],
                    1 => [255; 3],
                    _ => bunt.map(|wert| wert as u8),
                })
            });
            for platz in [[0.0, 0.0], [0.5, 0.5], [1.0, 1.0]] {
                for (staerke, weit) in [(0, 40), (1, 100), (20, 13), (60, 40), (100, 100), (60, 0)]
                {
                    let stil = TextStil {
                        hintergrund: Hintergrund::Unschaerfe,
                        staerke,
                        hoehe: weit,
                        ..TextStil::default()
                    };
                    let satz = setzen("Am Meer", &stil, platz, breite as f32 / hoehe as f32);
                    let (mut ist, mut soll) = (foto.clone(), foto.clone());
                    let punkte = breite as f32 / satz.bild[0];
                    satz.hintergrund(&mut ist, punkte);
                    einzeln(&satz, &mut soll, punkte);
                    let fall = format!("{breite} x {hoehe}, {platz:?}, {staerke} %, {weit} %");
                    assert!(ist == soll, "{fall}");
                    let sichtbar = staerke == 60 && weit == 40 && breite > 64;
                    assert!(!sichtbar || ist != foto, "{fall}: nichts zu sehen");
                }
            }
        }
    }
}
