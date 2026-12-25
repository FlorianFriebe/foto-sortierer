//! Sucht, lädt und prüft neue Versionen (G9).
//!
//! Gesucht und geladen wird nur bei GitHub, nur aus diesem Projekt und nur über `https`. Eingesetzt
//! wird allein, was zu der Prüfsumme passt, die GitHub selbst zur Datei berechnet hat. Windows
//! erlaubt es, eine laufende `.exe` umzubenennen: Die alte bleibt daneben, bis die neue läuft.
#![allow(clippy::disallowed_methods)] // nur die eigene Programmdatei, nie ein Foto

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::sleep;
use std::time::Duration;

use kern::version::Version;
use serde_json::Value;
use sha2::{Digest, Sha256};
use thiserror::Error;

/// So heißt die Programmdatei in jeder Ausgabe.
pub const DATEI: &str = "Foto-Sortierer.exe";
const AUSGABEN: &str = "https://api.github.com/repos/FlorianFriebe/foto-sortierer/releases/latest";
const DATEIEN: &str = "https://github.com/FlorianFriebe/foto-sortierer/releases/download";
/// Größer ist das Programm nie.
const HOECHSTENS: u64 = 300 * 1024 * 1024;

/// Die Texte sind für Menschen. Ursachen nennt [`Fehler::ursache`].
#[derive(Debug, Error)]
pub enum Fehler {
    #[error("GitHub ist gerade nicht zu erreichen. Versuch es später noch einmal.")]
    KeineVerbindung(String),
    #[error("Das Laden ist abgebrochen. Du kannst es jederzeit noch einmal versuchen.")]
    Abgebrochen(String),
    #[error("Zu dieser Version fehlt die Prüfsumme. Sie wurde nicht geladen.")]
    KeinePruefsumme,
    #[error("Die geladene Datei stimmt nicht mit der Prüfsumme überein und wurde verworfen.")]
    FalschePruefsumme,
    #[error("Neben dem Programm lässt sich nichts speichern. Es bleibt bei der alten Version.")]
    KeinSchreibrecht(#[source] io::Error),
}

impl Fehler {
    /// Für das Protokoll
    pub fn ursache(&self) -> String {
        match self {
            Self::KeineVerbindung(grund) | Self::Abgebrochen(grund) => format!("{self} {grund}"),
            Self::KeinSchreibrecht(e) => format!("{self} {e}"),
            Self::KeinePruefsumme | Self::FalschePruefsumme => self.to_string(),
        }
    }
}

/// Woher neue Versionen kommen.
#[derive(Clone, Debug)]
pub struct Quelle {
    ausgaben: String,
    dateien: String,
    /// Etwas anderes nimmt curl nicht, auch nicht bei einer Weiterleitung.
    nur: &'static str,
}

impl Quelle {
    /// Die einzige im Programm
    pub fn github() -> Self {
        Self {
            ausgaben: AUSGABEN.into(),
            dateien: DATEIEN.into(),
            nur: "=https",
        }
    }

    /// Für Prüfungen: ein Server auf diesem Rechner, nie woanders.
    #[doc(hidden)]
    pub fn auf_diesem_rechner(port: u16) -> Self {
        Self {
            ausgaben: format!("http://127.0.0.1:{port}/latest"),
            dateien: format!("http://127.0.0.1:{port}/download"),
            nur: "=http",
        }
    }

    fn curl(&self) -> Command {
        let mut befehl = Command::new(curl());
        // -q zuerst: Eigene Einstellungen für curl auf diesem PC gelten hier nicht
        befehl.args(["-q", "--silent", "--show-error", "--location"]);
        befehl.args(["--max-redirs", "5", "--connect-timeout", "15"]);
        befehl.args(["--proto", self.nur, "--proto-redir", self.nur]);
        befehl.args(["--noproxy", "127.0.0.1"]);
        // GitHub antwortet nur, wenn sich das Programm nennt. Mehr erfährt es nicht.
        befehl.args(["--user-agent", "Foto-Sortierer"]);
        befehl.stdin(Stdio::null()).stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            befehl.creation_flags(0x0800_0000); // ohne schwarzes Fenster
        }
        befehl
    }
}

