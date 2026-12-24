//! Licht: vier Regler und Automatik. Der Rechenweg steht im Bauplan, Abschnitt 3.

use image::RgbImage;
use kern::auswahl::Licht;
use rayon::prelude::*;

/// Reihen, die ein Faden am Stück rechnet.
const REIHEN: usize = 16;

/// Tonwerte, die „Automatisch“ auf Schwarz und Weiß zieht. Sie gelten für das ganze Foto,
/// damit sich das Licht beim Zuschneiden nicht ändert.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tonwerte {
    dunkel: f32,
    hell: f32,
}

impl Tonwerte {
    /// Lässt an beiden Enden ein halbes Prozent der Punkte außer Acht und bleibt behutsam:
    /// höchstens 1,6-fach gespreizt.
    pub fn aus(bild: &RgbImage) -> Self {
        let punkte = bild.width() as usize * bild.height() as usize;
        let mut anzahl = [0_u32; 256];
        for punkt in bild.pixels().step_by((punkte / 200_000).max(1)) {
            let [r, g, b] = punkt.0.map(u32::from);
            anzahl[((r * 299 + g * 587 + b * 114) / 1000) as usize] += 1;
        }
        let alle: u32 = anzahl.iter().sum();
        let grenze = |anteil: f32| {
            let mut bisher = 0;
            let ab = (alle as f32 * anteil) as u32;
            let stelle = anzahl.iter().position(|n| {
                bisher += n;
                bisher > ab
            });
            stelle.unwrap_or(255) as f32 / 255.0
        };
        let (mut dunkel, mut hell) = (grenze(0.005).min(0.25), grenze(0.995).max(0.75));
        if hell - dunkel < 1.0 / 1.6 {
            let mitte = (hell + dunkel) / 2.0;
            (dunkel, hell) = (mitte - 0.5 / 1.6, mitte + 0.5 / 1.6);
        }
        Self { dunkel, hell }
    }

    /// Wie [`Self::aus`], rechnet aber nur, wenn das Licht sie braucht.
    pub fn fuer(bild: &RgbImage, licht: &Licht) -> Self {
        if licht.automatisch {
            Self::aus(bild)
        } else {
            Self {
                dunkel: 0.0,
                hell: 1.0,
            }
        }
    }
}

/// Ändert das Licht an Ort und Stelle. `tonwerte` zählen nur bei „Automatisch“.
pub fn anwenden(bild: &mut RgbImage, licht: &Licht, tonwerte: Tonwerte) {
    let neutral = Licht {
        automatisch: licht.automatisch,
        ..Licht::default()
    };
    if *licht == neutral && !licht.automatisch || bild.width() == 0 {
        return;
    }
    let rechnung = Rechnung::neu(licht, tonwerte);
    let reihe = bild.width() as usize * 3;
    bild.par_chunks_mut(reihe * REIHEN).for_each(|streifen| {
        for punkt in streifen.as_chunks_mut::<3>().0 {
            *punkt = rechnung.punkt(*punkt);
        }
    });
}

/// Schreibt das Foto mit Licht nach `ziel`, vier Werte je Punkt und deckend. Das spart gegenüber
/// [`anwenden`] zwei Kopien.
///
/// # Panics
/// Wenn `ziel` nicht zur Größe des Fotos passt.
pub fn schreiben(foto: &RgbImage, licht: &Licht, ziel: &mut [u8]) {
    let punkte = foto.width() as usize * foto.height() as usize;
    assert_eq!(ziel.len(), punkte * 4, "Größe passt nicht");
    let rechnung = Rechnung::neu(licht, Tonwerte::fuer(foto, licht));
    let stueck = (foto.width() as usize * REIHEN).max(1);
    let von = foto.as_raw().par_chunks(stueck * 3);
    ziel.par_chunks_mut(stueck * 4)
        .zip(von)
        .for_each(|(ziel, von)| {
            let ziel = ziel.as_chunks_mut::<4>().0;
            for (ziel, punkt) in ziel.iter_mut().zip(von.as_chunks::<3>().0) {
                let [r, g, b] = rechnung.punkt(*punkt);
                *ziel = [r, g, b, 255];
            }
        });
}

struct Rechnung {
    tafeln: [[f32; 256]; 3],
    saettigung: f32,
}

impl Rechnung {
    fn neu(licht: &Licht, tonwerte: Tonwerte) -> Self {
        Self {
            tafeln: tafeln(licht, tonwerte),
            saettigung: 1.0 + f32::from(licht.saettigung) / 50.0,
        }
    }

