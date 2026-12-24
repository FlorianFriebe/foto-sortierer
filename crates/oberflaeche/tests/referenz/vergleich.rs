//! Vergleicht gezeichnete Bauteile mit der Vorlage.

use std::{fmt, path::Path};

use egui::{Color32, vec2};
use oberflaeche::kennung::Merkmal;
use serde::Deserialize;

/// Erlaubte Abweichung in Punkten, bei Breiten aus Schrift [`SCHRIFTBREITE`].
const LAGE: f32 = 2.0;
const SCHRIFTBREITE: f32 = 4.0;
/// Rundung beim Messen im Browser
const RUNDUNG: f32 = 0.05;
/// Weiter entfernt gilt ein Teil nicht mehr als dasselbe.
const WEIT: f32 = 60.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Art {
    Fehlt,
    Ueberzaehlig,
    Lage,
    Farbe,
    Ecken,
    Text,
}

#[derive(Clone, Debug)]
pub struct Abweichung {
    pub teil: String,
    pub art: Art,
    /// Wortlaut in der Vorlage, bei Überzähligem keiner
    pub text: Option<String>,
    pub satz: String,
    /// Stelle in der Vorlage, bei Überzähligem keine
    pub soll: Option<usize>,
    /// Stelle im Nachbau, bei Fehlendem keine
    pub ist: Option<usize>,
}

impl fmt::Display for Abweichung {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.teil, self.satz)
    }
}

pub fn vergleichen(soll: &[Merkmal], ist: &[Merkmal]) -> Vec<Abweichung> {
    let mut paare: Vec<(f32, usize, usize)> = Vec::new();
    for (s, vorlage) in soll.iter().enumerate() {
        for (i, nachbau) in ist.iter().enumerate() {
            if vorlage.teil != nachbau.teil {
                continue;
            }
            let mut weg = vorlage.lage.center().distance(nachbau.lage.center());
            if vorlage.text.is_none() {
                // Fotos liegen oft genau übereinander, dann entscheidet die Größe
                weg += (vorlage.lage.size() - nachbau.lage.size()).length() / 4.0;
            }
            let gleicher_text = wortlaut(vorlage) == wortlaut(nachbau);
            // Gleicher Text gehört zusammen, auch wenn ein anderer näher liegt
            if gleicher_text {
                paare.push((weg, s, i));
            } else if weg <= WEIT {
                paare.push((weg + 10_000.0, s, i));
            }
        }
    }
    paare.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut soll_frei = vec![true; soll.len()];
    let mut ist_frei = vec![true; ist.len()];
    let mut aus = Vec::new();
    for (_, s, i) in paare {
        if soll_frei[s] && ist_frei[i] {
            (soll_frei[s], ist_frei[i]) = (false, false);
            let ab = aus.len();
            paar_pruefen(&soll[s], &ist[i], &mut aus);
            for a in &mut aus[ab..] {
                (a.soll, a.ist) = (Some(s), Some(i));
            }
        }
    }
    let offen = |teile: &[Merkmal], frei: Vec<bool>, art: Art, wort: &str| -> Vec<Abweichung> {
        teile
            .iter()
            .enumerate()
            .zip(frei)
            .filter(|(_, frei)| *frei)
            .map(|((stelle, m), _)| Abweichung {
                soll: (art == Art::Fehlt).then_some(stelle),
                ist: (art == Art::Ueberzaehlig).then_some(stelle),
                teil: m.teil.clone(),
                art,
                text: (art == Art::Fehlt)
                    .then(|| wortlaut(m).map(str::to_owned))
                    .flatten(),
                satz: format!(
                    "{wort} bei {:.0}, {:.0}{}",
                    m.lage.min.x,
                    m.lage.min.y,
                    wortlaut(m).map_or(String::new(), |t| format!(" „{t}“"))
                ),
            })
            .collect()
    };
    aus.extend(offen(soll, soll_frei, Art::Fehlt, "fehlt"));
    aus.extend(offen(ist, ist_frei, Art::Ueberzaehlig, "überzählig"));
    aus
}

fn wortlaut(m: &Merkmal) -> Option<&str> {
    m.text.as_ref().map(|t| t.text.as_str())
}

/// Ziffern sind im Programm überall gleich breit, im Prototyp nur in Feldern und Zählern. Eine 1
/// braucht deshalb bis zu einem Fünftel der Schriftgröße mehr Platz, im Mittel ein Zehntel.
fn ziffern(m: &Merkmal) -> f32 {
    m.text.as_ref().map_or(0.0, |t| {
        let anzahl = t.text.chars().filter(char::is_ascii_digit).count();
        anzahl as f32 * t.groesse * 0.1
    })
}