/// curl gehört zu Windows. Der volle Pfad sorgt dafür, dass keine gleichnamige Datei neben dem
/// Programm startet.
#[cfg(windows)]
fn curl() -> PathBuf {
    use std::os::windows::ffi::OsStringExt;
    use windows::Win32::System::SystemInformation::GetSystemDirectoryW;

    let mut platz = [0; 260];
    // SAFETY: Windows schreibt höchstens so viel, wie Platz ist.
    let laenge = unsafe { GetSystemDirectoryW(Some(&mut platz)) } as usize;
    let ordner = platz.get(..laenge).unwrap_or_default();
    PathBuf::from(OsString::from_wide(ordner)).join("curl.exe")
}

#[cfg(not(windows))]
fn curl() -> PathBuf {
    "curl".into()
}

/// Was gerade lädt, immer nur eins. Endet das Programm, endet auch das Laden.
#[derive(Clone, Debug, Default)]
pub struct Laufend {
    kind: Arc<Mutex<Option<Child>>>,
    /// Suchen und Laden warten aufeinander.
    reihe: Arc<Mutex<()>>,
}

impl Laufend {
    fn mit<R>(&self, tun: impl FnOnce(&mut Option<Child>) -> R) -> R {
        tun(&mut self.kind.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn an_der_reihe(&self) -> MutexGuard<'_, ()> {
        self.reihe.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn abbrechen(&self) {
        self.mit(|kind| {
            if let Some(kind) = kind {
                // Ist es schon zu Ende, ist das auch recht
                let _ = kind.kill();
            }
        });
    }

    /// Wartet auf curl und gibt zurück, was es zum Fehler sagt. `dabei` läuft immer wieder.
    fn abwarten(&self, mut dabei: impl FnMut()) -> Result<(), String> {
        loop {
            let ende = self.mit(|platz| match platz {
                Some(kind) => kind.try_wait().map_err(|e| e.to_string()),
                None => Err("schon beendet".into()),
            })?;
            let Some(ende) = ende else {
                dabei();
                sleep(Duration::from_millis(50));
                continue;
            };
            let mut grund = String::new();
            if let Some(Child {
                stderr: Some(text), ..
            }) = self.mit(Option::take)
            {
                let _ = text.take(2000).read_to_string(&mut grund);
            }
            return if ende.success() {
                Ok(())
            } else {
                Err(grund.trim().to_owned())
            };
        }
    }
}

/// Eine Ausgabe auf GitHub, die neuer ist als das laufende Programm.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ausgabe {
    pub version: Version,
    groesse: u64,
    /// SHA-256, `None`: GitHub nennt keine brauchbare
    pruefsumme: Option<String>,
}

impl Ausgabe {
    /// `None`, wenn die Antwort keine neuere Version mit einer Programmdatei nennt.
    fn aus(antwort: &str) -> Option<Self> {
        let daten: Value = serde_json::from_str(antwort).ok()?;
        let fertig = |feld: &str| daten[feld] != Value::Bool(true);
        let version = Version::aus_marke(daten["tag_name"].as_str()?)?;
        if !fertig("draft") || !fertig("prerelease") || version <= Version::laufende() {
            return None;
        }
        let dateien = daten["assets"].as_array()?;
        let datei = dateien.iter().find(|d| d["name"] == DATEI)?;
        let pruefsumme = datei["digest"].as_str().and_then(|d| {
            let hex = d.strip_prefix("sha256:")?.to_ascii_lowercase();
            (hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit())).then_some(hex)
        });
        Some(Self {
            version,
            groesse: datei["size"].as_u64()?,
            pruefsumme,
        })
    }
}

