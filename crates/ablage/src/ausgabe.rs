//! Der Abgleich: Im Zielordner liegt danach genau das, was entschieden ist.
//!
//! Verglichen wird, was da sein soll, mit der Liste der selbst geschriebenen Dateien. Alles
//! andere im Zielordner ist fremd und wird nie überschrieben, umbenannt oder entfernt.
//! Bricht der Abgleich ab, holt der nächste nach, was fehlt.
#![allow(clippy::disallowed_methods)] // schreibt nur in den Zielordner, beim Export neue Dateien

pub mod export;
mod papierkorb;
pub mod probe;
#[cfg(test)]
mod tests;
mod ziel;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};

use kern::auswahl::{Auswahl, Baustein, Bearbeitung, Entscheidung, FotoId, Lage, TextStil};
use kern::namen::{Angaben, dateiname, eindeutig, ist_fassung, natuerlich};
use kern::umzug::Zielkennungen;
use kern::zustand::FotoInfo;
use serde_json::json;

use crate::stand::{Fremd, Geschrieben, datei};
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
    /// Hier legt der Bilderrahmen-Swiper ab. Seine Bilder und sein Stand bleiben unberührt.
    Vorgaenger(PathBuf),
    Stand(datei::Fehler),
    /// Dort liegt ein fremder Stand. Verändert ist noch nichts.
    Fremd(Fremd),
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
            Self::Vorgaenger(ort) => vorgaenger(ort, f),
            Self::Stand(e) => e.fmt(f),
            Self::Fremd(_) => write!(f, "Im Zielordner liegt ein anderer Stand."),
            Self::Datei(pfad, e) => write!(f, "{}: {e}", pfad.display()),
        }
    }
}

impl std::error::Error for Fehler {}

fn vorgaenger(ort: &Path, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    let ort = ort.display();
    write!(
        f,
        "In {ort} liegen die Bilder aus dem Bilderrahmen-Swiper. Wähl einen anderen Ordner."
    )
}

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

/// Fotos stehen hier mit der Kennung, unter der sie der Zielordner führt. Zum Foto im Stand kommt
/// man mit [`Zielkennungen::foto`].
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
/// `raus` sind Fotos mit Ja, die sicher nicht mehr zur Auswahl gehören, siehe
/// [`Zustand::ausgeschlossen`](kern::zustand::Zustand::ausgeschlossen). Ihre Bilder kommen in den
/// Papierkorb und zurück, sobald die Fotos wieder dabei sind.
///
/// Darf nur einmal gleichzeitig laufen, auch nicht neben dem Sichern der Kopie.
pub fn abgleichen(
    auswahl: &Auswahl,
    bilder: &[Bild],
    raus: &BTreeSet<FotoId>,
    neu_zaehlen: bool,
    umgebung: &Umgebung,
) -> Ergebnis {
    let halt = &mut || Ok(());
    let kennungen = Zielkennungen::von(auswahl);
    if kennungen.gleich() {
        return mit_halt(auswahl, bilder, raus, neu_zaehlen, umgebung, halt);
    }
    // Der Zielordner führt umgezogene Fotos weiter unter ihrer früheren Kennung. So bleiben ihre
    // Bilder liegen, und die Liste passt zu jedem Stand, auch wenn sich der neue nicht sichern ließ.
    let mut auswahl = auswahl.clone();
    auswahl.fotos = std::mem::take(&mut auswahl.fotos)
        .into_iter()
        .map(|(foto, stand)| (kennungen.im_ziel(&foto).clone(), stand))
        .collect();
    let mut bilder = bilder.to_vec();
    for bild in &mut bilder {
        bild.info.id = kennungen.im_ziel(&bild.info.id).clone();
    }
    let raus = raus.iter().map(|f| kennungen.im_ziel(f).clone()).collect();
    mit_halt(&auswahl, &bilder, &raus, neu_zaehlen, umgebung, halt)
}

/// `halt` läuft vor jedem Schreiben. Tests brechen damit an jeder Stelle ab.
fn mit_halt(
    auswahl: &Auswahl,
    bilder: &[Bild],
    raus: &BTreeSet<FotoId>,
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
        raus,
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
    raus: &'a BTreeSet<FotoId>,
    umgebung: &'a Umgebung<'a>,
    ergebnis: &'a mut Ergebnis,
}

