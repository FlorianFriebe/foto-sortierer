//! Kopiert fertige Bilder an einen anderen Ort (S6, S52). Was dort schon liegt, bleibt.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use kern::namen::eindeutig;

use super::probe;

/// Wohin es geht und was der Export von außen braucht.
pub struct Export<'a> {
    /// Zielordner der Auswahl, aus dem kopiert wird
    pub aus: &'a Path,
    pub nach: &'a Path,
    /// Freier Platz in Bytes, `None` wenn unbekannt
    pub frei: &'a dyn Fn(&Path) -> Option<u64>,
    /// Gibt einer Datei einen neuen Namen, ersetzt dabei aber nie eine andere
    pub umbenennen: &'a dyn Fn(&Path, &Path) -> io::Result<()>,
    /// `false` hört vor dem nächsten Bild auf
    pub weiter: &'a dyn Fn() -> bool,
    /// So viele Bilder sind durch
    pub fertig: &'a dyn Fn(usize),
}

#[derive(Debug)]
pub enum Fehler {
    /// Mitten zwischen den fertigen Bildern lägen alle doppelt.
    ImZielordner,
    Fehlt(PathBuf),
    Voll(PathBuf),
    Schreibschutz(PathBuf),
    /// Dort legt der Bilderrahmen-Swiper ab.
    Vorgaenger(PathBuf),
    Datei(PathBuf, io::Error),
}

impl fmt::Display for Fehler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ImZielordner => write!(
                f,
                "In diesem Ordner liegen die fertigen Bilder schon. Wähl einen anderen."
            ),
            Self::Fehlt(ort) => write!(f, "Der Ordner {} ist nicht da.", ort.display()),
            Self::Voll(ort) => write!(f, "In {} ist kein Platz mehr.", ort.display()),
            Self::Schreibschutz(ort) => {
                write!(f, "In {} darf nichts gespeichert werden.", ort.display())
            }
            Self::Vorgaenger(ort) => super::vorgaenger(ort, f),
            Self::Datei(ort, e) => {
                write!(f, "In {} lässt sich nichts speichern: {e}.", ort.display())
            }
        }
    }
}

impl std::error::Error for Fehler {}

impl Fehler {
    fn aus(ort: &Path, fehler: super::Fehler) -> Self {
        let ort = ort.to_owned();
        match fehler {
            super::Fehler::Voll => Self::Voll(ort),
            super::Fehler::Schreibschutz(_) => Self::Schreibschutz(ort),
            super::Fehler::Vorgaenger(_) => Self::Vorgaenger(ort),
            super::Fehler::Datei(_, e) => Self::Datei(ort, e),
            _ => Self::Fehlt(ort),
        }
    }

    fn beim_schreiben(ort: &Path, e: io::Error) -> Self {
        // Mitten im Kopieren abgezogen
        if !ort.is_dir() {
            return Self::Fehlt(ort.to_owned());
        }
        Self::aus(ort, super::Fehler::aus(ort, e))
    }
}

#[derive(Debug, Default)]
pub struct Ergebnis {
    pub kopiert: usize,
    /// Im Zielordner nicht zu finden oder nicht lesbar
    pub fehlend: usize,
    pub abgebrochen: bool,
    /// Hier ging es nicht weiter
    pub fehler: Option<Fehler>,
}

/// Kopiert diese Dateien, angegeben wie in [`kern::auswahl::FotoStand::datei`]. `None` steht für
/// ein Bild, das noch nicht fertig ist.
///
/// Ein vorhandener Name bekommt eine Nummer, überschrieben wird nie etwas. Nach einem Fehler oder
/// Abbruch bleibt, was schon ganz kopiert ist.
pub fn exportieren(dateien: &[Option<String>], e: &Export<'_>) -> Ergebnis {
    let mut ergebnis = Ergebnis::default();
    let geht = pruefen(e);
    if geht.is_err() {
        ergebnis.fehler = geht.err();
        return ergebnis;
    }
    let mut belegt = HashSet::new();
    for (nr, datei) in dateien.iter().enumerate() {
        if !(e.weiter)() {
            ergebnis.abgebrochen = true;
            break;
        }
        let quelle = datei.as_ref().map(|datei| e.aus.join(datei));
        // Erst ganz lesen: Fehlt das Bild, entsteht am anderen Ort auch nichts.
        match quelle.and_then(|q| Some((fs::read(&q).ok()?, q))) {
            None => ergebnis.fehlend += 1,
            Some((inhalt, quelle)) => match kopieren(&inhalt, &quelle, e, &mut belegt) {
                Ok(()) => ergebnis.kopiert += 1,
                Err(fehler) => {
                    ergebnis.fehler = Some(Fehler::beim_schreiben(e.nach, fehler));
                    break;
                }
            },
        }
        (e.fertig)(nr + 1);
    }
    ergebnis
}

