//! Der Abgleich: Im Zielordner liegt danach genau das, was entschieden ist.
//!
//! Verglichen wird, was da sein soll, mit der Liste der selbst geschriebenen Dateien. Alles
//! andere im Zielordner ist fremd und wird nie überschrieben, umbenannt oder entfernt.
//! Bricht der Abgleich ab, holt der nächste nach, was fehlt.
#![allow(clippy::disallowed_methods)] // schreibt nur in den Zielordner

mod papierkorb;
#[cfg(test)]
mod tests;
mod ziel;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};

use kern::auswahl::{Auswahl, Baustein, Bearbeitung, Entscheidung, FotoId, Lage, TextStil};
use kern::namen::{Angaben, dateiname, eindeutig, ist_fassung, natuerlich};
use kern::zustand::FotoInfo;
use serde_json::json;

use crate::stand::{Geschrieben, datei};
use ziel::Ziel;

/// Ein Foto mit allem, was sein fertiges Bild bestimmt.
#[derive(Clone, Debug)]
pub struct Bild {
    pub info: FotoInfo,
    pub bearbeitung: Bearbeitung,
    /// Name des Ordners, aus dem es stammt
    pub ordner: String,
    pub ort: String,
    /// eigener Textstil des Ordners
    pub stil: Option<TextStil>,
}

/// Was der Abgleich von außen braucht.
pub struct Umgebung<'a> {
    /// Rechnet das fertige JPEG. Läuft für mehrere Bilder gleichzeitig.
    pub rechnen: &'a (dyn Fn(&Bild) -> Result<Vec<u8>, String> + Sync),
    /// Freier Platz in Bytes, `None` wenn unbekannt
    pub frei: &'a dyn Fn(&Path) -> Option<u64>,
    /// `false` hört nach den laufenden Bildern auf
    pub weiter: &'a dyn Fn() -> bool,
    /// Sekunden seit 1970
    pub jetzt: i64,
    pub gleichzeitig: usize,
}

#[derive(Debug)]
pub enum Fehler {
    /// Zielordner nicht da, etwa weil das Laufwerk fehlt
    Fehlt(PathBuf),
    Voll,
    Schreibschutz(PathBuf),
    Stand(datei::Fehler),
    Datei(PathBuf, io::Error),
}

impl std::fmt::Display for Fehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Fehlt(ort) => write!(f, "Der Zielordner {} ist nicht da.", ort.display()),
            Self::Voll => write!(f, "Im Zielordner ist kein Platz mehr."),
            Self::Schreibschutz(ort) => {
                write!(f, "In {} darf nichts gespeichert werden.", ort.display())
            }
            Self::Stand(e) => e.fmt(f),
            Self::Datei(pfad, e) => write!(f, "{}: {e}", pfad.display()),
        }
    }
}

impl std::error::Error for Fehler {}

impl Fehler {
    fn aus(pfad: &Path, e: io::Error) -> Self {
        match e.kind() {
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => Self::Voll,
            io::ErrorKind::ReadOnlyFilesystem | io::ErrorKind::PermissionDenied => {
                Self::Schreibschutz(pfad.to_owned())
            }
            _ => Self::Datei(pfad.to_owned(), e),
        }
    }
}

#[derive(Debug, Default)]
pub struct Ergebnis {
    /// Wo das fertige Bild jetzt liegt, nur bei Unterschieden zum Stand
    pub abgelegt: Vec<(FotoId, Option<String>)>,
    /// Außerhalb des Programms gelöscht, gilt als Nein (S58)
    pub geloescht: Vec<FotoId>,
    /// Fotos, die sich nicht rechnen ließen, mit Grund
    pub misslungen: Vec<(FotoId, String)>,
    /// Hier ging es nicht weiter. „Noch einmal“ beginnt den Abgleich von vorn.
    pub fehler: Option<Fehler>,
    pub abgebrochen: bool,
}

/// So viel bleibt auf dem Datenträger frei, auch für die Liste der Dateien.
const RESERVE: u64 = 4 << 20;