/// Fragt nach der neuesten Ausgabe. `None`: Es gibt keine neuere.
pub fn suchen(quelle: &Quelle, laufend: &Laufend) -> Result<Option<Ausgabe>, Fehler> {
    let _reihe = laufend.an_der_reihe();
    let mut befehl = quelle.curl();
    befehl.args(["--max-time", "30", "--max-filesize", "2000000"]);
    befehl.args(["--header", "Accept: application/vnd.github+json"]);
    // Nach der Antwort steht in der letzten Zeile, ob sie gilt
    befehl.args(["--write-out", "\n%{http_code}", &quelle.ausgaben]);
    let keine = |grund: String| Fehler::KeineVerbindung(grund);
    let mut kind = befehl
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| keine(e.to_string()))?;
    let aus = kind.stdout.take();
    laufend.mit(|platz| *platz = Some(kind));
    let mut antwort = String::new();
    let gelesen = aus.map(|a| a.take(4_000_000).read_to_string(&mut antwort));
    laufend.abwarten(|| {}).map_err(keine)?;
    if let Some(Err(e)) = gelesen {
        return Err(keine(e.to_string()));
    }
    match antwort.rsplit_once('\n') {
        Some((text, "200")) => Ok(Ausgabe::aus(text)),
        // Es ist noch nichts veröffentlicht
        Some((_, "404")) => Ok(None),
        Some((_, nummer)) => Err(keine(format!("Antwort {nummer}"))),
        None => Err(keine("Leere Antwort".into())),
    }
}

/// Die drei Dateien nebeneinander: laufend, frisch geladen, abgelöst.
struct Orte {
    exe: PathBuf,
    neu: PathBuf,
    alt: PathBuf,
}

impl Orte {
    fn von(exe: &Path) -> Self {
        let neben = |art: &str| {
            let mut name = exe.file_stem().unwrap_or_default().to_owned();
            name.push(art);
            exe.with_file_name(name)
        };
        Self {
            exe: exe.to_owned(),
            neu: neben(".neu.exe"),
            alt: neben(".alt.exe"),
        }
    }
}

/// Lädt eine Ausgabe, prüft sie und setzt sie an die Stelle von `exe`. Geht etwas schief, bleibt
/// `exe`, wie es ist. `fortschritt` bekommt Prozente.
pub fn laden(
    quelle: &Quelle,
    ausgabe: &Ausgabe,
    exe: &Path,
    laufend: &Laufend,
    fortschritt: impl FnMut(u8),
) -> Result<(), Fehler> {
    let Some(pruefsumme) = &ausgabe.pruefsumme else {
        return Err(Fehler::KeinePruefsumme);
    };
    let _reihe = laufend.an_der_reihe();
    let orte = Orte::von(exe);
    let ergebnis = holen(quelle, ausgabe, &orte.neu, laufend, fortschritt)
        .and_then(|()| pruefen(&orte.neu, ausgabe.groesse, pruefsumme))
        .and_then(|()| tauschen(&orte).map_err(Fehler::KeinSchreibrecht));
    if ergebnis.is_err() {
        // Bleibt sie liegen, räumt der nächste Start sie weg
        let _ = fs::remove_file(&orte.neu);
    }
    ergebnis
}

fn holen(
    quelle: &Quelle,
    ausgabe: &Ausgabe,
    neu: &Path,
    laufend: &Laufend,
    mut fortschritt: impl FnMut(u8),
) -> Result<(), Fehler> {
    if ausgabe.groesse > HOECHSTENS {
        return Err(Fehler::FalschePruefsumme);
    }
    // Ob sich hier etwas ablegen lässt, zeigt sich vor dem Laden
    File::create(neu).map_err(Fehler::KeinSchreibrecht)?;
    let mut befehl = quelle.curl();
    befehl.args(["--fail", "--max-time", "1800"]);
    befehl.args(["--speed-limit", "1000", "--speed-time", "30"]);
    let groesse = ausgabe.groesse.to_string();
    befehl
        .args(["--max-filesize", &groesse, "--output"])
        .arg(neu);
    // Die Adresse entsteht hier und kommt nicht aus der Antwort
    befehl.arg(format!(
        "{}/{}/{DATEI}",
        quelle.dateien,
        ausgabe.version.marke()
    ));
    let kind = befehl
        .stdout(Stdio::null())
        .spawn()
        .map_err(|e| Fehler::KeineVerbindung(e.to_string()))?;
    laufend.mit(|platz| *platz = Some(kind));
    let mut zuletzt = 0;
    let laenge = |datei: &Path| fs::metadata(datei).map_or(0, |m| m.len());
    laufend
        .abwarten(|| {
            let prozent = (laenge(neu) * 100 / ausgabe.groesse.max(1)).min(99) as u8;
            if prozent > zuletzt {
                zuletzt = prozent;
                fortschritt(prozent);
            }
        })
        .map_err(Fehler::Abgebrochen)
}