    #[inline]
    fn punkt(&self, punkt: [u8; 3]) -> [u8; 3] {
        let r = self.tafeln[0][usize::from(punkt[0])];
        let g = self.tafeln[1][usize::from(punkt[1])];
        let b = self.tafeln[2][usize::from(punkt[2])];
        let grau = 0.213 * r + 0.715 * g + 0.072 * b;
        // Die Umwandlung schneidet unter 0 und über 255 ab
        [r, g, b].map(|w| (grau + (w - grau) * self.saettigung + 0.5) as u8)
    }
}

/// Automatik, Wärme, Helligkeit und Kontrast hängen nur vom einzelnen Farbwert ab.
/// Werte von 0 bis 255, noch nicht gerundet.
fn tafeln(licht: &Licht, tonwerte: Tonwerte) -> [[f32; 256]; 3] {
    let t = f32::from(licht.waerme) / 50.0;
    let hell = 1.0 + f32::from(licht.hell) / 100.0;
    let kontrast = 1.0 + f32::from(licht.kontrast) / 100.0;
    let auf = |w: f32| w.clamp(0.0, 1.0);
    [1.0 + 0.2 * t, 1.0 + 0.03 * t, 1.0 - 0.24 * t].map(|waerme| {
        std::array::from_fn(|i| {
            let mut wert = i as f32 / 255.0;
            if licht.automatisch {
                wert = auf((wert - tonwerte.dunkel) / (tonwerte.hell - tonwerte.dunkel));
            }
            wert = auf(wert * waerme);
            wert = auf(wert * hell);
            wert = auf((wert - 0.5) * kontrast + 0.5);
            wert * 255.0
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    fn mit(licht: Licht, punkt: [u8; 3]) -> [u8; 3] {
        let mut bild = RgbImage::from_pixel(2, 2, Rgb(punkt));
        anwenden(
            &mut bild,
            &licht,
            Tonwerte {
                dunkel: 0.2,
                hell: 0.8,
            },
        );
        bild.get_pixel(1, 1).0
    }

    #[test]
    fn regler_nach_der_formel() {
        let l = Licht::default();
        let p = [100, 150, 200];
        assert_eq!(mit(l, p), p);
        assert_eq!(mit(Licht { hell: 50, ..l }, p), [150, 225, 255]);
        assert_eq!(mit(Licht { hell: -50, ..l }, p), [50, 75, 100]);
        assert_eq!(mit(Licht { waerme: 50, ..l }, p), [120, 155, 152]);
        assert_eq!(mit(Licht { waerme: -50, ..l }, p), [80, 146, 248]);
        // 127,5 bleibt stehen: 127,5 ± Abstand × 1,5
        assert_eq!(mit(Licht { kontrast: 50, ..l }, p), [86, 161, 236]);
        // ohne Sättigung bleibt das Grau 142,95
        assert_eq!(
            mit(
                Licht {
                    saettigung: -50,
                    ..l
                },
                p
            ),
            [143; 3]
        );
        assert_eq!(
            mit(
                Licht {
                    saettigung: 50,
                    ..l
                },
                p
            ),
            [57, 157, 255]
        );
        // 0,2 bis 0,8 wird auf den ganzen Bereich gezogen
        let auto = Licht {
            automatisch: true,
            ..l
        };
        assert_eq!(mit(auto, [51, 204, 128]), [0, 255, 128]);
    }

    #[test]
    fn automatik_bleibt_behutsam() {
        let flau = RgbImage::from_fn(256, 4, |x, _| Rgb([(110 + x / 8) as u8; 3]));
        let t = Tonwerte::aus(&flau);
        assert!((t.hell - t.dunkel - 1.0 / 1.6).abs() < 0.02 || t.hell - t.dunkel > 1.0 / 1.6);
        let voll = RgbImage::from_fn(256, 4, |x, _| Rgb([x as u8; 3]));
        let t = Tonwerte::aus(&voll);
        assert!(t.dunkel < 0.01 && t.hell > 0.99, "{t:?}");
    }

    #[test]
    fn schreiben_ergibt_dasselbe_wie_anwenden() {
        let foto = RgbImage::from_fn(37, 53, |x, y| Rgb([(x * 7) as u8, (y * 5) as u8, 90]));
        for automatisch in [false, true] {
            let licht = Licht {
                automatisch,
                hell: 12,
                kontrast: -20,
                waerme: 30,
                saettigung: -35,
            };
            let mut soll = foto.clone();
            anwenden(&mut soll, &licht, Tonwerte::aus(&foto));
            let mut ist = vec![0; 37 * 53 * 4];
            schreiben(&foto, &licht, &mut ist);
            for (ist, soll) in ist.as_chunks::<4>().0.iter().zip(soll.pixels()) {
                let [r, g, b] = soll.0;
                assert_eq!(*ist, [r, g, b, 255]);
            }
        }
    }
}
