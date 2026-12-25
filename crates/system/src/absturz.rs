//! Schreibt das Protokoll und hält Abstürze fest, damit der nächste Start sie melden kann (G11, G12).
//! Das Protokoll bleibt auf diesem PC. Was davon in eine Meldung kommt, entscheidet
//! [`crate::melden`].
#![allow(clippy::disallowed_methods)] // eigene Dateien des Programms, nie ein Foto

use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write as _};
use std::panic::{self, PanicHookInfo};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Ab dieser Größe beginnt ein neues Protokoll, das vorige bleibt daneben liegen.
const HOECHSTENS: u64 = 512 * 1024;
/// So viel vom Ende zählt für eine Meldung.
const ENDE: u64 = 64 * 1024;
/// Steht in der Zeile eines Absturzes zwischen Zeit und Stelle.
pub(crate) const ABSTURZ: &str = " ABSTURZ ";
pub(crate) const FEHLER: &str = " FEHLER ";
/// Dahinter beginnt der Text der Zeile.
pub(crate) const TEXT: &str = " | ";

/// Eine Zeile je Fehler. Geht das Schreiben schief, läuft das Programm weiter.
#[derive(Clone, Debug)]
pub struct Protokoll {
    datei: PathBuf,
    /// liegt da, wenn das Programm abgestürzt ist
    merker: PathBuf,
    /// Datum und Uhrzeit für die Zeile
    uhr: fn() -> String,
}

impl Protokoll {
    pub fn neu(datei: PathBuf, uhr: fn() -> String) -> Self {
        let merker = datei.with_file_name("abgestuerzt");
        Self { datei, merker, uhr }
    }

    pub fn datei(&self) -> &Path {
        &self.datei
    }

    pub fn fehler(&self, text: &str) {
        self.zeile(FEHLER, "", text);
    }

    /// Hält einen Absturz fest. `haupt`: Er beendet das Programm. In den Arbeitern wird er
    /// aufgefangen, etwa bei einem beschädigten Foto, dann steht er nur im Protokoll.
    pub fn absturz(&self, stelle: &str, text: &str, haupt: bool) {
        self.zeile(ABSTURZ, stelle, text);
        if haupt {
            // Mehr geht hier nicht, wenn auch das scheitert
            let _ = fs::write(&self.merker, "");
        }
    }

    fn zeile(&self, art: &str, stelle: &str, text: &str) {
        let mut zeile = (self.uhr)() + art + stelle + TEXT;
        // Ein Umbruch im Text könnte sonst wie eine eigene Zeile aussehen
        for zeichen in text.chars() {
            match zeichen {
                z if z.is_control() => zeile.push(' '),
                z => zeile.push(z),
            }
        }
        let _ = writeln!(zeile);
        // Wohin sollte ein Fehler beim Aufschreiben von Fehlern gemeldet werden?
        let _ = self.anhaengen(&zeile);
    }

    fn anhaengen(&self, zeile: &str) -> io::Result<()> {
        if let Some(ordner) = self.datei.parent() {
            fs::create_dir_all(ordner)?;
        }
        if fs::metadata(&self.datei).is_ok_and(|m| m.len() > HOECHSTENS) {
            fs::rename(&self.datei, self.datei.with_extension("vorher.log"))?;
        }
        let mut datei = File::options()
            .append(true)
            .create(true)
            .open(&self.datei)?;
        datei.write_all(zeile.as_bytes())
    }

    /// Die letzten Zeilen, die erste davon ist vielleicht angeschnitten. Leer, wenn es nie einen
    /// Fehler gab.
    pub fn ende(&self) -> String {
        let lesen = || {
            let mut datei = File::open(&self.datei)?;
            let ab = datei.metadata()?.len().saturating_sub(ENDE);
            datei.seek(SeekFrom::Start(ab))?;
            let mut daten = Vec::new();
            datei.take(ENDE).read_to_end(&mut daten)?;
            io::Result::Ok(String::from_utf8_lossy(&daten).into_owned())
        };
        lesen().unwrap_or_default()
    }