fn pruefen(e: &Export<'_>) -> Result<(), Fehler> {
    if !e.nach.is_dir() {
        return Err(Fehler::Fehlt(e.nach.to_owned()));
    }
    // Nur so fallen auch andere Schreibweisen desselben Ordners auf.
    if let (Ok(aus), Ok(nach)) = (e.aus.canonicalize(), e.nach.canonicalize())
        && nach.starts_with(aus)
    {
        return Err(Fehler::ImZielordner);
    }
    probe::pruefen(e.nach, e.frei).map_err(|f| Fehler::aus(e.nach, f))
}

/// Das Bild bekommt seinen Namen erst, wenn es ganz da ist. Endet das Programm mittendrin oder ist
/// der Stick weg, bleibt höchstens eine Arbeitsdatei, nie ein halbes Bild unter seinem Namen.
///
/// `belegt` sind Namen, die sich nicht anlegen ließen, obwohl nichts zu sehen war.
fn kopieren(
    inhalt: &[u8],
    quelle: &Path,
    e: &Export<'_>,
    belegt: &mut HashSet<String>,
) -> io::Result<()> {
    let teil = |t: Option<&OsStr>| t.map(|t| t.to_string_lossy().into_owned());
    let stamm = teil(quelle.file_stem()).unwrap_or_else(|| "Bild".into());
    let endung = teil(quelle.extension()).unwrap_or_else(|| "jpg".into());
    let (teil, datei) = beginnen(e.nach)?;
    let fertig = fuellen(datei, inhalt, quelle).and_then(|()| {
        loop {
            let name = eindeutig(&stamm, |name| {
                let datei = format!("{name}.{endung}");
                belegt.contains(&datei) || e.nach.join(datei).symlink_metadata().is_ok()
            });
            let name = format!("{name}.{endung}");
            match benennen(&teil, &e.nach.join(&name), e) {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => belegt.insert(name),
                ergebnis => return ergebnis,
            };
        }
    });
    fertig.inspect_err(|_| {
        // Eben erst angelegt, also sicher unsere.
        let _ = fs::remove_file(&teil);
    })
}

/// Legt eine neue Arbeitsdatei an. Was nach einem Absturz noch daliegt, bleibt unberührt.
fn beginnen(ordner: &Path) -> io::Result<(PathBuf, File)> {
    let mut nr = 1_u64;
    loop {
        let ort = ordner.join(format!(".foto-sortierer-{nr}.teil"));
        match File::create_new(&ort) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => nr += 1,
            ergebnis => return ergebnis.map(|datei| (ort, datei)),
        }
    }
}

/// Virenscanner halten frisch geschriebene Dateien manchmal kurz fest.
fn benennen(von: &Path, nach: &Path, e: &Export<'_>) -> io::Result<()> {
    let mut versuche = 0;
    loop {
        match (e.umbenennen)(von, nach) {
            Err(e) if e.kind() != io::ErrorKind::AlreadyExists && versuche < 5 => {
                versuche += 1;
                std::thread::sleep(Duration::from_millis(20 * versuche));
            }
            ergebnis => return ergebnis,
        }
    }
}