/// Ist es genau die Datei, zu der GitHub die Prüfsumme nennt, und ein Programm für Windows?
fn pruefen(datei: &Path, groesse: u64, pruefsumme: &str) -> Result<(), Fehler> {
    let summe = || -> io::Result<(u64, String)> {
        let (mut datei, mut rechner) = (File::open(datei)?, Sha256::new());
        let (mut platz, mut laenge) = (vec![0; 1 << 16], 0);
        loop {
            let n = datei.read(&mut platz)?;
            if n == 0 {
                break;
            }
            if laenge == 0 && !platz.starts_with(b"MZ") {
                return Ok((0, String::new()));
            }
            rechner.update(&platz[..n]);
            laenge += n as u64;
        }
        let hex = rechner.finalize().into_iter().map(|b| format!("{b:02x}"));
        Ok((laenge, hex.collect()))
    };
    let (laenge, summe) = summe().map_err(|e| Fehler::Abgebrochen(e.to_string()))?;
    if laenge == groesse && summe == pruefsumme {
        Ok(())
    } else {
        Err(Fehler::FalschePruefsumme)
    }
}

/// Legt die laufende Datei beiseite und setzt die neue an ihre Stelle.
fn tauschen(orte: &Orte) -> io::Result<()> {
    fs::rename(&orte.exe, &orte.alt)?;
    fs::rename(&orte.neu, &orte.exe).inspect_err(|_| {
        // Zurück, damit das Programm weiter startet
        let _ = fs::rename(&orte.alt, &orte.exe);
    })
}

/// Kopiert das Programm nach `ziel`, auch wenn dort schon eine ältere Fassung läuft.
pub(crate) fn ablegen(exe: &Path, ziel: &Path) -> io::Result<()> {
    let orte = Orte::von(ziel);
    let ablegen = || {
        fs::copy(exe, &orte.neu)?;
        if ziel.exists() {
            tauschen(&orte)?;
            // Läuft sie noch, räumt der nächste Start sie weg
            let _ = fs::remove_file(&orte.alt);
            return Ok(());
        }
        fs::rename(&orte.neu, ziel)
    };
    ablegen().inspect_err(|_| {
        let _ = fs::remove_file(&orte.neu);
    })
}

/// Räumt weg, was ein früheres Update neben dem Programm liegen ließ. Beim Neustart ist die alte
/// Fassung vielleicht noch dabei, sich zu beenden, darum mehrere Versuche.
pub fn aufraeumen(exe: &Path) {
    let orte = Orte::von(exe);
    for rest in [orte.neu, orte.alt] {
        for _ in 0..20 {
            match fs::remove_file(&rest) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => {
                    sleep(Duration::from_millis(500));
                }
                _ => break,
            }
        }
    }
}

