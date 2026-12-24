//! Datum, Ort und Notiz ins Bild setzen, nach den Formeln des Prototyps (`textH`, `passT`).
//!
//! Gerechnet wird in Hundertsteln der kurzen Bildseite. So steht der Text in der kleinen Vorschau
//! genauso wie in der fertigen Datei.

mod auflage;
mod inhalt;
mod umbruch;
mod weich;
mod zeichnen;

pub use inhalt::{Angaben, datum, inhalt};
pub use umbruch::schriftdatei;

use kern::auswahl::{Ausrichtung, Farbe, Hintergrund, TextEinst, TextStil, Umbruch};
use umbruch::{Gemessen, ZEILE, Zeile};

/// Schriftgröße bei 100 %
const SCHRIFT: f32 = 4.4;
/// Abstand vom Rand der Textbox bis zum Text, quer und hoch
const ABSTAND: [f32; 2] = [4.0, 3.5];
/// Das Gleiche im Kasten zusätzlich, als Vielfaches der Schriftgröße
const POLSTER: [f32; 2] = [0.8, 0.45];
/// Kleiner wird die Schrift nie, wenn der Text nicht ins Bild passt
const KLEINSTE: f32 = 0.01;

/// Gesetzter Text, unabhängig von der Bildgröße.
#[derive(Debug, Clone)]
pub struct Satz {
    /// Textbox als Anteil am Bild: links, oben, Breite, Höhe. Zum Ziehen und für die Griffe.
    pub kasten: [f32; 4],
    /// Schriftgröße, wie sie im Bild steht. Kleiner als eingestellt, wenn der Text sonst nicht passt.
    pub groesse: f32,
    /// Größe des Bildes und der Textbox in Hundertsteln der kurzen Seite
    bild: [f32; 2],
    innen: [f32; 4],
    zeilen: Vec<Gesetzt>,
    platz: [f32; 2],
    stil: TextStil,
}

/// Eine Zeile am Platz: links, Grundlinie.
#[derive(Debug, Clone)]
struct Gesetzt {
    zeile: Zeile,
    ort: [f32; 2],
    /// Was der Blocksatz zu jedem Leerzeichen dazugibt, als Vielfaches der Schriftgröße
    luft: f32,
}

/// Maße bei einer bestimmten Schriftgröße.
struct Masse {
    zeilen: Vec<(String, bool)>,
    /// Breite für den Text
    breite: f32,
    kasten: [f32; 2],
}

/// Der Text eines Fotos, fertig gesetzt. Ein eigener Stil des Ordners und ein eigener Platz des
/// Fotos gehen vor. `None`, wenn nichts im Bild stehen soll.
pub fn fuer_foto(
    einst: &TextEinst,
    ordnerstil: Option<&TextStil>,
    eigener_platz: Option<[f32; 2]>,
    angaben: &Angaben,
    verhaeltnis: f32,
) -> Option<Satz> {
    let stil = ordnerstil.unwrap_or(&einst.stil);
    let text = inhalt(einst, stil, angaben)?;
    let platz = eigener_platz.unwrap_or(einst.platz);
    Some(setzen(&text, stil, platz, verhaeltnis))
}

