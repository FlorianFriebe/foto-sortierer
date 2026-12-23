//! Eigene Dateien so schreiben, dass nach einem Abbruch immer eine lesbare Fassung daliegt.
//!
//! Neben `x.json` liegen `x.vorher.json` (vorige Fassung) und kurz `x.neu.json` (im Entstehen).
#![allow(clippy::disallowed_methods)] // schreibt nur eigene Dateien, nie Fotos

use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use kern::auswahl::FASSUNG;
use serde::de::DeserializeOwned;
use serde_json::Value;

#[derive(Debug)]
pub enum Fehler {
    Datei(PathBuf, io::Error),
    /// Eine neuere Fassung des Programms hat die Datei geschrieben. Sie bleibt, wie sie ist.
    NeuereFassung(PathBuf),
}

impl std::fmt::Display for Fehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Datei(pfad, e) => write!(f, "{}: {e}", pfad.display()),
            Self::NeuereFassung(pfad) => write!(
                f,
                "{} stammt von einer neueren Fassung des Programms und bleibt unverändert.",
                pfad.display()
            ),
        }
    }
}

impl std::error::Error for Fehler {}

/// Ergebnis des Lesens.
#[derive(Clone, Debug, PartialEq)]
pub enum Gelesen<T> {
    /// Es gibt keine Datei.
    Nichts,
    Da(T),
    /// Die Datei war unlesbar und liegt jetzt daneben. Das hier ist die vorige Fassung.
    Vorige(T),
    /// Keine Fassung war lesbar, alle liegen jetzt daneben.
    Verloren,
}

/// `x.json` wird zu `x.<zusatz>.json`.
pub(super) fn neben(pfad: &Path, zusatz: &str) -> PathBuf {
    let name = pfad.file_stem().unwrap_or_default().to_string_lossy();
    pfad.with_file_name(format!("{name}.{zusatz}.json"))
}

/// Virenscanner halten frisch geschriebene Dateien manchmal kurz fest.
pub(crate) fn umbenennen(von: &Path, nach: &Path) -> io::Result<()> {
    let mut versuche = 0;
    loop {
        match fs::rename(von, nach) {
            Err(e) if e.kind() == ErrorKind::PermissionDenied && versuche < 5 => {
                versuche += 1;
                std::thread::sleep(Duration::from_millis(20 * versuche));
            }
            ergebnis => return ergebnis,
        }
    }
}

pub fn schreiben(pfad: &Path, inhalt: &[u8]) -> io::Result<()> {
    schreiben_mit(pfad, inhalt, || Ok(()))
}

/// `halt` läuft vor jedem Schritt. Tests brechen damit an jeder Stelle ab.
fn schreiben_mit(
    pfad: &Path,
    inhalt: &[u8],
    mut halt: impl FnMut() -> io::Result<()>,
) -> io::Result<()> {
    if let Some(ordner) = pfad.parent() {
        fs::create_dir_all(ordner)?;
    }
    let neu = neben(pfad, "neu");
    halt()?;
    let mut datei = File::create(&neu)?;
    for teil in inhalt.chunks(inhalt.len() / 4 + 1) {
        halt()?;
        datei.write_all(teil)?;
    }
    halt()?;
    // erst wenn alles wirklich auf der Platte ist, darf die vorige Fassung weichen
    datei.sync_all()?;
    drop(datei);
    halt()?;
    if pfad.try_exists()? {
        umbenennen(pfad, &neben(pfad, "vorher"))?;
    }
    halt()?;
    umbenennen(&neu, pfad)
}

/// Bringt ältere Fassungen auf den heutigen Aufbau.
fn umwandeln(wert: &mut Value) {
    if let Some(felder) = wert.as_object_mut() {
        // Fassung 1 ist die erste, bisher ist nichts umzuwandeln.
        felder.entry("version").or_insert_with(|| FASSUNG.into());
    }
}

