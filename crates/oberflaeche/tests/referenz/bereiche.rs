//! Ordnet jedes Teil der Vorlage dem Paket zu, das es baut. Die Regeln stehen in `bereiche.toml`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use egui::{Rect, pos2};
use serde::Deserialize;

use crate::vorlage::Vorlage;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bereich {
    pub paket: String,
    pub zustand: String,
    pub behaelter: String,
    pub teil: Option<String>,
    #[serde(default)]
    pub selbst: bool,
    #[serde(default)]
    pub rest: bool,
    #[serde(default)]
    pub breit: bool,
    pub spalte: Option<[f32; 2]>,
}

#[derive(Deserialize)]
struct Datei {
    bereich: Vec<Bereich>,
}

/// Fertige Pakete ohne Datei in `offen`: Sie standen schon, als aufgeteilt wurde.
pub struct Bereiche {
    regeln: Vec<Bereich>,
    offen: BTreeSet<Offen>,
}

/// Eine Zeile aus `offen/<paket>.txt`: Zustand und Behälter.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Offen {
    pub paket: String,
    pub zustand: String,
    pub behaelter: String,
}

fn passt(muster: &str, name: &str) -> bool {
    match muster.strip_suffix('*') {
        Some(anfang) => name.starts_with(anfang),
        None => muster == name,
    }
}

pub fn offen_ordner() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/referenz/offen")
}

fn offen_lesen() -> BTreeSet<Offen> {
    let mut alle = BTreeSet::new();
    // Sind alle Pakete fertig, gibt es den Ordner nicht mehr
    for datei in std::fs::read_dir(offen_ordner()).into_iter().flatten() {
        let pfad = datei.unwrap().path();
        let paket = pfad.file_stem().unwrap().to_str().unwrap();
        for zeile in std::fs::read_to_string(&pfad).unwrap().lines() {
            let (zustand, behaelter) = zeile
                .split_once(' ')
                .unwrap_or_else(|| panic!("offen/{paket}.txt: „{zeile}“ ohne Behälter"));
            let eintrag = Offen {
                paket: paket.to_owned(),
                zustand: zustand.to_owned(),
                behaelter: behaelter.to_owned(),
            };
            assert!(
                alle.insert(eintrag),
                "offen/{paket}.txt nennt „{zeile}“ doppelt"
            );
        }
    }
    alle
}

impl Bereiche {
    pub fn laden() -> Self {
        let datei: Datei = toml::from_str(include_str!("bereiche.toml")).unwrap();
        Self {
            regeln: datei.bereich,
            offen: offen_lesen(),
        }
    }

    pub fn regeln(&self) -> &[Bereich] {
        &self.regeln
    }

    pub fn offen(&self) -> &BTreeSet<Offen> {
        &self.offen
    }

    /// Zu jedem Teil der Vorlage seine Regel, `None`, wenn keine passt.
    pub fn zuordnen(&self, zustand: &str, vorlage: &Vorlage) -> Vec<Option<&Bereich>> {
        let namen = &vorlage.namen;
        let lagen: Vec<Rect> = vorlage.teile.iter().map(|t| t.lage).collect();
        let mut gehoert = vec![None; namen.len()];
        for regel in self.regeln.iter().filter(|r| passt(&r.zustand, zustand)) {
            for (anfang, _) in namen
                .iter()
                .enumerate()
                .filter(|(_, n)| passt(&regel.behaelter, n))
            {
                // Ein Hauch mehr, weil die Vorlage auf Zehntel rundet
                let mut feld = lagen[anfang].expand(0.1);
                if regel.breit {
                    feld.max.x = f32::INFINITY;
                }
                let weit = if regel.selbst {
                    1
                } else {
                    namen.len() - anfang
                };
                for i in anfang..anfang + weit {
                    let mitte = lagen[i].center();
                    if i > anfang && !regel.rest && !feld.contains(mitte) {
                        break;
                    }
                    let teil = regel.teil.as_deref().is_none_or(|t| passt(t, &namen[i]));
                    let spalte = regel.spalte.is_none_or(|[von, bis]| {
                        (von..bis).contains(&(mitte.x - lagen[anfang].left())) && i > anfang
                    });
                    if gehoert[i].is_none() && teil && spalte {
                        gehoert[i] = Some(regel);
                    }
                }
            }
        }
        gehoert
    }

    pub fn ist_offen(&self, zustand: &str, regel: &Bereich) -> bool {
        self.offen.contains(&Offen {
            paket: regel.paket.clone(),
            zustand: zustand.to_owned(),
            behaelter: regel.behaelter.clone(),
        })
    }
}

/// Welches Teil an einer Stelle oben liegt.
pub fn oberstes(vorlage: &Vorlage, x: f32, y: f32) -> Option<usize> {
    vorlage
        .teile
        .iter()
        .rposition(|t| t.lage.contains(pos2(x, y)))
}