    /// Ist das Programm beim letzten Mal abgestürzt? Gemeldet wird das nur einmal.
    pub fn war_abgestuerzt(&self) -> bool {
        fs::remove_file(&self.merker).is_ok()
    }

    /// Ab jetzt kommt jeder Absturz ins Protokoll.
    pub fn bei_absturz(self: &Arc<Self>) {
        let (protokoll, bisher) = (self.clone(), panic::take_hook());
        panic::set_hook(Box::new(move |info| {
            let haupt = std::thread::current().name() == Some("main");
            protokoll.absturz(&stelle(info), wortlaut(info), haupt);
            bisher(info);
        }));
    }
}

fn wortlaut<'a>(info: &'a PanicHookInfo<'_>) -> &'a str {
    info.payload_as_str().unwrap_or("ohne Text")
}

fn stelle(info: &PanicHookInfo<'_>) -> String {
    info.location().map_or_else(String::new, |ort| {
        format!("{}:{}", kurz(ort.file()), ort.line())
    })
}

/// Nur der Teil, der zum Quelltext gehört. Fremde Pakete liegen auf dem Rechner, der das Programm
/// übersetzt hat, in dessen Benutzerordner.
fn kurz(datei: &str) -> String {
    let datei = datei.replace('\\', "/");
    if let Some((_, rest)) = datei.split_once("/registry/src/") {
        return rest.split_once('/').map_or("", |(_, rest)| rest).to_owned();
    }
    if let Some((_, rest)) = datei.split_once("/library/") {
        return format!("library/{rest}");
    }
    match datei.rfind("crates/") {
        Some(ab) => datei[ab..].to_owned(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn protokoll(ordner: &Path) -> Protokoll {
        Protokoll::neu(ordner.join("Neu").join("protokoll.log"), || {
            "gestern".into()
        })
    }

    #[test]
    fn absturz_wird_genau_einmal_gemeldet() {
        let ordner = tempfile::tempdir().unwrap();
        let p = protokoll(ordner.path());
        assert!(!p.war_abgestuerzt() && p.ende().is_empty());
        p.absturz("crates/bild/src/laden.rs:7", "kaputtes Foto", false);
        assert!(!p.war_abgestuerzt(), "aufgefangen");
        p.absturz("crates/kern/src/zustand.rs:12", "eins\nzwei", true);
        assert!(p.war_abgestuerzt());
        assert!(!p.war_abgestuerzt());
        assert_eq!(
            p.ende(),
            "gestern ABSTURZ crates/bild/src/laden.rs:7 | kaputtes Foto\n\
             gestern ABSTURZ crates/kern/src/zustand.rs:12 | eins zwei\n"
        );
    }

    #[test]
    fn protokoll_waechst_nicht_ohne_ende() {
        let ordner = tempfile::tempdir().unwrap();
        let p = protokoll(ordner.path());
        p.fehler("erster");
        fs::write(p.datei(), "ä".repeat(HOECHSTENS as usize)).unwrap();
        assert!(p.ende().len() as u64 <= ENDE);
        p.fehler("letzter");
        assert_eq!(p.ende(), "gestern FEHLER  | letzter\n");
        let vorher = p.datei().with_extension("vorher.log");
        assert!(vorher.metadata().unwrap().len() > HOECHSTENS);
    }

    #[test]
    fn stelle_nennt_nur_quelltext() {
        for (datei, soll) in [
            (
                "crates\\kern\\src\\zustand.rs",
                "crates/kern/src/zustand.rs",
            ),
            (
                "C:\\Users\\Jörg\\Programme\\crates\\app\\src\\main.rs",
                "crates/app/src/main.rs",
            ),
            (
                "C:\\Users\\Jörg\\.cargo\\registry\\src\\index.crates.io-1949\\egui-0.38.0\\src\\ui.rs",
                "egui-0.38.0/src/ui.rs",
            ),
            (
                "/rustc/abc/library/core/src/option.rs",
                "library/core/src/option.rs",
            ),
            ("C:\\Users\\Jörg\\x.rs", ""),
        ] {
            assert_eq!(kurz(datei), soll);
        }
    }
}