/// Legt eine unlesbare Datei daneben, ohne etwas zu überschreiben.
fn zur_seite(pfad: &Path) -> io::Result<()> {
    let mut nr = 1;
    loop {
        let ziel = neben(pfad, &format!("unlesbar-{nr}"));
        if !ziel.try_exists()? {
            return umbenennen(pfad, &ziel);
        }
        nr += 1;
    }
}

pub fn lesen<T: DeserializeOwned>(pfad: &Path) -> Result<Gelesen<T>, Fehler> {
    let mut unlesbar = false;
    // Fehlt die Datei selbst, brach das Schreiben zwischen den Umbenennungen ab. Dann ist
    // „neu“ vollständig. War es noch im Entstehen, ist es kein gültiges JSON.
    for (nr, ort) in [pfad.to_owned(), neben(pfad, "neu"), neben(pfad, "vorher")]
        .iter()
        .enumerate()
    {
        let fehler = |e| Fehler::Datei(ort.clone(), e);
        let inhalt = match fs::read(ort) {
            Ok(inhalt) => inhalt,
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(e) => return Err(fehler(e)),
        };
        let wert = serde_json::from_slice::<Value>(&inhalt).ok();
        let neuer = wert
            .as_ref()
            .and_then(|w| w["version"].as_u64())
            .is_some_and(|v| v > u64::from(FASSUNG));
        let gelesen = wert.and_then(|mut wert| {
            umwandeln(&mut wert);
            serde_json::from_value(wert).ok()
        });
        match gelesen {
            Some(wert) => {
                if nr == 1 {
                    umbenennen(ort, pfad).map_err(fehler)?;
                }
                return Ok(if unlesbar {
                    Gelesen::Vorige(wert)
                } else {
                    Gelesen::Da(wert)
                });
            }
            None if neuer => return Err(Fehler::NeuereFassung(ort.clone())),
            None if nr == 1 => {}
            None => {
                zur_seite(ort).map_err(fehler)?;
                unlesbar = true;
            }
        }
    }
    Ok(if unlesbar {
        Gelesen::Verloren
    } else {
        Gelesen::Nichts
    })
}

/// Verschiebt eine Datei mit allen Fassungen in einen anderen eigenen Ordner.
pub(super) fn verschieben(pfad: &Path, ordner: &Path) -> io::Result<()> {
    fs::create_dir_all(ordner)?;
    for ort in [neben(pfad, "neu"), neben(pfad, "vorher"), pfad.to_owned()] {
        if let Some(name) = ort.file_name()
            && ort.try_exists()?
        {
            umbenennen(&ort, &ordner.join(name))?;
        }
    }
    Ok(())
}

/// Für den Zwischenspeicher: ohne vorige Fassung, aber nie halb geschrieben.
pub(crate) fn ersetzen(pfad: &Path, inhalt: &[u8]) -> io::Result<()> {
    if let Some(ordner) = pfad.parent() {
        fs::create_dir_all(ordner)?;
    }
    // Zwei Arbeiter können gleichzeitig dasselbe Bild ablegen.
    static NUMMER: AtomicU64 = AtomicU64::new(0);
    let nummer = NUMMER.fetch_add(1, Ordering::Relaxed);
    let teil = pfad.with_extension(format!("{}-{nummer}.teil", std::process::id()));
    fs::write(&teil, inhalt)?;
    umbenennen(&teil, pfad)
}

/// Entfernt eine Datei aus dem Zwischenspeicher. Das ist die einzige Stelle im Programm, die
/// etwas endgültig löscht, deshalb nur mit bekannter Endung und direkt in `zwischen`.
pub(crate) fn zwischen_entfernen(zwischen: &Path, pfad: &Path) -> io::Result<()> {
    let endung = pfad.extension().and_then(|e| e.to_str());
    if pfad.parent() != Some(zwischen)
        || !matches!(endung, Some("vorschau" | "daten" | "teil" | "merkmale"))
    {
        return Err(ErrorKind::InvalidInput.into());
    }
    fs::remove_file(pfad)
}