/// Gleicht den Zielordner an. `bilder` sind die bekannten Fotos der Auswahl. Ist ein Foto mit Ja
/// nicht dabei, etwa weil sein Ordner gerade fehlt, bleibt sein fertiges Bild, wie es ist.
///
/// Darf nur einmal gleichzeitig laufen, auch nicht neben dem Sichern der Kopie.
pub fn abgleichen(
    auswahl: &Auswahl,
    bilder: &[Bild],
    neu_zaehlen: bool,
    umgebung: &Umgebung,
) -> Ergebnis {
    mit_halt(auswahl, bilder, neu_zaehlen, umgebung, &mut || Ok(()))
}

/// `halt` läuft vor jedem Schreiben. Tests brechen damit an jeder Stelle ab.
fn mit_halt(
    auswahl: &Auswahl,
    bilder: &[Bild],
    neu_zaehlen: bool,
    umgebung: &Umgebung,
    halt: &mut dyn FnMut() -> io::Result<()>,
) -> Ergebnis {
    let mut ergebnis = Ergebnis::default();
    if auswahl.ablage.ort.is_empty() {
        return ergebnis;
    }
    let mut ziel = match Ziel::oeffnen(auswahl, halt) {
        Ok(ziel) => ziel,
        Err(e) => {
            ergebnis.fehler = Some(e);
            return ergebnis;
        }
    };
    let mut lauf = Lauf {
        auswahl,
        umgebung,
        ergebnis: &mut ergebnis,
    };
    if let Err(e) = lauf.los(&mut ziel, bilder, neu_zaehlen) {
        ergebnis.fehler = Some(e);
    }
    // auch nach einem Fehler: was schon geschehen ist, soll der Stand wissen
    if let Err(e) = ziel.sichern() {
        ergebnis.fehler.get_or_insert(e);
    }
    unterschiede(auswahl, &ziel, &mut ergebnis);
    ergebnis
}

fn unterschiede(auswahl: &Auswahl, ziel: &Ziel, ergebnis: &mut Ergebnis) {
    let liegt: HashMap<_, _> = ziel
        .eigene(&auswahl.id)
        .map(|(pfad, d)| (&d.foto, pfad))
        .collect();
    let geloescht: HashSet<_> = ergebnis.geloescht.iter().collect();
    let abgelegt = auswahl
        .fotos
        .iter()
        .filter(|(foto, _)| !geloescht.contains(foto))
        .filter_map(|(foto, stand)| {
            let jetzt = liegt.get(foto).copied();
            (jetzt != stand.datei.as_ref()).then(|| (foto.clone(), jetzt.cloned()))
        })
        .collect();
    ergebnis.abgelegt = abgelegt;
}

/// Ein Bild, das im Zielordner liegen soll.
struct Soll<'a> {
    bild: &'a Bild,
    rezept: String,
    nummer: Option<u32>,
    pfad: String,
}

struct Lauf<'a> {
    auswahl: &'a Auswahl,
    umgebung: &'a Umgebung<'a>,
    ergebnis: &'a mut Ergebnis,
}

