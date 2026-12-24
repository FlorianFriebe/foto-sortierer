//! Holt die Dateien des Vorgängers. Jede Angabe wird einzeln gelesen, damit eine kaputte nicht die
//! übrigen mitnimmt.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use ron::Value as Ron;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use super::format::{Eintrag, Format, Fuellung, Profil, Sitzung, Text};
use super::{FORTSCHRITT, Quelle};

/// Alles, was der Vorgänger gespeichert hat und hier zählt.
pub struct Stand {
    pub sitzungen: Vec<Sitzung>,
    /// Zielordner mit Fortschritt oder eigenen Maßen, der aktive zuerst
    pub ziele: Vec<Ziel>,
    pub text: Text,
    pub orte: HashMap<PathBuf, String>,
    /// geänderte Tasten je Aktion
    pub tasten: BTreeMap<String, Vec<String>>,
    pub fuellung: Fuellung,
    pub stile: Vec<Value>,
    pub ordnerstile: HashMap<PathBuf, Value>,
    pub zwei_durchgaenge: bool,
    pub schlau: bool,
    pub thema: u8,
    pub schriftgroesse: f32,
    pub diashow: Diashow,
    /// Gibt es Maße und Zielordner als benannte Formate? Sonst steht nur das eine da.
    pub benannt: bool,
    /// Was sich nicht lesen ließ, in Worten
    pub unlesbar: Vec<String>,
}

pub struct Diashow {
    pub sekunden: u32,
    pub uebergang: u8,
    pub zufall: bool,
    pub bilder: u8,
    pub datum: bool,
    pub vollbild: bool,
}

/// Ein Zielordner mit den Entscheidungen, die dort gespeichert sind.
pub struct Ziel {
    pub ort: PathBuf,
    pub name: String,
    pub format: Format,
    pub menge: u32,
    /// Der Ordner ist da. Fehlt darin ein fertiges Bild, hat es jemand gelöscht.
    pub da: bool,
    pub bilder: BTreeMap<PathBuf, Eintrag>,
    /// Reihenfolge der Entscheidungen
    pub verlauf: Vec<PathBuf>,
    pub geaendert: Option<SystemTime>,
}

/// `None`, wenn der Vorgänger hier nichts gespeichert hat.
pub fn alles(quelle: &Quelle) -> Option<Stand> {
    let mut unlesbar = Vec::new();
    let felder = match fs::read(&quelle.einstellungen) {
        Ok(inhalt) => {
            let felder = felder(&inhalt);
            if felder.is_none() {
                unlesbar.push(
                    "Die Einstellungen sind beschädigt. Deshalb fehlen Namen, Maße, Orte, Stile \
                     und Tasten."
                        .into(),
                );
            }
            felder
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            if sicherungen(quelle).is_empty() {
                return None;
            }
            unlesbar.push(
                "Die Einstellungen fehlen. Deshalb fehlen auch Namen, Maße, Orte, Stile und \
                 Tasten."
                    .into(),
            );
            None
        }
        Err(e) => {
            unlesbar.push(format!("Die Einstellungen ließen sich nicht lesen: {e}."));
            None
        }
    };
    let ohne_einstellungen = felder.is_none();
    let mut l = Leser {
        felder: felder.unwrap_or_default(),
        unlesbar,
    };

    let sitzungen = l.liste::<Sitzung>("sessions", "Auswahl");
    let mut profile = l.liste::<Profil>("profiles", "Format");
    let benannt = !profile.is_empty();
    let aktiv = Profil {
        name: String::new(),
        target: l.feld("target", "Zielordner", quelle.standardziel.clone()),
        format: Format {
            frame: l.feld("frame", "Auflösung", String::new()),
            ratio_quer: l.feld("ratio_quer", "Querformat", "16:9".into()),
            ratio_hoch: l.feld("ratio_hoch", "Hochformat", "9:16".into()),
            max_mb: l.feld("max_mb", "Höchstgröße", 0.0),
        },
        goal: l.feld("goal", "Zielmenge", 0),
    };
    // Was gerade gilt, steht außerhalb der Liste. Die Kopie darin kann älter sein.
    let nr: usize = l.feld("profile", "gewähltes Format", 0);
    let gleich = |p: &Profil| p.target == aktiv.target;
    let nr = if profile.get(nr).is_some_and(gleich) {
        Some(nr)
    } else {
        profile.iter().position(gleich)
    };
    let name = nr.map(|nr| profile.remove(nr).name).unwrap_or_default();
    profile.insert(0, Profil { name, ..aktiv });

    let mut gesehen = HashSet::new();
    let mut ziele: Vec<Ziel> = Vec::new();
    let mut dazu = |p: Profil, l: &mut Leser| {
        if gesehen.insert(p.target.clone()) {
            ziele.push(ziel(quelle, p, &mut l.unlesbar));
        }
    };
    let format = profile[0].format.clone();
    for profil in profile {
        dazu(profil, &mut l);
    }
    for sitzung in &sitzungen {
        if let Some(target) = &sitzung.settings.target {
            let profil = Profil {
                target: target.clone(),
                format: sitzung.settings.format.clone(),
                ..Default::default()
            };
            dazu(profil, &mut l);
        }
    }
    if ohne_einstellungen {
        for (pfad, target) in sicherungen(quelle) {
            match target {
                Some(target) => {
                    let profil = Profil {
                        target,
                        format: format.clone(),
                        ..Default::default()
                    };
                    dazu(profil, &mut l);
                }
                None if pfad == sicherung(quelle, &quelle.standardziel) => {}
                None => l.unlesbar.push(format!(
                    "Zur Sicherung {} ist kein Zielordner bekannt.",
                    pfad.display()
                )),
            }
        }
    }

    Some(Stand {
        text: l.feld("text", "Text", Text::default()),
        orte: l.feld("places", "Orte", HashMap::new()),
        tasten: l.feld("keys", "Tasten", BTreeMap::new()),
        fuellung: l.feld("fill_bg", "Hintergrund", Fuellung::default()),
        stile: l.feld("text_styles", "Textstile", Vec::new()),
        ordnerstile: l.feld("folder_looks", "Textstile der Ordner", HashMap::new()),
        zwei_durchgaenge: l.feld("two_pass", "zwei Durchgänge", false),
        schlau: l.feld("smart_crop", "schlauer Ausschnitt", true),
        thema: l.feld("theme", "Farbthema", 0),
        schriftgroesse: l.feld("ui_scale", "Schriftgröße", 1.0),
        diashow: Diashow {
            sekunden: l.feld("slide_secs", "Diashow: Dauer", 8),
            uebergang: l.feld("slide_trans", "Diashow: Übergang", 0),
            zufall: l.feld("slide_shuffle", "Diashow: Reihenfolge", false),
            bilder: l.feld("slide_orient", "Diashow: Bilder", 0),
            datum: l.feld("slide_date", "Diashow: Datum", false),
            vollbild: l.feld("slide_full", "Diashow: Vollbild", true),
        },
        sitzungen,
        ziele,
        benannt,
        unlesbar: l.unlesbar,
    })
}

