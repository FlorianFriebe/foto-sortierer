//! Schlauer Ausschnitt: wohin der Rahmen gelegt wird, bevor jemand von Hand schiebt.

use image::RgbImage;

const SEITE: u32 = 160;
/// Luft um ein Gesicht, als Anteil seiner Größe je Seite.
const LUFT: f32 = 0.15;
/// Punkte, die nach Haut aussehen, zählen so viel wie eine kräftige Kante.
const HAUT: f32 = 0.6;
/// Je weiter weg von der Mitte, desto mehr muss dort zu sehen sein.
const MITTE: f32 = 0.25;

/// Lage eines Gesichts als Anteil an Breite und Höhe des Fotos.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gesicht {
    pub x: f32,
    pub y: f32,
    pub breite: f32,
    pub hoehe: f32,
}

/// Mitte des besten Ausschnitts (0 bis 1) mit dem Seitenverhältnis `verhaeltnis` bei Zoom 1.
///
/// Gesichter mit etwas Luft kommen ganz hinein, solange sie zusammen hineinpassen. Sonst
/// bleiben so viele wie möglich ganz. Im Übrigen zählen Kanten, Hauttöne und die Bildmitte.
pub fn ausschnitt(bild: &RgbImage, verhaeltnis: f32, gesichter: &[Gesicht]) -> [f32; 2] {
    let (b, h) = (bild.width() as f32, bild.height() as f32);
    let (quer, hoch) = interesse(bild);
    // Bei Zoom 1 lässt sich der Rahmen nur in einer Richtung schieben.
    if b / h > verhaeltnis {
        let strecken = strecken(gesichter, |g| (g.x, g.breite));
        [beste_mitte(&quer, h * verhaeltnis / b, &strecken), 0.5]
    } else {
        let strecken = strecken(gesichter, |g| (g.y, g.hoehe));
        [0.5, beste_mitte(&hoch, b / verhaeltnis / h, &strecken)]
    }
}

/// Anfang und Ende jedes Gesichts mit Luft, entlang der freien Richtung.
fn strecken(gesichter: &[Gesicht], seite: impl Fn(&Gesicht) -> (f32, f32)) -> Vec<[f32; 2]> {
    let strecke = |g| {
        let (ab, laenge) = seite(g);
        let luft = laenge * LUFT;
        [(ab - luft).max(0.0), (ab + laenge + luft).min(1.0)]
    };
    gesichter.iter().map(strecke).collect()
}

/// `fenster` ist die Länge des Ausschnitts als Anteil am Foto.
fn beste_mitte(profil: &[f32], fenster: f32, gesichter: &[[f32; 2]]) -> f32 {
    if fenster >= 0.999 {
        return 0.5;
    }
    let spielraum = 1.0 - fenster;
    let n = profil.len();
    let mut bis_hier = vec![0_f32; n + 1];
    for (i, wert) in profil.iter().enumerate() {
        bis_hier[i + 1] = bis_hier[i] + wert;
    }
    let summe = bis_hier[n].max(1e-6);
    let bis = |ort: f32| bis_hier[((ort * n as f32).round() as usize).min(n)];

    // Alle Schritte, dazu genau die Stellen, an denen ein Gesicht gerade noch hineinpasst
    let raster = (0..=n).map(|i| i as f32 / n as f32 * spielraum);
    let an_gesichtern = gesichter.iter().flat_map(|g| [g[0], g[1] - fenster]);
    let mut bestes = (f32::MIN, f32::MIN, spielraum / 2.0);
    for ab in std::iter::once(spielraum / 2.0)
        .chain(raster)
        .chain(an_gesichtern)
        .map(|ab| ab.clamp(0.0, spielraum))
    {
        let schutz: f32 = gesichter.iter().map(|g| schutz(g, ab, fenster)).sum();
        let inhalt = (bis(ab + fenster) - bis(ab)) / summe;
        let wert = inhalt - (ab + fenster / 2.0 - 0.5).abs() * MITTE;
        if schutz > bestes.0 + 1e-4 || (schutz > bestes.0 - 1e-4 && wert > bestes.1) {
            bestes = (schutz.max(bestes.0), wert, ab);
        }
    }
    bestes.2 + fenster / 2.0
}

/// Ganz im Ausschnitt zählt ein Gesicht nach seiner Größe, angeschnitten zählt es dagegen.
fn schutz([von, bis]: &[f32; 2], ab: f32, fenster: f32) -> f32 {
    const RUNDUNG: f32 = 1e-5;
    let groesse = bis - von;
    if *von >= ab - RUNDUNG && *bis <= ab + fenster + RUNDUNG {
        groesse
    } else if *bis <= ab + RUNDUNG || *von >= ab + fenster - RUNDUNG {
        0.0
    } else {
        -groesse
    }
}

/// Wie viel in jeder Spalte und jeder Zeile zu sehen ist.
fn interesse(bild: &RgbImage) -> (Vec<f32>, Vec<f32>) {
    let bild = super::klein(bild, SEITE);
    let (b, h) = bild.dimensions();
    let mut spalten = vec![0_f32; b as usize];
    let mut zeilen = vec![0_f32; h as usize];
    let hell = |x, y| super::helligkeit(bild.get_pixel(x, y).0) / 255.0;
    for y in 1..h.saturating_sub(1) {
        for x in 1..b.saturating_sub(1) {
            let quer = hell(x + 1, y) - hell(x - 1, y);
            let hoch = hell(x, y + 1) - hell(x, y - 1);
            let mut wert = quer.hypot(hoch);
            if haut(bild.get_pixel(x, y).0) {
                wert += HAUT;
            }
            // Köpfe sitzen meist oben
            wert *= 1.15 - 0.3 * y as f32 / h as f32;
            spalten[x as usize] += wert;
            zeilen[y as usize] += wert;
        }
    }
    (spalten, zeilen)
}

fn haut(punkt: [u8; 3]) -> bool {
    let [r, g, b] = punkt.map(f32::from);
    let cb = 128.0 - 0.1687 * r - 0.3313 * g + 0.5 * b;
    let cr = 128.0 + 0.5 * r - 0.4187 * g - 0.0813 * b;
    r > 60.0 && (80.0..=125.0).contains(&cb) && (138.0..=170.0).contains(&cr)
}