impl Lauf<'_> {
    fn los(&mut self, ziel: &mut Ziel, bilder: &[Bild], neu_zaehlen: bool) -> Result<(), Fehler> {
        ziel.papierkorb_leeren(self.umgebung.jetzt)?;
        self.umgezogene_verknuepfen(ziel, bilder);
        self.geloeschte(ziel);

        let ja = |foto: &FotoId| self.auswahl.entscheidung(foto) == Some(Entscheidung::Ja);
        let mut dabei = HashSet::new();
        let mut fertige: Vec<_> = bilder
            .iter()
            .filter(|b| ja(&b.info.id) && !self.ergebnis.geloescht.contains(&b.info.id))
            .filter(|b| dabei.insert(&b.info.id))
            .collect();
        fertige.sort_by(|a, b| {
            let (a, b) = (&a.info, &b.info);
            a.zeit
                .cmp(&b.zeit)
                .then_with(|| natuerlich(&a.name, &b.name))
                .then_with(|| a.id.cmp(&b.id))
        });
        // Was weder gebraucht wird noch bleiben soll, kommt weg.
        let weg: Vec<_> = ziel
            .eigene(&self.auswahl.id)
            .filter(|(_, d)| {
                let stand = self.auswahl.fotos.get(&d.foto);
                !stand.is_some_and(|s| match s.entscheidung {
                    Some(e) => e == Entscheidung::Ja,
                    None => s.bleibt,
                })
            })
            .map(|(pfad, _)| pfad.clone())
            .collect();
        let soll = self.planen(ziel, fertige, &weg, neu_zaehlen)?;
        self.ordnen(ziel, &soll, &weg)?;
        self.schreiben(ziel, &soll)
    }

    /// Nach einem Ordnerwechsel (oder dessen Rückgängig) haben verschobene Fotos neue Kennungen.
    /// Ihre fertigen Bilder im Zielordner werden über `stand.datei` wieder zugeordnet, damit sie
    /// liegen bleiben (auch nach „Ganz von vorn“ und beim Rückgängig-Machen).
    fn umgezogene_verknuepfen(&self, ziel: &mut Ziel, bilder: &[Bild]) {
        let belegt: HashSet<FotoId> = ziel
            .eigene(&self.auswahl.id)
            .map(|(_, d)| d.foto.clone())
            .collect();
        let nach_datei: HashMap<&str, &FotoId> = self
            .auswahl
            .fotos
            .iter()
            .filter_map(|(id, stand)| Some((stand.datei.as_deref()?, id)))
            .collect();
        let mut umstellen = Vec::new();
        for (pfad, d) in ziel.eigene(&self.auswahl.id) {
            if self.auswahl.fotos.contains_key(&d.foto) {
                continue;
            }
            if let Some(&neu_id) = nach_datei.get(pfad.as_str())
                && !belegt.contains(neu_id)
            {
                umstellen.push((pfad.clone(), d.foto.clone(), neu_id.clone()));
            }
        }
        for (pfad, alt_id, neu_id) in umstellen {
            let neues_rezept = bilder
                .iter()
                .find(|b| b.info.id == neu_id)
                .and_then(|bild| {
                    let bisher = ziel.rezept(&pfad)?;
                    (!bisher.is_empty() && *bisher == rezept_mit_id(self.auswahl, bild, &alt_id))
                        .then(|| rezept(self.auswahl, bild))
                });
            if let Some(d) = ziel.eintrag(&pfad) {
                d.foto = neu_id;
                if let Some(r) = neues_rezept {
                    d.rezept = r;
                }
            }
        }
    }

    /// Fehlt eine Datei, die laut Stand da ist, hat sie jemand gelöscht (S58).
    fn geloeschte(&mut self, ziel: &mut Ziel) {
        for (pfad, foto) in ziel.verschwundene(&self.auswahl.id) {
            let stand = self.auswahl.fotos.get(&foto);
            if ziel.liste_sicher && stand.is_some_and(|s| s.datei.is_some()) {
                // Der Eintrag bleibt, bis der Stand davon weiß. Sonst käme das Bild zurück,
                // wenn das Programm vorher endet.
                self.ergebnis.geloescht.push(foto);
            } else {
                ziel.vergessen(&pfad);
            }
        }
    }

    /// Legt für jedes Bild Nummer und Namen fest.
    fn planen<'b>(
        &self,
        ziel: &Ziel,
        fertige: Vec<&'b Bild>,
        weg: &[String],
        neu_zaehlen: bool,
    ) -> Result<Vec<Soll<'b>>, Fehler> {
        let name = &self.auswahl.ablage.name;
        let mit_nummer = name.teile.contains(&Baustein::Nummer);
        let jetzige: HashMap<_, _> = ziel
            .eigene(&self.auswahl.id)
            .map(|(pfad, d)| (d.foto.clone(), (pfad.clone(), d.nummer)))
            .collect();
        let mut naechste = if neu_zaehlen {
            0
        } else {
            let hoechste = ziel
                .eigene(&self.auswahl.id)
                .filter(|(pfad, _)| !weg.contains(pfad))
                .filter_map(|(_, d)| d.nummer)
                .max();
            hoechste.map_or(0, |n| n.saturating_add(1))
        };
        let mut wuensche = Vec::new();
        for bild in fertige {
            let bisher = jetzige.get(&bild.info.id);
            let nummer = mit_nummer.then(|| {
                let alte = bisher.and_then(|(_, nr)| *nr).filter(|_| !neu_zaehlen);
                alte.unwrap_or_else(|| {
                    naechste += 1;
                    naechste - 1
                })
            });
            let ordner = match bild.bearbeitung.lage {
                _ if !self.auswahl.ablage.getrennt => "",
                Lage::Hochkant => "Hochkant/",
                Lage::Quer | Lage::Ganz => "Quer/",
            };
            let angaben = Angaben {
                foto: &bild.info,
                platz: nummer.unwrap_or(0),
                ordner: &bild.ordner,
                ort: &bild.ort,
                auswahl: &self.auswahl.name,
            };
            let soll = Soll {
                bild,
                rezept: rezept(self.auswahl, bild),
                nummer,
                pfad: String::new(),
            };
            wuensche.push((soll, ordner, dateiname(name, angaben)));
        }

        // Wer schon passend heißt, behält seinen Namen, auch mit „ (2)“ am Ende.
        let mut belegt = ziel.fremde(&self.auswahl.id)?;
        let dabei: HashSet<_> = wuensche.iter().map(|(s, _, _)| &s.bild.info.id).collect();
        belegt.extend(
            ziel.eigene(&self.auswahl.id)
                .filter(|(pfad, d)| !dabei.contains(&d.foto) && !weg.contains(pfad))
                .map(|(pfad, _)| pfad.to_lowercase()),
        );
        for (soll, ordner, wunsch) in &mut wuensche {
            let Some((pfad, _)) = jetzige.get(&soll.bild.info.id) else {
                continue;
            };
            let passt = pfad
                .strip_prefix(&**ordner)
                .and_then(|rest| rest.strip_suffix(".jpg"))
                .is_some_and(|name| !name.contains('/') && ist_fassung(name, wunsch));
            if passt && belegt.insert(pfad.to_lowercase()) {
                soll.pfad.clone_from(pfad);
            }
        }
        for (soll, ordner, wunsch) in &mut wuensche {
            if soll.pfad.is_empty() {
                let pfad = |name: &str| format!("{ordner}{name}.jpg");
                let name = eindeutig(wunsch, |n| belegt.contains(&pfad(n).to_lowercase()));
                soll.pfad = pfad(&name);
                belegt.insert(soll.pfad.to_lowercase());
            }
        }
        Ok(wuensche.into_iter().map(|(soll, _, _)| soll).collect())
    }

    /// Räumt weg, benennt um und holt aus dem Papierkorb zurück. Tauschen zwei Bilder ihre
    /// Namen, geht das über einen Zwischennamen.
    fn ordnen(&self, ziel: &mut Ziel, soll: &[Soll], weg: &[String]) -> Result<(), Fehler> {
        for pfad in weg {
            ziel.wegwerfen(pfad, self.umgebung.jetzt);
        }
        let jetzige: HashMap<_, _> = ziel
            .eigene(&self.auswahl.id)
            .map(|(pfad, d)| (d.foto.clone(), pfad.clone()))
            .collect();
        let besetzt: BTreeSet<_> = jetzige.values().map(|p| p.to_lowercase()).collect();
        let papierkorb = ziel.im_papierkorb(&self.auswahl.id);
        let mut spaeter = Vec::new();
        for s in soll {
            let foto = &s.bild.info.id;
            if let Some(jetzt) = jetzige.get(foto) {
                ziel.nummer_setzen(jetzt, s.nummer);
                if *jetzt == s.pfad {
                    continue;
                }
                if besetzt.contains(&s.pfad.to_lowercase()) {
                    let zwischen = ziel::zwischenname(&self.auswahl.id, foto);
                    ziel.vormerken(jetzt, &zwischen);
                    spaeter.push((zwischen, s));
                } else {
                    ziel.vormerken(jetzt, &s.pfad);
                }
            } else if let Some(alt) = papierkorb.get(&(foto.clone(), s.rezept.clone())) {
                spaeter.push((alt.clone(), s));
            }
        }
        ziel.ausfuehren()?;
        for (von, s) in spaeter {
            ziel.vormerken(&von, &s.pfad);
            ziel.nummer_setzen(&s.pfad, s.nummer);
        }
        ziel.ausfuehren()
    }

    fn schreiben(&mut self, ziel: &mut Ziel, soll: &[Soll]) -> Result<(), Fehler> {
        let offen: Vec<_> = soll
            .iter()
            .filter(|s| ziel.rezept(&s.pfad) != Some(&s.rezept))
            .collect();
        for (nr, gruppe) in offen.chunks(self.umgebung.gleichzeitig.max(1)).enumerate() {
            // Eine Gruppe wird immer fertig, sonst käme bei schnellen Entscheidungen nie etwas an.
            if nr > 0 && !(self.umgebung.weiter)() {
                self.ergebnis.abgebrochen = true;
                return Ok(());
            }
            let rechnen = self.umgebung.rechnen;
            let fertig: Vec<_> = std::thread::scope(|bereich| {
                let faeden: Vec<_> = gruppe
                    .iter()
                    .map(|s| bereich.spawn(|| rechnen(s.bild)))
                    .collect();
                faeden
                    .into_iter()
                    .map(|f| {
                        f.join()
                            .unwrap_or_else(|_| Err("Unerwarteter Fehler beim Rechnen.".into()))
                    })
                    .collect()
            });
            let mut fehler = None;
            for (s, jpeg) in gruppe.iter().zip(fertig) {
                let foto = s.bild.info.id.clone();
                let jpeg = match jpeg {
                    Ok(jpeg) => jpeg,
                    Err(grund) => {
                        self.ergebnis.misslungen.push((foto, grund));
                        continue;
                    }
                };
                let platz = (self.umgebung.frei)(&ziel.wurzel);
                if platz.is_some_and(|frei| frei < jpeg.len() as u64 + RESERVE) {
                    fehler = Some(Fehler::Voll);
                    break;
                }
                let neu = |abdruck| Geschrieben {
                    auswahl: self.auswahl.id.clone(),
                    foto,
                    rezept: s.rezept.clone(),
                    abdruck,
                    nummer: s.nummer,
                    von: None,
                    ersetzt: None,
                    entfernt: None,
                    mehr: kern::auswahl::Mehr::new(),
                };
                if let Err(e) = ziel.hinlegen(&s.pfad, &jpeg, self.umgebung.jetzt, neu) {
                    fehler = Some(e);
                    break;
                }
            }
            // Was vor einem Fehler fertig wurde, kommt noch an seinen Platz.
            ziel.ausfuehren()?;
            if let Some(fehler) = fehler {
                return Err(fehler);
            }
        }
        Ok(())
    }
}