/// Setzt `text` in ein Bild mit dem Seitenverhältnis `verhaeltnis` (Breite durch Höhe).
/// Passt er nicht hinein, wird die Schrift kleiner.
pub fn setzen(text: &str, stil: &TextStil, platz: [f32; 2], verhaeltnis: f32) -> Satz {
    let bild = [100.0 * verhaeltnis.max(1.0), 100.0 / verhaeltnis.min(1.0)];
    let platz = platz.map(|p| p.clamp(0.0, 1.0));
    let gemessen = Gemessen::neu(text, stil.schriftart, stil.umbruch);
    let gewuenscht = SCHRIFT * f32::from(stil.groesse) / 100.0;
    let mut groesse = gewuenscht;
    let mut masse = messen(&gemessen, stil, bild, groesse);
    if stil.umbruch == Umbruch::NurBeiEnter {
        for _ in 0..4 {
            if masse.kasten[0] <= bild[0] {
                break;
            }
            groesse *= bild[0] / masse.kasten[0] * 0.98;
            masse = messen(&gemessen, stil, bild, groesse);
        }
    }
    if !passt(&masse, bild) {
        let (mut klein, mut gross) = (KLEINSTE, groesse);
        while gross - klein > 0.01 {
            let mitte = f32::midpoint(klein, gross);
            if passt(&messen(&gemessen, stil, bild, mitte), bild) {
                klein = mitte;
            } else {
                gross = mitte;
            }
        }
        groesse = klein;
        masse = messen(&gemessen, stil, bild, groesse);
    }

    let [breite, hoehe] = masse.kasten;
    let links = platz[0] * (bild[0] - breite);
    let oben = platz[1] * (bild[1] - hoehe);
    let polster = polster(stil, groesse);
    let innen = [
        links + ABSTAND[0] + polster[0],
        oben + ABSTAND[1] + polster[1],
        masse.breite,
        masse.zeilen.len() as f32 * ZEILE * groesse,
    ];
    let ausrichtung = stil.ausrichtung.unwrap_or(match platz[0] {
        x if x < 0.34 => Ausrichtung::Links,
        x if x > 0.66 => Ausrichtung::Rechts,
        _ => Ausrichtung::Mitte,
    });
    let zeilen = gemessen
        .setzen(masse.zeilen)
        .into_iter()
        .enumerate()
        .map(|(i, (zeile, ende))| {
            let frei = innen[2] - zeile.breite * groesse;
            let luecken = zeile.text.matches(' ').count();
            let (rechts, luft) = match ausrichtung {
                Ausrichtung::Links => (0.0, 0.0),
                Ausrichtung::Mitte => (frei / 2.0, 0.0),
                Ausrichtung::Rechts => (frei, 0.0),
                Ausrichtung::Block if ende || luecken == 0 => (0.0, 0.0),
                Ausrichtung::Block => (0.0, frei / groesse / luecken as f32),
            };
            let grundlinie = (i as f32 * ZEILE + gemessen.grundlinie) * groesse;
            Gesetzt {
                ort: [innen[0] + rechts, innen[1] + grundlinie],
                zeile,
                luft,
            }
        })
        .collect();
    Satz {
        kasten: [
            links / bild[0],
            oben / bild[1],
            breite / bild[0],
            hoehe / bild[1],
        ],
        groesse,
        bild,
        innen,
        zeilen,
        platz,
        stil: stil.clone(),
    }
}

impl Satz {
    /// Die Zeilen, wie sie im Bild stehen, mit Trennstrichen.
    pub fn zeilen(&self) -> impl Iterator<Item = &str> {
        self.zeilen.iter().map(|zeile| zeile.zeile.text.as_str())
    }

    /// Wo die Zeilen stehen, ohne den Rand der Textbox: links, oben, Breite, Höhe als Anteil am Bild.
    pub fn textfeld(&self) -> [f32; 4] {
        let ([x, y, breite, hoehe], [b, h]) = (self.innen, self.bild);
        [x / b, y / h, breite / b, hoehe / h]
    }

    pub fn farbe(&self) -> Farbe {
        self.stil.farbe
    }

    /// Ob die Schrift kleiner werden musste, damit alles ins Bild passt.
    pub fn verkleinert(&self) -> bool {
        self.groesse < SCHRIFT * f32::from(self.stil.groesse) / 100.0 - 0.001
    }
}

fn polster(stil: &TextStil, groesse: f32) -> [f32; 2] {
    if stil.hintergrund == Hintergrund::Kasten {
        POLSTER.map(|p| p * groesse)
    } else {
        [0.0; 2]
    }
}

fn messen(gemessen: &Gemessen, stil: &TextStil, bild: [f32; 2], groesse: f32) -> Masse {
    let polster = polster(stil, groesse);
    let rand = [0, 1].map(|i| 2.0 * (ABSTAND[i] + polster[i]));
    let platz = if stil.umbruch == Umbruch::NurBeiEnter {
        f32::INFINITY
    } else {
        // Breiter als eingestellt nur, wenn sonst ein einzelner Buchstabe herausragt
        (bild[0] * f32::from(stil.breite) / 100.0 - rand[0]).max(gemessen.breitestes * groesse)
    };
    let zeilen = gemessen.zeilen(platz / groesse);
    let breite = platz.min(gemessen.laengster * groesse);
    let hoehe = zeilen.len() as f32 * ZEILE * groesse;
    Masse {
        zeilen,
        breite,
        kasten: [breite + rand[0], hoehe + rand[1]],
    }
}

fn passt(masse: &Masse, bild: [f32; 2]) -> bool {
    masse.kasten[0] <= bild[0] + 0.001 && masse.kasten[1] <= bild[1] + 0.001
}
