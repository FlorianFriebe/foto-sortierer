//! Unschärfe nach Gauß. Große Weiten werden verkleinert gerechnet, das sieht man nicht.

use rayon::prelude::*;

/// Weichgezeichnete Fläche, je Punkt `N` Werte. Gelesen wird sie in der ursprünglichen Größe.
pub(super) struct Weich<const N: usize> {
    werte: Vec<[f32; N]>,
    breite: usize,
    hoehe: usize,
    teiler: usize,
    /// Zu jeder Spalte der ursprünglichen Fläche ihre Stelle in der kleinen
    spalten: Vec<Stelle>,
}

/// Die beiden Nachbarn in der kleinen Fläche und wie weit es zum zweiten ist.
type Stelle = (usize, usize, f32);

impl<const N: usize> Weich<N> {
    /// `reihe` liefert zu einer Zeile die Werte je Spalte.
    pub fn neu<R: Fn(usize) -> [f32; N]>(
        breite: usize,
        hoehe: usize,
        weite: f32,
        reihe: impl Fn(usize) -> R + Sync,
    ) -> Self {
        let teiler = ((weite / 1.5) as usize).clamp(1, 16);
        let (b, h) = (
            breite.div_ceil(teiler).max(1),
            hoehe.div_ceil(teiler).max(1),
        );
        let mut klein = vec![[0.0; N]; b * h];
        klein.par_chunks_mut(b).enumerate().for_each(|(j, ziel)| {
            let zeilen = j * teiler..((j + 1) * teiler).min(hoehe);
            let anzahl = (zeilen.len() * teiler) as f32;
            for y in zeilen {
                let werte = reihe(y);
                for (i, ziel) in ziel.iter_mut().enumerate() {
                    // Eigene Summe, sonst geht jeder Punkt einzeln in den Speicher
                    let mut summe = *ziel;
                    for x in i * teiler..(i + 1) * teiler {
                        plus(&mut summe, &werte(x.min(breite - 1)), 1.0);
                    }
                    *ziel = summe;
                }
            }
            for summe in ziel {
                *summe = summe.map(|wert| wert / anzahl);
            }
        });
        // Verkleinern und wieder Vergrößern macht selbst schon weich
        let k = teiler as f32;
        let rest = (weite * weite - (k * k - 1.0) / 12.0 - (k * k - 1.0) / 6.0).max(0.0);
        let kern = glocke(rest.sqrt() / k);
        Self {
            werte: hoch(&quer(&klein, b, &kern), b, &kern),
            breite: b,
            hoehe: h,
            teiler,
            spalten: (0..breite).map(|x| stelle(x, b, teiler)).collect(),
        }
    }

    /// Eine Reihe der ursprünglichen Fläche. Die Funktion liefert daraus die Werte je Spalte.
    pub fn reihe(&self, y: usize) -> impl Fn(usize) -> [f32; N] {
        let (oben, unten, v) = stelle(y, self.hoehe, self.teiler);
        let klein = |zeile: usize| &self.werte[zeile * self.breite..][..self.breite];
        let reihe: Vec<_> = klein(oben)
            .iter()
            .zip(klein(unten))
            .map(|(a, b)| zwischen(a, b, v))
            .collect();
        move |x| {
            let (links, rechts, u) = self.spalten[x];
            zwischen(&reihe[links], &reihe[rechts], u)
        }
    }
}

fn stelle(wert: usize, ende: usize, teiler: usize) -> Stelle {
    if teiler == 1 {
        return (wert, wert, 0.0);
    }
    let ort = ((wert as f32 + 0.5) * (1.0 / teiler as f32) - 0.5).max(0.0);
    let unten = (ort as usize).min(ende - 1);
    (unten, (unten + 1).min(ende - 1), ort - unten as f32)
}

fn zwischen<const N: usize>(a: &[f32; N], b: &[f32; N], t: f32) -> [f32; N] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

fn plus<const N: usize>(summe: &mut [f32; N], wert: &[f32; N], gewicht: f32) {
    summe
        .iter_mut()
        .zip(wert)
        .for_each(|(s, w)| *s += w * gewicht);
}

/// Gewichte einer Seite, die Mitte zuerst.
fn glocke(weite: f32) -> Vec<f32> {
    if weite < 0.05 {
        return vec![1.0];
    }
    let gewichte: Vec<_> = (0..=(weite * 3.0).ceil() as usize)
        .map(|i| (-0.5 * (i as f32 / weite).powi(2)).exp())
        .collect();
    let summe = 2.0 * gewichte.iter().sum::<f32>() - gewichte[0];
    gewichte.iter().map(|g| g / summe).collect()
}