fn paar_pruefen(soll: &Merkmal, ist: &Merkmal, aus: &mut Vec<Abweichung>) {
    let wort = wortlaut(soll).filter(|_| soll.teil == "text");
    let mut melden = |art, satz: String| {
        let satz = wort.map_or(satz.clone(), |w| format!("„{w}“ {satz}"));
        aus.push(Abweichung {
            teil: soll.teil.clone(),
            art,
            text: wortlaut(soll).map(str::to_owned),
            satz,
            soll: None,
            ist: None,
        });
    };

    let weg = verschoben(soll, ist);
    for (wert, plus, minus) in [
        (weg.x, "zu weit rechts", "zu weit links"),
        (weg.y, "zu weit unten", "zu weit oben"),
    ] {
        if wert.abs() > LAGE + RUNDUNG {
            let wohin = if wert > 0.0 { plus } else { minus };
            melden(Art::Lage, format!("{:.1} Punkte {wohin}", wert.abs()));
        }
    }
    let groesse = ist.lage.size() - soll.lage.size();
    if soll.teil == "text" {
        // Die Vorlage misst den Kasten um den Text, der oft breiter ist als die Schrift
        if groesse.x > SCHRIFTBREITE + ziffern(soll) + RUNDUNG {
            melden(Art::Lage, format!("{:.1} Punkte zu breit", groesse.x));
        }
    } else {
        let breite = if soll.text.is_some() || ist.text.is_some() {
            SCHRIFTBREITE
        } else {
            LAGE
        };
        for (wert, grenze, plus, minus) in [
            (groesse.x, breite, "zu breit", "zu schmal"),
            (groesse.y, LAGE, "zu hoch", "zu niedrig"),
        ] {
            if wert.abs() > grenze + RUNDUNG {
                let wie = if wert > 0.0 { plus } else { minus };
                melden(Art::Lage, format!("{:.1} Punkte {wie}", wert.abs()));
            }
        }
    }

    if !gleiche_farbe(soll.grund, ist.grund) {
        melden(
            Art::Farbe,
            format!(
                "Fläche {} statt {}",
                als_hex(ist.grund),
                als_hex(soll.grund)
            ),
        );
    }
    let (eckig, eckig_ist) = (soll.ecken.unwrap_or(0.0), ist.ecken.unwrap_or(0.0));
    if (eckig - eckig_ist).abs() > RUNDUNG {
        melden(Art::Ecken, format!("Ecken {eckig_ist} statt {eckig}"));
    }

    match (&soll.text, &ist.text) {
        (Some(soll), Some(ist)) => {
            if soll.text != ist.text {
                melden(Art::Text, format!("„{}“ statt „{}“", ist.text, soll.text));
            }
            if (soll.groesse - ist.groesse).abs() > RUNDUNG || soll.schnitt != ist.schnitt {
                melden(
                    Art::Text,
                    format!(
                        "Schrift {} {:?} statt {} {:?}",
                        ist.groesse, ist.schnitt, soll.groesse, soll.schnitt
                    ),
                );
            }
            if !gleiche_farbe(Some(soll.farbe), Some(ist.farbe)) {
                melden(
                    Art::Farbe,
                    format!(
                        "Schrift {} statt {}",
                        als_hex(Some(ist.farbe)),
                        als_hex(Some(soll.farbe))
                    ),
                );
            }
        }
        (None, None) => {}
        (soll, _) => {
            let satz = if soll.is_some() {
                "ohne Text"
            } else {
                "Text zu viel"
            };
            melden(Art::Text, satz.to_owned());
        }
    }
}

/// Bei Text ist nicht bekannt, ob er links, mittig oder rechts im Kasten steht: Es zählt die nächste Lage.
fn verschoben(soll: &Merkmal, ist: &Merkmal) -> egui::Vec2 {
    let (s, i) = (soll.lage, ist.lage);
    if soll.teil == "text" {
        let x = [
            i.min.x - s.min.x,
            i.center().x - s.center().x,
            i.max.x - s.max.x,
        ]
        .into_iter()
        .min_by(|a, b| a.abs().total_cmp(&b.abs()))
        .unwrap();
        vec2(x, i.center().y - s.center().y)
    } else {
        i.min - s.min
    }
}

/// Genau gleich bis auf das Runden einer Stufe bei gemischten Farben.
fn gleiche_farbe(a: Option<Color32>, b: Option<Color32>) -> bool {
    let [a, b] = [a, b].map(|f| f.unwrap_or(Color32::TRANSPARENT).to_array());
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 1)
}

fn als_hex(farbe: Option<Color32>) -> String {
    let Some(farbe) = farbe else {
        return "keine".into();
    };
    let [r, g, b, a] = farbe.to_array();
    if a == 255 {
        format!("#{r:02x}{g:02x}{b:02x}")
    } else {
        format!("#{r:02x}{g:02x}{b:02x}{a:02x} (vorgerechnet)")
    }
}

/// Begründete Abweichung aus `tests/ausnahmen/<paket>.toml`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ausnahme {
    /// Name des Zustands oder `*`
    pub zustand: String,
    pub teil: String,
    pub art: Art,
    /// Gilt nur für das Teil mit genau diesem Wortlaut in der Vorlage
    pub text: Option<String>,
    /// Warum die Abweichung richtig ist, ein Satz
    pub grund: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ausnahmen {
    #[serde(default)]
    pub ausnahme: Vec<Ausnahme>,
}

impl Ausnahmen {
    /// Alle Pakete zusammen.
    pub fn laden() -> Self {
        let ordner = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/ausnahmen");
        let mut alle = Self::default();
        for datei in std::fs::read_dir(ordner).unwrap() {
            let pfad = datei.unwrap().path();
            if pfad.extension().is_some_and(|e| e == "toml") {
                let text = std::fs::read_to_string(&pfad).unwrap();
                let paket: Self =
                    toml::from_str(&text).unwrap_or_else(|f| panic!("{}: {f}", pfad.display()));
                alle.ausnahme.extend(paket.ausnahme);
            }
        }
        alle
    }

    pub fn erlaubt(&self, zustand: &str, abweichung: &Abweichung) -> bool {
        self.ausnahme.iter().any(|a| {
            (a.zustand == "*" || a.zustand == zustand)
                && a.teil == abweichung.teil
                && a.art == abweichung.art
                && (a.text.is_none() || a.text == abweichung.text)
        })
    }
}