/// Kennzahl für alles, was im Bild zu sehen ist. Ändert sie sich, wird es neu gerechnet.
fn rezept(auswahl: &Auswahl, bild: &Bild) -> String {
    rezept_mit_id(auswahl, bild, &bild.info.id)
}

fn rezept_mit_id(auswahl: &Auswahl, bild: &Bild, id: &FotoId) -> String {
    let mut bearbeitung = bild.bearbeitung.clone();
    // Hilfslinien sieht man nur beim Zuschneiden
    bearbeitung.hilfslinie = kern::auswahl::Hilfslinie::default();
    let ablage = &auswahl.ablage;
    let text = &auswahl.text;
    if !text.an || !text.notiz {
        bearbeitung.notiz = String::new();
    }
    if !text.an {
        bearbeitung.textplatz = None;
    }
    let alles = json!([
        id,
        bearbeitung,
        [auswahl.rahmen.breite, auswahl.rahmen.hoehe],
        auswahl.volle_aufloesung,
        ablage.qualitaet,
        ablage.hoechstgroesse_an.then_some(ablage.hoechstgroesse_mb),
        text.an.then_some((text, &bild.stil)),
        (text.an && text.ort).then_some(&bild.ort),
    ]);
    kennzahl(&alles.to_string())
}

/// FNV-1a. Muss über alle Programmfassungen gleich bleiben, anders als der Hash von Rust.
fn kennzahl(text: &str) -> String {
    let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
    });
    format!("{hash:016x}")
}

/// Einträge nach Foto und Rezept
type Papierkorb = BTreeMap<(FotoId, String), String>;