/// Startet das Programm neu. Erst aufrufen, wenn dieses keinen Stand mehr sichert.
pub fn neu_starten(exe: &Path) -> io::Result<()> {
    Command::new(exe).spawn().map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn antwort(marke: &str, name: &str, digest: &str, mehr: &str) -> String {
        format!(
            r#"{{"tag_name":"{marke}",{mehr}"assets":[{{"name":"andere.zip","size":1}},
            {{"name":"{name}","size":5,"digest":{digest},
            "browser_download_url":"https://example.org/boese.exe"}}]}}"#
        )
    }

    #[test]
    fn nur_https_und_nur_dieses_projekt() {
        let quelle = Quelle::github();
        let projekt = "FlorianFriebe/foto-sortierer/releases/";
        for adresse in [&quelle.ausgaben, &quelle.dateien] {
            let haus = adresse.strip_prefix("https://").unwrap();
            let rest = haus
                .strip_prefix("github.com/")
                .or_else(|| haus.strip_prefix("api.github.com/repos/"));
            assert!(rest.unwrap().starts_with(projekt), "{adresse}");
        }
        let befehl = quelle.curl();
        let args: Vec<_> = befehl.get_args().map(|a| a.to_str().unwrap()).collect();
        assert_eq!(args[0], "-q");
        for schalter in ["--proto", "--proto-redir"] {
            let ort = args.iter().position(|a| *a == schalter).unwrap();
            assert_eq!(args[ort + 1], "=https");
        }
        assert!(!args.contains(&"--insecure") && !args.contains(&"-k"));
        #[cfg(windows)]
        assert!(Path::new(befehl.get_program()).is_absolute());
    }

    #[test]
    fn nur_neuere_fertige_ausgaben_zaehlen() {
        let summe = format!("\"sha256:{}\"", "Ab".repeat(32));
        let gut = Ausgabe::aus(&antwort("v99.1.0", DATEI, &summe, "")).unwrap();
        assert_eq!(gut.version.to_string(), "99.1.0");
        assert_eq!((gut.groesse, gut.pruefsumme), (5, Some("ab".repeat(32))));
        for (marke, name, mehr) in [
            ("v0.0.1", DATEI, ""),
            (&*Version::laufende().marke(), DATEI, ""),
            ("latest", DATEI, ""),
            ("v99.1.0/../../andere", DATEI, ""),
            ("v99.1.0", "Anderes.exe", ""),
            ("v99.1.0", DATEI, r#""draft":true,"#),
            ("v99.1.0", DATEI, r#""prerelease":true,"#),
        ] {
            let da = Ausgabe::aus(&antwort(marke, name, &summe, mehr));
            assert_eq!(da, None, "{marke} {name} {mehr}");
        }
        assert_eq!(Ausgabe::aus("<html>"), None);
    }

    #[test]
    fn unbrauchbare_pruefsummen_zaehlen_als_fehlend() {
        let kurz = format!("\"sha256:{}\"", "a".repeat(63));
        let fremd = format!("\"sha256:{}\"", "g".repeat(64));
        let andere = format!("\"sha1:{}\"", "a".repeat(64));
        for digest in ["null", "\"\"", "\"sha256:\"", &kurz, &fremd, &andere] {
            let ausgabe = Ausgabe::aus(&antwort("v99.1.0", DATEI, digest, "")).unwrap();
            assert_eq!(ausgabe.pruefsumme, None, "{digest}");
        }
    }

    #[test]
    fn pruefsumme_groesse_und_art_muessen_stimmen() {
        let ordner = tempfile::tempdir().unwrap();
        let datei = ordner.path().join("neu.exe");
        // SHA-256 von „MZabc“, berechnet mit sha256sum
        let summe = "b3c33302a88a0806b0ab0ba3be9dc102e6026a7bb82e11d1811c873d8aa64219";
        fs::write(&datei, "MZabc").unwrap();
        assert!(pruefen(&datei, 5, summe).is_ok());
        assert!(pruefen(&datei, 6, summe).is_err());
        assert!(pruefen(&datei, 5, &"0".repeat(64)).is_err());
        // Die richtige Summe, aber kein Programm
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        fs::write(&datei, "abc").unwrap();
        assert!(pruefen(&datei, 3, abc).is_err());
    }

    #[test]
    fn misslungener_tausch_laesst_das_programm_stehen() {
        let ordner = tempfile::tempdir().unwrap();
        let orte = Orte::von(&ordner.path().join("Fotos.exe"));
        fs::write(&orte.exe, "alt").unwrap();
        assert!(tauschen(&orte).is_err(), "es gibt keine neue");
        assert_eq!(fs::read(&orte.exe).unwrap(), b"alt");
        assert!(!orte.alt.exists());
    }

    #[test]
    fn ablegen_ersetzt_eine_aeltere_fassung() {
        let ordner = tempfile::tempdir().unwrap();
        let (exe, ziel) = (ordner.path().join("a.exe"), ordner.path().join("b.exe"));
        for inhalt in ["eins", "zwei"] {
            fs::write(&exe, inhalt).unwrap();
            ablegen(&exe, &ziel).unwrap();
            assert_eq!(fs::read(&ziel).unwrap(), inhalt.as_bytes());
            assert_eq!(fs::read_dir(ordner.path()).unwrap().count(), 2);
        }
    }
}