struct Leser {
    felder: Map<String, Value>,
    unlesbar: Vec<String>,
}

impl Leser {
    fn feld<T: DeserializeOwned>(&mut self, name: &str, was: &str, sonst: T) -> T {
        let Some(wert) = self.felder.remove(name) else {
            return sonst;
        };
        serde_json::from_value(wert).unwrap_or_else(|_| {
            self.unlesbar.push(format!("Unlesbare Angabe: {was}."));
            sonst
        })
    }

    fn liste<T: DeserializeOwned>(&mut self, name: &str, was: &str) -> Vec<T> {
        let werte: Vec<Value> = self.feld(name, was, Vec::new());
        let mut gelesen = Vec::new();
        for (nr, wert) in werte.into_iter().enumerate() {
            let eigener = wert.get("name").and_then(Value::as_str);
            let heisst = match eigener.filter(|n| !n.is_empty()) {
                Some(eigener) => format!("„{eigener}“"),
                None => format!("Nummer {}", nr + 1),
            };
            match serde_json::from_value(wert) {
                Ok(wert) => gelesen.push(wert),
                Err(_) => self
                    .unlesbar
                    .push(format!("{was} {heisst} ist beschädigt.")),
            }
        }
        gelesen
    }
}

/// In der Datei von eframe steht unter „app“ noch einmal RON.
fn felder(inhalt: &[u8]) -> Option<Map<String, Value>> {
    let text = std::str::from_utf8(inhalt).ok()?;
    let mut aussen: HashMap<String, String> = ron::from_str(text).ok()?;
    let Ron::Map(innen) = ron::from_str(&aussen.remove("app")?).ok()? else {
        return None;
    };
    let felder = innen.into_iter().filter_map(|(name, wert)| match name {
        Ron::String(name) => Some((name, als_json(wert))),
        _ => None,
    });
    Some(felder.collect())
}

fn als_json(wert: Ron) -> Value {
    match wert {
        Ron::Bool(wert) => wert.into(),
        Ron::Char(wert) => wert.to_string().into(),
        Ron::String(wert) => wert.into(),
        Ron::Bytes(wert) => wert.into(),
        Ron::Number(zahl) => {
            // Ganze Zahlen bleiben ganz, sonst passten sie nicht in ganzzahlige Felder.
            let text = zahl.into_f64();
            if text.fract() == 0.0 && text.abs() < 9e15 {
                (text as i64).into()
            } else {
                text.into()
            }
        }
        Ron::Option(wert) => wert.map_or(Value::Null, |wert| als_json(*wert)),
        Ron::Seq(werte) => werte.into_iter().map(als_json).collect(),
        Ron::Map(werte) => {
            let paare = werte.into_iter().map(|(name, wert)| {
                let name = match name {
                    Ron::String(name) => name,
                    andere => als_json(andere).to_string(),
                };
                (name, als_json(wert))
            });
            Value::Object(paare.collect())
        }
        Ron::Unit => Value::Null,
    }
}

