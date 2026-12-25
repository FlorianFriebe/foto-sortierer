//! Holt die Dateien des Vorgängers. Jede Angabe wird einzeln gelesen, damit eine kaputte nicht die
//! übrigen mitnimmt.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime};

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
    /// Alle Einstellungen ließen sich lesen.
    pub einstellungen_ganz: bool,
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
    /// Fotos, deren Eintrag beschädigt ist
    pub kaputt: BTreeSet<PathBuf>,
    /// Es gibt hier Entscheidungen, sie ließen sich aber nicht lesen.
    pub unlesbar: bool,
    /// Reihenfolge der Entscheidungen
    pub verlauf: Vec<PathBuf>,
    pub geaendert: Option<SystemTime>,
}

/// Größer ist keine echte Datei des Vorgängers. 64 MB reichen für rund 200.000 Fotos.
const GRENZE: u64 = 64 * 1024 * 1024;
/// Der Vorgänger leert die Einstellungen beim Speichern erst und schreibt sie dann neu. So oft und in
/// diesem Abstand wird deshalb nachgesehen, bevor sie als unlesbar gelten.
const VERSUCHE: u32 = 6;
const PAUSE: Duration = Duration::from_millis(200);

fn inhalt(pfad: &Path) -> io::Result<Vec<u8>> {
    let datei = File::open(pfad)?;
    let mut inhalt = Vec::new();
    datei.take(GRENZE + 1).read_to_end(&mut inhalt)?;
    if inhalt.len() as u64 > GRENZE {
        let text = format!("Die Datei ist größer als {} MB", GRENZE / 1024 / 1024);
        return Err(io::Error::new(io::ErrorKind::InvalidData, text));
    }
    Ok(inhalt)
}

/// Liest eine Datei, auch wenn der Vorgänger sie gerade noch schreibt oder sperrt. `None`, wenn es
/// sie nicht gibt.
fn geduldig<T>(pfad: &Path, lesen: impl Fn(Vec<u8>) -> Option<T>) -> Result<Option<T>, String> {
    let mut grund = String::new();
    for versuch in 0..VERSUCHE {
        if versuch > 0 {
            thread::sleep(PAUSE);
        }
        grund = match inhalt(pfad) {
            Ok(inhalt) => match lesen(inhalt) {
                Some(gelesen) => return Ok(Some(gelesen)),
                None => "Der Inhalt ist unvollständig oder beschädigt".into(),
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) if e.kind() == io::ErrorKind::InvalidData => return Err(e.to_string()),
            Err(e) => e.to_string(),
        };
    }
    Err(grund)
}

fn einstellungen(quelle: &Quelle) -> Result<Option<Map<String, Value>>, String> {
    geduldig(&quelle.einstellungen, |inhalt| felder(&inhalt))
}

/// Alle Ordner, in denen der Vorgänger ablegt, soweit er sie noch kennt.
pub fn zielordner(quelle: &Quelle) -> Vec<PathBuf> {
    let felder = einstellungen(quelle).ok().flatten().unwrap_or_default();
    let pfad = |wert: &Value| wert.as_str().map(PathBuf::from);
    let liste = |name: &str| felder.get(name).and_then(Value::as_array);
    let profile = liste("profiles").into_iter().flatten();
    let sitzungen = liste("sessions").into_iter().flatten();
    let angaben = sitzungen.filter_map(|s| s.get("settings"));
    let ziele = profile.chain(angaben).filter_map(|p| p.get("target"));
    let ziele = ziele.chain(felder.get("target")).filter_map(pfad);
    let gesichert = sicherungen(quelle).into_iter().filter_map(|(_, ziel)| ziel);
    let standard = [quelle.standardziel.clone()];
    ziele.chain(gesichert).chain(standard).collect()
}