/// Öffnet die Sperrdatei, ohne ihren Inhalt anzufassen.
pub(crate) fn zum_sperren(pfad: &Path) -> io::Result<File> {
    if let Some(ordner) = pfad.parent() {
        fs::create_dir_all(ordner)?;
    }
    File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(pfad)
}

/// Für kurze Angaben, die nach dem Ende des Programms nichts mehr bedeuten.
pub(crate) fn kurz_schreiben(pfad: &Path, inhalt: &str) -> io::Result<()> {
    fs::write(pfad, inhalt)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fassung(nr: u32) -> Vec<u8> {
        json!({ "version": 1, "nr": nr, "text": "ä".repeat(500) })
            .to_string()
            .into_bytes()
    }

    fn nr(gelesen: Gelesen<Value>) -> u64 {
        match gelesen {
            Gelesen::Da(w) => w["nr"].as_u64().unwrap(),
            anderes => panic!("{anderes:?}"),
        }
    }

    #[test]
    fn abbruch_an_jeder_stelle_laesst_eine_lesbare_fassung() {
        // ob es vorher keine, eine oder zwei Fassungen gab
        for vorhanden in 0..3 {
            let mut stelle = 0;
            loop {
                let ordner = tempfile::tempdir().unwrap();
                let pfad = ordner.path().join("a.json");
                for nr in 1..=vorhanden {
                    schreiben(&pfad, &fassung(nr)).unwrap();
                }
                let mut noch = stelle;
                let fertig = schreiben_mit(&pfad, &fassung(9), || {
                    if noch == 0 {
                        return Err(io::Error::other("Strom weg"));
                    }
                    noch -= 1;
                    Ok(())
                })
                .is_ok();
                let gelesen = lesen::<Value>(&pfad).unwrap();
                if vorhanden == 0 && gelesen == Gelesen::Nichts {
                    assert!(!fertig);
                } else {
                    let nr = nr(gelesen);
                    assert!(nr == 9 || !fertig && nr == u64::from(vorhanden));
                }
                // danach geht es normal weiter
                schreiben(&pfad, &fassung(10)).unwrap();
                assert_eq!(nr_von(&pfad), 10);
                if fertig {
                    break;
                }
                stelle += 1;
            }
            assert!(stelle >= 7);
        }
    }

    fn nr_von(pfad: &Path) -> u64 {
        nr(lesen(pfad).unwrap())
    }

    #[test]
    fn unlesbares_bleibt_daneben_liegen() {
        let ordner = tempfile::tempdir().unwrap();
        let pfad = ordner.path().join("a.json");
        schreiben(&pfad, &fassung(1)).unwrap();
        schreiben(&pfad, &fassung(2)).unwrap();
        fs::write(&pfad, "{\"version\":1,").unwrap();
        let Gelesen::Vorige(wert) = lesen::<Value>(&pfad).unwrap() else {
            panic!();
        };
        assert_eq!(wert["nr"], 1);
        assert!(neben(&pfad, "unlesbar-1").exists());

        fs::write(&pfad, "\0\0\0").unwrap();
        fs::write(neben(&pfad, "vorher"), "").unwrap();
        assert_eq!(lesen::<Value>(&pfad).unwrap(), Gelesen::Verloren);
        assert!(neben(&pfad, "unlesbar-2").exists());
        assert_eq!(lesen::<Value>(&pfad).unwrap(), Gelesen::Nichts);
    }

    #[test]
    fn neuere_fassung_wird_nicht_angefasst() {
        #[derive(Debug, serde::Deserialize)]
        struct Heute {
            #[serde(rename = "nr")]
            _nr: u32,
        }
        let ordner = tempfile::tempdir().unwrap();
        let pfad = ordner.path().join("a.json");
        let text = r#"{"version":2,"nr":"zwei"}"#;
        fs::write(&pfad, text).unwrap();
        assert!(matches!(
            lesen::<Heute>(&pfad),
            Err(Fehler::NeuereFassung(_))
        ));
        assert_eq!(fs::read_to_string(&pfad).unwrap(), text);
    }
}