fn fuellen(mut datei: File, inhalt: &[u8], quelle: &Path) -> io::Result<()> {
    datei.write_all(inhalt)?;
    // Danach ordnen viele Bilderrahmen. Kann der Datenträger es nicht, stimmt das Bild trotzdem.
    if let Ok(zeit) = fs::metadata(quelle).and_then(|d| d.modified()) {
        let _ = datei.set_modified(zeit);
    }
    // Erst wenn alles wirklich auf dem Datenträger ist, darf das Bild so heißen.
    datei.sync_all()
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::collections::BTreeMap;
    use std::time::{Duration, SystemTime};

    use super::*;

    struct Test {
        ordner: tempfile::TempDir,
        fertig: Cell<usize>,
    }

    impl Test {
        /// Im Zielordner liegen zwei quere Bilder und ein hohes mit demselben Namen.
        fn neu() -> Self {
            let t = Self {
                ordner: tempfile::tempdir().unwrap(),
                fertig: Cell::new(0),
            };
            for ordner in ["Ziel/Quer", "Ziel/Hochkant", "USB"] {
                fs::create_dir_all(t.ordner.path().join(ordner)).unwrap();
            }
            for datei in ["Quer/a.jpg", "Quer/b.jpg", "Hochkant/a.jpg"] {
                fs::write(t.ziel().join(datei), datei).unwrap();
            }
            t
        }

        fn ziel(&self) -> PathBuf {
            self.ordner.path().join("Ziel")
        }

        fn usb(&self) -> PathBuf {
            self.ordner.path().join("USB")
        }

        fn los(&self, nach: &Path, weiter: &dyn Fn() -> bool) -> Ergebnis {
            let alle = ["Quer/a.jpg", "Quer/b.jpg", "Hochkant/a.jpg"];
            let alle: Vec<_> = alle.map(|d| Some(d.to_owned())).into();
            self.diese(&alle, nach, weiter)
        }

        fn diese(
            &self,
            dateien: &[Option<String>],
            nach: &Path,
            weiter: &dyn Fn() -> bool,
        ) -> Ergebnis {
            let export = Export {
                aus: &self.ziel(),
                nach,
                frei: &|_| None,
                umbenennen: &ohne_ersetzen,
                weiter,
                fertig: &|n| self.fertig.set(n),
            };
            exportieren(dateien, &export)
        }
    }

    /// Im Programm macht das Windows in einem Schritt.
    fn ohne_ersetzen(von: &Path, nach: &Path) -> io::Result<()> {
        if nach.symlink_metadata().is_ok() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        fs::rename(von, nach)
    }

    fn inhalt(ordner: &Path) -> BTreeMap<String, String> {
        let eintraege = fs::read_dir(ordner).unwrap().map(Result::unwrap);
        eintraege
            .filter(|e| e.path().is_file())
            .map(|e| {
                let name = e.file_name().into_string().unwrap();
                (name, fs::read_to_string(e.path()).unwrap())
            })
            .collect()
    }

    fn soll(dateien: &[(&str, &str)]) -> BTreeMap<String, String> {
        let dateien = dateien.iter();
        dateien
            .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
            .collect()
    }

    #[test]
    fn vorhandenes_bleibt_und_gleiche_namen_bekommen_nummern() {
        let t = Test::neu();
        fs::write(t.usb().join("b.jpg"), "fremd").unwrap();
        let alt = SystemTime::now() - Duration::from_secs(86_400 * 30);
        let quelle = File::options()
            .write(true)
            .open(t.ziel().join("Quer/a.jpg"))
            .unwrap();
        quelle.set_modified(alt).unwrap();
        drop(quelle);

        let e = t.los(&t.usb(), &|| true);
        assert!(e.fehler.is_none() && !e.abgebrochen);
        assert_eq!((e.kopiert, e.fehlend, t.fertig.get()), (3, 0, 3));
        let erwartet = [
            ("a.jpg", "Quer/a.jpg"),
            ("a (2).jpg", "Hochkant/a.jpg"),
            ("b.jpg", "fremd"),
            ("b (2).jpg", "Quer/b.jpg"),
        ];
        assert_eq!(inhalt(&t.usb()), soll(&erwartet));
        let neu = fs::metadata(t.usb().join("a.jpg")).unwrap();
        let abstand = neu.modified().unwrap().duration_since(alt).unwrap();
        assert!(abstand < Duration::from_secs(2), "Zeit der Datei bleibt");

        // Noch einmal: wieder kommt nur Neues dazu.
        t.los(&t.usb(), &|| true);
        let danach = inhalt(&t.usb());
        assert_eq!(danach.len(), 7);
        assert_eq!(danach["a (3).jpg"], "Quer/a.jpg");
        assert_eq!(danach["b.jpg"], "fremd");
        assert_eq!(inhalt(&t.ziel().join("Quer")).len(), 2);
    }

    #[test]
    fn was_noch_nicht_fertig_ist_fehlt_und_wird_gezaehlt() {
        let t = Test::neu();
        let dateien = [None, Some("Quer/weg.jpg".into()), Some("Quer/b.jpg".into())];
        let e = t.diese(&dateien, &t.usb(), &|| true);
        assert_eq!((e.kopiert, e.fehlend), (1, 2));
        assert_eq!(inhalt(&t.usb()), soll(&[("b.jpg", "Quer/b.jpg")]));
    }

    #[test]
    fn abbrechen_laesst_nur_ganze_bilder_zurueck() {
        let t = Test::neu();
        let e = t.los(&t.usb(), &|| t.fertig.get() < 1);
        assert!(e.abgebrochen);
        assert_eq!(e.kopiert, 1);
        assert_eq!(inhalt(&t.usb()), soll(&[("a.jpg", "Quer/a.jpg")]));
    }

    /// Bis das Bild ganz da ist, gibt es seinen Namen nicht. Wer das Programm mittendrin beendet,
    /// findet also nie ein halbes. Misslingt es, bleibt nichts liegen.
    #[test]
    fn halbe_bilder_tragen_nie_ihren_namen() {
        let t = Test::neu();
        // Rest von einem Absturz
        let rest = ".foto-sortierer-1.teil";
        fs::write(t.usb().join(rest), "Rest").unwrap();
        let (ziel, usb) = (t.ziel(), t.usb());
        let los = |umbenennen: &dyn Fn(&Path, &Path) -> io::Result<()>| {
            let export = Export {
                aus: &ziel,
                nach: &usb,
                frei: &|_| None,
                umbenennen,
                weiter: &|| true,
                fertig: &|_| {},
            };
            exportieren(&[Some("Quer/a.jpg".into())], &export)
        };
        let e = los(&|von, nach| {
            assert_eq!(nach, usb.join("a.jpg"));
            let mitten = [(rest, "Rest"), (".foto-sortierer-2.teil", "Quer/a.jpg")];
            assert_eq!(inhalt(&usb), soll(&mitten), "ganz da, aber noch ohne Namen");
            assert_eq!(fs::read(von).unwrap(), b"Quer/a.jpg");
            Err(io::ErrorKind::PermissionDenied.into())
        });
        assert!(e.fehler.is_some() && e.kopiert == 0);
        assert_eq!(inhalt(&usb), soll(&[(rest, "Rest")]));

        // Kommt im letzten Augenblick ein anderer mit demselben Namen dazwischen, bleibt sein Bild.
        let zuerst = Cell::new(true);
        let e = los(&|von, nach| {
            if zuerst.replace(false) {
                fs::write(nach, "fremd").unwrap();
            }
            ohne_ersetzen(von, nach)
        });
        assert_eq!(e.kopiert, 1);
        let danach = [
            (rest, "Rest"),
            ("a.jpg", "fremd"),
            ("a (2).jpg", "Quer/a.jpg"),
        ];
        assert_eq!(inhalt(&usb), soll(&danach));
    }

    #[test]
    fn untaugliche_orte_nennt_ein_satz() {
        let t = Test::neu();
        let quer = t.ziel().join("Quer");
        for ort in [t.ziel(), quer.clone(), t.usb().join("../Ziel/Quer")] {
            let e = t.los(&ort, &|| true);
            assert!(matches!(e.fehler, Some(Fehler::ImZielordner)), "{ort:?}");
        }
        assert_eq!(inhalt(&quer).len(), 2);
        let e = t.los(&t.usb().join("weg"), &|| true);
        assert!(matches!(e.fehler, Some(Fehler::Fehlt(_))));
        let voll = Export {
            aus: &t.ziel(),
            nach: &t.usb(),
            frei: &|_| Some(0),
            umbenennen: &ohne_ersetzen,
            weiter: &|| true,
            fertig: &|_| {},
        };
        let e = exportieren(&[Some("Quer/a.jpg".into())], &voll);
        assert!(matches!(e.fehler, Some(Fehler::Voll(_))));
        assert_eq!(inhalt(&t.usb()).len(), 0);
    }
}