impl Lauf<'_> {
    fn los(&mut self, ziel: &mut Ziel, bilder: &[Bild], neu_zaehlen: bool) -> Result<(), Fehler> {
        ziel.papierkorb_leeren(self.umgebung.jetzt)?;
        self.geloeschte(ziel)?;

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
        let liegt: HashSet<_> = ziel
            .eigene(&self.auswahl.id)
            .map(|(_, d)| d.foto.clone())
            .collect();
        for bild in fertige.iter().filter(|b| !liegt.contains(&b.info.id)) {
            let rezept = rezept(self.auswahl, bild);
            ziel.wieder_aufnehmen(&self.auswahl.id, &bild.info.id, &rezept);
        }
        // Unveränderte Bilder müssen wir nicht bei jeder Entscheidung neu lesen.
        // Wird ein Platz doch gebraucht, vor dem Planen der Bewegungen prüfen.
        let (soll, weg) = loop {
            // Was weder gebraucht wird noch bleiben soll, kommt weg.
            let weg: Vec<_> = ziel
                .eigene(&self.auswahl.id)
                .filter(|(_, d)| {
                    let stand = self.auswahl.fotos.get(&d.foto);
                    !stand.is_some_and(|s| match s.entscheidung {
                        Some(e) => e == Entscheidung::Ja && !self.raus.contains(&d.foto),
                        None => s.bleibt,
                    })
                })
                .map(|(pfad, _)| pfad.clone())
                .collect();
            let plan = self.planen(ziel, &fertige, &weg, neu_zaehlen)?;
            if !self.geaenderte_schonen(ziel, &plan, &weg)? {
                break (plan, weg);
            }
        };
        self.ordnen(ziel, &soll, &weg)?;
        self.schreiben(ziel, &soll)
    }

    /// Von Hand geänderte Bilder bewegen wir nie. Solange sie zur Bearbeitung passen, bleiben sie
    /// das Bild ihres Fotos. Nach einem Nein oder einer neuen Bearbeitung liegen sie nur noch da,
    /// und ihr Name ist belegt. Dann braucht der Plan einen anderen Platz.
    ///
    /// Gibt zurück, ob neu zu planen ist. Das geht je Bild höchstens zweimal so.
    fn geaenderte_schonen(
        &self,
        ziel: &mut Ziel,
        plan: &[Soll],
        weg: &[String],
    ) -> Result<bool, Fehler> {
        let soll: HashMap<_, _> = plan.iter().map(|s| (&s.bild.info.id, s)).collect();
        let mut geaendert = Vec::new();
        for (pfad, d) in ziel.eigene(&self.auswahl.id) {
            let bild = soll.get(&d.foto);
            let ueberholt = weg.contains(pfad) || bild.is_some_and(|s| s.rezept != d.rezept);
            let woanders = bild.is_some_and(|s| s.pfad != *pfad);
            let bekannt = ziel::von_hand(d);
            if (ueberholt || woanders) && (bekannt || !ziel.unveraendert(pfad)?) {
                geaendert.push((pfad.clone(), ueberholt));
            }
        }
        for (pfad, ueberholt) in &geaendert {
            ziel.von_hand_merken(pfad);
            if *ueberholt {
                ziel.verlassen(pfad, self.umgebung.jetzt);
            }
        }
        Ok(!geaendert.is_empty())
    }

    /// Fehlt eine Datei, die laut Stand da ist, hat sie jemand gelöscht (S58).
    fn geloeschte(&mut self, ziel: &mut Ziel) -> Result<(), Fehler> {
        for (pfad, foto) in ziel.bestand(&self.auswahl.id)? {
            let stand = self.auswahl.fotos.get(&foto);
            if ziel.liste_sicher && stand.is_some_and(|s| s.datei.is_some()) {
                // Der Eintrag bleibt, bis der Stand davon weiß. Sonst käme das Bild zurück,
                // wenn das Programm vorher endet.
                self.ergebnis.geloescht.push(foto);
            } else {
                ziel.vergessen(&pfad);
            }
        }
        Ok(())
    }

    /// Legt für jedes Bild Nummer und Namen fest.
    fn planen<'b>(
        &self,
        ziel: &Ziel,
        fertige: &[&'b Bild],
        weg: &[String],
        neu_zaehlen: bool,
    ) -> Result<Vec<Soll<'b>>, Fehler> {
        let name = &self.auswahl.ablage.name;
        let mit_nummer = name.teile.contains(&Baustein::Nummer);
        let jetzige: HashMap<_, _> = ziel
            .eigene(&self.auswahl.id)
            .map(|(pfad, d)| {
                let fest = ziel::von_hand(d);
                (d.foto.clone(), (pfad.clone(), d.nummer, fest))
            })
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
        for &bild in fertige {
            let bisher = jetzige.get(&bild.info.id);
            let nummer = mit_nummer.then(|| {
                let alte = bisher.and_then(|(_, nr, _)| *nr).filter(|_| !neu_zaehlen);
                alte.unwrap_or_else(|| {
                    naechste += 1;
                    naechste - 1
                })
            });
            let ordner = match bild.bearbeitung.lage {
                _ if !self.auswahl.eigene_ordner() => "",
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
        // Zuerst die von Hand geänderten, sie bleiben unter jedem Namen.
        for (soll, _, _) in &mut wuensche {
            if let Some((pfad, _, true)) = jetzige.get(&soll.bild.info.id) {
                soll.pfad.clone_from(pfad);
                belegt.insert(pfad.to_lowercase());
            }
        }
        for (soll, ordner, wunsch) in &mut wuensche {
            let Some((pfad, _, false)) = jetzige.get(&soll.bild.info.id) else {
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
            ziel.wegwerfen(pfad, self.umgebung.jetzt)?;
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
                    let zwischen = ziel.freier_name(&ziel::zwischenname(&self.auswahl.id, foto))?;
                    ziel.vormerken(jetzt, &zwischen);
                    spaeter.push((zwischen, s));
                } else {
                    ziel.vormerken(jetzt, &s.pfad);
                }
            } else if let Some(alt) = papierkorb.get(&(foto.clone(), s.rezept.clone()))
                && ziel.unveraendert(alt)?
            {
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
        bild.info.id,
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