fn quer<const N: usize>(daten: &[[f32; N]], breite: usize, kern: &[f32]) -> Vec<[f32; N]> {
    let mut neu = vec![[0.0; N]; daten.len()];
    neu.par_chunks_mut(breite)
        .zip(daten.par_chunks(breite))
        .for_each(|(ziel, reihe)| {
            for (x, summe) in ziel.iter_mut().enumerate() {
                plus(summe, &reihe[x], kern[0]);
                for (i, gewicht) in kern.iter().enumerate().skip(1) {
                    plus(summe, &reihe[x.saturating_sub(i)], *gewicht);
                    plus(summe, &reihe[(x + i).min(breite - 1)], *gewicht);
                }
            }
        });
    neu
}

fn hoch<const N: usize>(daten: &[[f32; N]], breite: usize, kern: &[f32]) -> Vec<[f32; N]> {
    let hoehe = daten.len() / breite;
    let mut neu = vec![[0.0; N]; daten.len()];
    neu.par_chunks_mut(breite)
        .enumerate()
        .for_each(|(y, ziel)| {
            let mut dazu = |zeile: usize, gewicht: f32| {
                let reihe = &daten[zeile * breite..(zeile + 1) * breite];
                ziel.iter_mut()
                    .zip(reihe)
                    .for_each(|(summe, wert)| plus(summe, wert, gewicht));
            };
            dazu(y, kern[0]);
            for (i, gewicht) in kern.iter().enumerate().skip(1) {
                dazu(y.saturating_sub(i), *gewicht);
                dazu((y + i).min(hoehe - 1), *gewicht);
            }
        });
    neu
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Derselbe Weg Punkt für Punkt, ohne Abkürzungen.
    fn einzeln<const N: usize>(
        [breite, hoehe]: [usize; 2],
        weite: f32,
        wert: impl Fn(usize, usize) -> [f32; N],
    ) -> Vec<[f32; N]> {
        let teiler = ((weite / 1.5) as usize).clamp(1, 16);
        let (b, h) = (breite.div_ceil(teiler), hoehe.div_ceil(teiler));
        let mut klein = vec![[0.0; N]; b * h];
        for (nummer, summe) in klein.iter_mut().enumerate() {
            let (i, j) = (nummer % b, nummer / b);
            let zeilen = j * teiler..((j + 1) * teiler).min(hoehe);
            let anzahl = (zeilen.len() * teiler) as f32;
            for y in zeilen {
                for x in i * teiler..(i + 1) * teiler {
                    plus(summe, &wert(x.min(breite - 1), y), 1.0);
                }
            }
            *summe = summe.map(|wert| wert / anzahl);
        }
        let k = teiler as f32;
        let rest = (weite * weite - (k * k - 1.0) / 12.0 - (k * k - 1.0) / 6.0).max(0.0);
        let kern = glocke(rest.sqrt() / k);
        let klein = hoch(&quer(&klein, b, &kern), b, &kern);
        let stelle = |wert: usize, ende: usize| {
            if teiler == 1 {
                return (wert, wert, 0.0);
            }
            let ort = ((wert as f32 + 0.5) * (1.0 / k) - 0.5).max(0.0);
            let unten = (ort as usize).min(ende - 1);
            (unten, (unten + 1).min(ende - 1), ort - unten as f32)
        };
        let punkt = |x, y| {
            let ((oben, unten, v), (links, rechts, u)) = (stelle(y, h), stelle(x, b));
            let hier = |x: usize| zwischen(&klein[oben * b + x], &klein[unten * b + x], v);
            zwischen(&hier(links), &hier(rechts), u)
        };
        (0..breite * hoehe)
            .map(|i| punkt(i % breite, i / breite))
            .collect()
    }

    fn vergleichen<const N: usize>(
        groesse: [usize; 2],
        weite: f32,
        wert: impl Fn(usize, usize) -> [f32; N] + Sync,
    ) {
        let [breite, hoehe] = groesse;
        let wert = &wert;
        let soll = einzeln(groesse, weite, wert);
        let weich = Weich::neu(breite, hoehe, weite, |y| move |x| wert(x, y));
        for (y, soll) in soll.chunks(breite).enumerate() {
            let reihe = weich.reihe(y);
            for (x, soll) in soll.iter().enumerate() {
                let gleich = reihe(x).map(f32::to_bits) == soll.map(f32::to_bits);
                assert!(gleich, "{groesse:?}, Weite {weite}, bei {x}, {y}");
            }
        }
    }

    #[test]
    fn auf_das_bit_wie_punkt_fuer_punkt() {
        for groesse in [[1, 1], [1, 50], [50, 1], [16, 16], [17, 31], [333, 97]] {
            // Ohne Verkleinern, dazwischen und mit dem größten Teiler
            for weite in [0.05, 1.4, 3.1, 7.7, 24.2, 80.0] {
                let bunt = |x: usize, y: usize| [x * 31 + y * 7, x * y, (x / 5 + y / 3) % 2 * 255];
                vergleichen(groesse, weite, |x, y| {
                    bunt(x, y).map(|wert| (wert % 256) as f32)
                });
                // Bei der Deckung der Schrift sind die Werte krumm
                vergleichen(groesse, weite, |x, y| {
                    [((x * 37 + y * 11) % 256) as f32 / 255.0]
                });
            }
        }
    }
}