/// `None`, wenn der Vorgänger hier nichts gespeichert hat.
///
/// # Errors
/// Die Einstellungen sind da, lassen sich aber nicht lesen.
pub fn alles(quelle: &Quelle) -> Result<Option<Stand>, String> {
    let mut unlesbar = Vec::new();
    let felder = einstellungen(quelle).map_err(|grund| {
        format!(
            "Die Einstellungen des Bilderrahmen-Swipers lassen sich gerade nicht lesen. Schließ ihn \
             und übernimm dann noch einmal. ({grund}.)"
        )
    })?;
    if felder.is_none() {
        if sicherungen(quelle).is_empty() {
            return Ok(None);
        }
        unlesbar.push(
            "Die Einstellungen fehlen. Deshalb fehlen auch Namen, Maße, Orte, Stile und Tasten."
                .into(),
        );
    }
    let ohne_einstellungen = felder.is_none();
    let mut l = Leser {
        felder: felder.unwrap_or_default(),
        ganz: true,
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

    let mut stand = Stand {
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
        einstellungen_ganz: false,
        unlesbar: Vec::new(),
    };
    stand.einstellungen_ganz = !ohne_einstellungen && l.ganz;
    stand.unlesbar = l.unlesbar;
    Ok(Some(stand))
}

struct Leser {
    felder: Map<String, Value>,
    /// bisher war jede Angabe lesbar
    ganz: bool,
    unlesbar: Vec<String>,
}

impl Leser {
    fn feld<T: DeserializeOwned>(&mut self, name: &str, was: &str, sonst: T) -> T {
        let Some(wert) = self.felder.remove(name) else {
            return sonst;
        };
        serde_json::from_value(wert).unwrap_or_else(|_| {
            self.ganz = false;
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
                Err(_) => {
                    self.ganz = false;
                    self.unlesbar
                        .push(format!("{was} {heisst} ist beschädigt."));
                }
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
    kaputt: BTreeSet<PathBuf>,
    geaendert: Option<SystemTime>,
}

enum Gelesen {
    Da(Fortschritt),
    Nichts,
    /// mit dem Grund
    Kaputt(String),
}

fn ziel(quelle: &Quelle, profil: Profil, unlesbar: &mut Vec<String>) -> Ziel {
    let ort = profil.target;
    let da = ort.is_dir();
    let hier = fortschritt(&ort.join(FORTSCHRITT));
    let mut verloren = false;
    let gelesen = match hier {
        Gelesen::Da(f) => Some(f),
        hier => match fortschritt(&sicherung(quelle, &ort)) {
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
            Gelesen::Kaputt(grund) => {
                verloren = true;
                unlesbar.push(format!(
                    "Die Entscheidungen zu {} lassen sich nicht lesen, auch nicht aus der \
                     Sicherung. ({grund}.)",
                    ort.display()
                ));
                None
            }
            Gelesen::Nichts => {
                if let Gelesen::Kaputt(grund) = hier {
                    verloren = true;
                    unlesbar.push(format!(
                        "Die Entscheidungen in {} lassen sich nicht lesen, und es gibt keine \
                         Sicherung. ({grund}.)",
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
        kaputt: BTreeSet::new(),
        geaendert: None,
    });
    if !gelesen.kaputt.is_empty() {
        unlesbar.push(format!(
            "Beschädigte Einträge zu Fotos in {}: {}.",
            ort.display(),
            gelesen.kaputt.len()
        ));
    }
    Ziel {
        name: profil.name,
        format: profil.format,
        menge: profil.goal,
        da,
        bilder: gelesen.bilder,
        kaputt: gelesen.kaputt,
        unlesbar: verloren,
        verlauf: gelesen.verlauf,
        geaendert: gelesen.geaendert,
        ort,
    }
}

fn laufwerk_da(pfad: &Path) -> bool {
    pfad.ancestors().last().is_some_and(Path::is_dir)
}

fn fortschritt(pfad: &Path) -> Gelesen {
    // Er schreibt sie unter anderem Namen und benennt sie dann um. Halb ist sie also nie, höchstens
    // einen Moment gesperrt.
    let inhalt = match geduldig(pfad, Some) {
        Ok(Some(inhalt)) => inhalt,
        Ok(None) => return Gelesen::Nichts,
        Err(grund) => return Gelesen::Kaputt(grund),
    };
    let kaputt = || Gelesen::Kaputt("Die Datei ist beschädigt".into());
    let Ok(Value::Object(mut felder)) = serde_json::from_slice(&inhalt) else {
        return kaputt();
    };
    let Some(Value::Object(eintraege)) = felder.remove("bilder") else {
        return kaputt();
    };
    let mut bilder = BTreeMap::new();
    let mut kaputte = BTreeSet::new();
    for (pfad, wert) in eintraege {
        match serde_json::from_value::<Eintrag>(wert) {
            Ok(eintrag) => {
                bilder.insert(pfad.into(), eintrag);
            }
            Err(_) => {
                kaputte.insert(pfad.into());
            }
        }
    }
    let verlauf = felder.remove("verlauf").unwrap_or_default();
    Gelesen::Da(Fortschritt {
        bilder,
        kaputt: kaputte,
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
