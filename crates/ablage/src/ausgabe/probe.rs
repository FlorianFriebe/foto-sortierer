//! Sagt vor dem ersten Bild, ob der Zielordner taugt.

use std::fs::{self, OpenOptions};
use std::io;
use std::path::Path;

use super::{Fehler, RESERVE};
use crate::uebernahme::gehoert_vorgaenger;

/// Ließe sich hier gerade etwas ablegen? Fehlt nur der Ordner selbst, entsteht er beim ersten Bild,
/// dann zählt der darüber.
///
/// `frei` nennt freie Bytes. Fragt den Datenträger und kann dauern, also nicht im Fenster aufrufen.
pub fn pruefen(ort: &Path, frei: &dyn Fn(&Path) -> Option<u64>) -> Result<(), Fehler> {
    if gehoert_vorgaenger(ort) {
        return Err(Fehler::Vorgaenger(ort.to_owned()));
    }
    let fehlt = || Fehler::Fehlt(ort.to_owned());
    let hier = if ort.is_dir() {
        ort
    } else if ort.exists() {
        return Err(fehlt());
    } else {
        ort.parent().filter(|p| p.is_dir()).ok_or_else(fehlt)?
    };
    if frei(hier).is_some_and(|frei| frei < RESERVE) {
        return Err(Fehler::Voll);
    }
    let probe = hier.join(format!(".foto-sortierer-probe-{}", std::process::id()));
    match OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(datei) => {
            drop(datei);
            // Eigene leere Datei von eben. Bleibt sie liegen, stört sie nicht.
            let _ = fs::remove_file(&probe);
            Ok(())
        }
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(Fehler::aus(ort, e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zielordner_wird_geprueft_und_bleibt_wie_er_ist() {
        let ordner = tempfile::tempdir().unwrap();
        let da = ordner.path();
        let genug = |_: &Path| Some(u64::MAX);
        let datei = da.join("Datei");
        fs::write(&datei, "x").unwrap();
        assert!(pruefen(da, &genug).is_ok());
        assert!(pruefen(&da.join("neu"), &|_| None).is_ok());
        let fehlt = |ort: &Path| matches!(pruefen(ort, &genug), Err(Fehler::Fehlt(_)));
        assert!(fehlt(&da.join("nicht").join("da")));
        assert!(fehlt(&datei));
        assert!(matches!(
            pruefen(da, &|_| Some(RESERVE - 1)),
            Err(Fehler::Voll)
        ));
        assert_eq!(
            fs::read_dir(da).unwrap().count(),
            1,
            "die Probe ist wieder weg"
        );
    }

    #[test]
    fn im_zielordner_des_vorgaengers_entsteht_nicht_einmal_die_probe() {
        let ordner = tempfile::tempdir().unwrap();
        let da = ordner.path();
        fs::write(da.join(".bilderrahmen_status.json"), "{}").unwrap();
        for ort in [da.to_owned(), da.join("Quer"), da.join("hochkant")] {
            let ergebnis = pruefen(&ort, &|_| None);
            assert!(matches!(ergebnis, Err(Fehler::Vorgaenger(_))), "{ort:?}");
        }
        assert_eq!(fs::read_dir(da).unwrap().count(), 1);
        assert!(pruefen(&da.join("eigener"), &|_| None).is_ok());
    }

    /// Ein Ordner, in den man nur hineinsehen darf.
    #[cfg(windows)]
    #[test]
    fn gesperrter_zielordner_faellt_vorher_auf() {
        let ordner = tempfile::tempdir().unwrap();
        let sperre = |art: &str| {
            let mut befehl = std::process::Command::new("icacls");
            befehl.arg(ordner.path());
            match art {
                "zu" => befehl.args(["/deny", "*S-1-1-0:(W)"]),
                _ => befehl.args(["/remove:d", "*S-1-1-0"]),
            };
            assert!(befehl.output().unwrap().status.success());
        };
        sperre("zu");
        let ergebnis = pruefen(ordner.path(), &|_| None);
        sperre("auf");
        assert!(matches!(ergebnis, Err(Fehler::Schreibschutz(_))));
        assert!(pruefen(ordner.path(), &|_| None).is_ok());
    }
}
