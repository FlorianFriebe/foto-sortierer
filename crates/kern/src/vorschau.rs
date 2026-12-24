//! Zeigt vorher, wo die fertigen Bilder liegen und wie sie heißen (N6, N7).
//!
//! Reihenfolge, Nummern und Zusätze wie „ (2)“ entstehen wie beim Ablegen in `ablage::ausgabe`.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use chrono::{NaiveDate, NaiveTime};

use crate::auswahl::{Auswahl, Entscheidung, FotoId, Lage, OrdnerWahl, Sammeln};
use crate::namen::{Angaben, dateiname, mit_anhang, natuerlich};
use crate::zustand::{FotoInfo, Zustand};

/// So viele Bilder zeigt die Vorschau je Lage.
const QUER: usize = 2;
const HOCHKANT: usize = 1;

/// Dateinamen mit Endung, in der Reihenfolge der Auswahl.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Vorschau {
    /// Der Name des ersten Fotos
    pub beispiel: String,
    pub quer: Vec<String>,
    pub hochkant: Vec<String>,
    /// alle Gezeigten, wenn sie zusammen in einem Ordner liegen
    pub zusammen: Vec<String>,
}

struct Bild<'a> {
    info: &'a FotoInfo,
    hochkant: bool,
    ordner: &'a str,
    ort: &'a str,
}

/// Rechnet mit den behaltenen Fotos. Ist noch keines dabei, als würden alle behalten. Ganz ohne
/// Fotos stehen Beispiele da.
pub fn vorschau(z: &Zustand, a: &Auswahl) -> Vorschau {
    let beispiele = beispiele(a.sammeln);
    let mut bilder = bilder(z, a);
    if bilder.is_empty() {
        let bild = |info| Bild {
            info,
            hochkant: info.hochkant(),
            ordner: "Urlaub",
            ort: "",
        };
        bilder = beispiele.iter().map(bild).collect();
    }
    let gezeigt = |hochkant: bool, anzahl: usize| {
        let passend = bilder.iter().enumerate();
        passend
            .filter(move |(_, b)| b.hochkant == hochkant)
            .map(|(nr, _)| nr)
            .take(anzahl)
    };
    let quer: Vec<_> = gezeigt(false, QUER).collect();
    let hochkant: Vec<_> = gezeigt(true, HOCHKANT).collect();
    let mut zusammen: Vec<_> = quer.iter().chain(&hochkant).copied().collect();
    zusammen.sort_unstable();

    let namen = namen(a, &bilder, &zusammen);
    let nennen = |stellen: &[usize]| stellen.iter().map(|nr| namen[nr].clone()).collect();
    Vorschau {
        beispiel: namen[&zusammen[0]].clone(),
        quer: nennen(&quer),
        hochkant: nennen(&hochkant),
        zusammen: nennen(&zusammen),
    }
}

fn bilder<'a>(z: &'a Zustand, a: &'a Auswahl) -> Vec<Bild<'a>> {
    let ordner: HashMap<&FotoId, &OrdnerWahl> = a
        .ordner
        .iter()
        .filter(|o| o.gewaehlt)
        .filter_map(|o| Some((o, z.bestand.get(&o.pfad)?)))
        .flat_map(|(o, fotos)| fotos.iter().map(move |f| (&f.id, o)))
        .collect();
    let fotos = z.fotos(a);
    let ja = |f: &&FotoInfo| a.entscheidung(&f.id) == Some(Entscheidung::Ja);
    let schon_welche = fotos.iter().any(ja);
    fotos
        .into_iter()
        .filter(|f| !schon_welche || ja(f))
        .filter_map(|info| {
            let o = ordner.get(&info.id)?;
            let bearbeitung = a.fotos.get(&info.id).and_then(|s| s.bearbeitung.as_ref());
            Some(Bild {
                info,
                hochkant: bearbeitung.map_or(info.hochkant(), |b| b.lage == Lage::Hochkant),
                ordner: o.name(),
                ort: &o.ort,
            })
        })
        .collect()
}

/// Namen der gesuchten Bilder. Dafür zählen alle, auch die nicht gezeigten.
fn namen(a: &Auswahl, bilder: &[Bild], gesucht: &[usize]) -> HashMap<usize, String> {
    let mut reihe: Vec<_> = bilder.iter().enumerate().collect();
    reihe.sort_by(|(_, a), (_, b)| {
        let (a, b) = (a.info, b.info);
        a.zeit
            .cmp(&b.zeit)
            .then_with(|| natuerlich(&a.name, &b.name))
            .then_with(|| a.id.cmp(&b.id))
    });
    let eigene_ordner = a.eigene_ordner();
    let mut belegt = HashSet::new();
    // Bei vielen gleichen Namen nicht jedes Mal wieder bei „ (2)“ anfangen
    let mut fassungen: HashMap<(bool, String), u32> = HashMap::new();
    let mut aus = HashMap::new();
    for (platz, (nr, bild)) in reihe.into_iter().enumerate() {
        let wunsch = dateiname(
            &a.ablage.name,
            Angaben {
                foto: bild.info,
                platz: u32::try_from(platz).unwrap_or(u32::MAX),
                ordner: bild.ordner,
                ort: bild.ort,
                auswahl: &a.name,
            },
        );
        let wo = eigene_ordner && bild.hochkant;
        let fassung = fassungen.entry((wo, wunsch.to_lowercase())).or_insert(0);
        let name = loop {
            *fassung += 1;
            let name = match *fassung {
                1 => wunsch.clone(),
                n => mit_anhang(&wunsch, n),
            };
            if belegt.insert((wo, name.to_lowercase())) {
                break name;
            }
        };
        if gesucht.contains(&nr) {
            aus.insert(nr, format!("{name}.jpg"));
            if aus.len() == gesucht.len() {
                break;
            }
        }
    }
    aus
}

fn beispiele(sammeln: Sammeln) -> Vec<FotoInfo> {
    let foto = |name: &str, tag, breite, hoehe| FotoInfo {
        id: FotoId::neu(name, 0, 0),
        pfad: PathBuf::new(),
        name: name.into(),
        geaendert: 0,
        breite,
        hoehe,
        zeit: NaiveDate::from_ymd_opt(2025, 7, tag)
            .unwrap_or_default()
            .and_time(NaiveTime::from_hms_opt(14, 32, 10).unwrap_or_default()),
        aufnahme_bekannt: true,
        aehnlich: None,
        verwackelt: false,
        vorschlag: None,
    };
    let mut fotos = vec![
        foto("IMG_2034", 12, 3, 2),
        foto("IMG_2038", 13, 3, 2),
        foto("IMG_2052", 14, 2, 3),
    ];
    fotos.retain(|f| match sammeln {
        Sammeln::Beides => true,
        Sammeln::Quer => !f.hochkant(),
        Sammeln::Hochkant => f.hochkant(),
    });
    fotos
}