// ---- Fortschritt ----

struct Fortschritt {
    bilder: BTreeMap<PathBuf, Eintrag>,
    verlauf: Vec<PathBuf>,
    kaputt: usize,
    geaendert: Option<SystemTime>,
}

enum Gelesen {
    Da(Fortschritt),
    Nichts,
    Kaputt,
}

fn ziel(quelle: &Quelle, profil: Profil, unlesbar: &mut Vec<String>) -> Ziel {
    let ort = profil.target;
    let da = ort.is_dir();
    let hier = fortschritt(&ort.join(FORTSCHRITT));
    let kaputt = matches!(hier, Gelesen::Kaputt);
    let gelesen = match hier {
        Gelesen::Da(f) => Some(f),
        _ => match fortschritt(&sicherung(quelle, &ort)) {
            // Wer den Zielordner löscht, will dort neu anfangen. Fehlt das ganze Laufwerk, nicht.
            Gelesen::Da(f) if !da && laufwerk_da(&ort) => {
                if !f.bilder.is_empty() {
                    unlesbar.push(format!(
                        "Den Zielordner {} gibt es nicht mehr. Wie im Bilderrahmen-Swiper zählen \
                         seine Entscheidungen dann nicht.",
                        ort.display()
                    ));
                }
                None
            }
            Gelesen::Da(f) => Some(f),
            Gelesen::Kaputt => {
                unlesbar.push(format!(
                    "Die Entscheidungen zu {} sind beschädigt, auch in der Sicherung.",
                    ort.display()
                ));
                None
            }
            Gelesen::Nichts => {
                if kaputt {
                    unlesbar.push(format!(
                        "Die Entscheidungen in {} sind beschädigt, und es gibt keine Sicherung.",
                        ort.display()
                    ));
                }
                None
            }
        },
    };
    let gelesen = gelesen.unwrap_or(Fortschritt {
        bilder: BTreeMap::new(),
        verlauf: Vec::new(),
        kaputt: 0,
        geaendert: None,
    });
    if gelesen.kaputt > 0 {
        unlesbar.push(format!(
            "Beschädigte Einträge zu Fotos in {}: {}.",
            ort.display(),
            gelesen.kaputt
        ));
    }
    Ziel {
        name: profil.name,
        format: profil.format,
        menge: profil.goal,
        da,
        bilder: gelesen.bilder,
        verlauf: gelesen.verlauf,
        geaendert: gelesen.geaendert,
        ort,
    }
}

fn laufwerk_da(pfad: &Path) -> bool {
    pfad.ancestors().last().is_some_and(Path::is_dir)
}

fn fortschritt(pfad: &Path) -> Gelesen {
    let inhalt = match fs::read(pfad) {
        Ok(inhalt) => inhalt,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Gelesen::Nichts,
        Err(_) => return Gelesen::Kaputt,
    };
    let Ok(Value::Object(mut felder)) = serde_json::from_slice(&inhalt) else {
        return Gelesen::Kaputt;
    };
    let Some(Value::Object(bilder)) = felder.remove("bilder") else {
        return Gelesen::Kaputt;
    };
    let anzahl = bilder.len();
    let bilder: BTreeMap<PathBuf, Eintrag> = bilder
        .into_iter()
        .filter_map(|(pfad, wert)| Some((pfad.into(), serde_json::from_value(wert).ok()?)))
        .collect();
    let verlauf = felder.remove("verlauf").unwrap_or_default();
    Gelesen::Da(Fortschritt {
        kaputt: anzahl - bilder.len(),
        bilder,
        // Ohne ihn fehlt nur „Rückgängig“ für früher Entschiedenes.
        verlauf: serde_json::from_value(verlauf).unwrap_or_default(),
        geaendert: fs::metadata(pfad).and_then(|d| d.modified()).ok(),
    })
}

/// FNV-1a, damit benennt der Vorgänger seine Sicherungen.
pub fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn sicherung(quelle: &Quelle, ziel: &Path) -> PathBuf {
    let h = fnv(&ziel.to_string_lossy().to_lowercase());
    quelle.sicherung.join(format!("fortschritt_{h:016x}.json"))
}

/// Alle Sicherungen und ihr Zielordner. Der steht nicht darin, aber die fertigen Bilder liegen
/// zwei Ebenen darunter. Ob es stimmt, zeigt der Name der Datei.
fn sicherungen(quelle: &Quelle) -> Vec<(PathBuf, Option<PathBuf>)> {
    let eintraege = fs::read_dir(&quelle.sicherung).into_iter().flatten();
    let mut alle: Vec<_> = eintraege
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .map(|pfad| {
            let ziel = match fortschritt(&pfad) {
                Gelesen::Da(f) => f.bilder.values().find_map(|e| {
                    let ziel = e.out.as_ref()?.parent()?.parent()?;
                    (sicherung(quelle, ziel) == pfad).then(|| ziel.to_owned())
                }),
                _ => None,
            };
            (pfad, ziel)
        })
        .collect();
    alle.sort();
    alle
}
