//! Wo das Programm seine eigenen Dateien ablegt, und wo Ordner nach einem Wechsel des
//! Laufwerksbuchstabens liegen (S59).

use std::path::{Path, PathBuf};

use kern::auswahl::{Auswahl, AuswahlId};
use kern::verlauf::Schritt;

/// Ordner für alles, was das Programm selbst braucht.
#[derive(Clone, Debug)]
pub struct Orte {
    wurzel: PathBuf,
}

impl Orte {
    /// `%LOCALAPPDATA%\Foto-Sortierer`
    pub fn vorgabe() -> Self {
        let basis = std::env::var_os("LOCALAPPDATA")
            .filter(|p| !p.is_empty())
            .map_or_else(std::env::temp_dir, PathBuf::from);
        Self::in_ordner(basis.join("Foto-Sortierer"))
    }

    pub fn in_ordner(wurzel: impl Into<PathBuf>) -> Self {
        Self {
            wurzel: wurzel.into(),
        }
    }

    pub fn einstellungen(&self) -> PathBuf {
        self.wurzel.join("einstellungen.json")
    }

    pub fn auswahlen(&self) -> PathBuf {
        self.wurzel.join("auswahlen")
    }

    pub fn auswahl(&self, id: &AuswahlId) -> PathBuf {
        self.auswahlen().join(format!("{}.json", id.0))
    }

    /// Stände von Auswahlen, die von der Startseite genommen wurden
    pub fn abgelegt(&self) -> PathBuf {
        self.wurzel.join("papierkorb")
    }

    /// Vorschaubilder und Aufnahmedaten, darf jederzeit gelöscht werden
    pub fn zwischen(&self) -> PathBuf {
        self.wurzel.join("zwischen")
    }

    pub fn protokoll(&self) -> PathBuf {
        self.wurzel.join("protokoll.log")
    }

    pub(crate) fn sperre(&self) -> PathBuf {
        self.wurzel.join("sperre")
    }

    /// Nummer des laufenden Programms. Eine gesperrte Datei ließe sich unter Windows nicht lesen.
    pub(crate) fn laeuft(&self) -> PathBuf {
        self.wurzel.join("laeuft")
    }

    /// Was ein zweiter Start dem laufenden Programm mitgibt
    pub(crate) fn post(&self) -> PathBuf {
        self.wurzel.join("post")
    }

    /// Kopie des Stands im Zielordner
    pub fn kopie(ziel: &Path) -> PathBuf {
        ziel.join(".foto-sortierer.json")
    }
}

/// Derselbe Pfad mit den übrigen Buchstaben. Netzwerkpfade haben keinen.
fn andere_laufwerke(pfad: &str) -> impl Iterator<Item = String> {
    let teile = match pfad.as_bytes() {
        [b, b':', b'\\' | b'/', _, ..] if b.is_ascii_alphabetic() => {
            Some((b.to_ascii_uppercase(), pfad[2..].to_owned()))
        }
        _ => None,
    };
    teile.into_iter().flat_map(|(jetzt, rest)| {
        (b'A'..=b'Z')
            .filter(move |b| *b != jetzt)
            .map(move |b| format!("{}:{rest}", char::from(b)))
    })
}

/// Neuer Ort eines Ordners, wenn es ihn unter genau einem anderen Buchstaben gibt.
/// `passt` prüft einen Ort.
fn umgezogen(
    pfad: &str,
    da: impl Fn(&str) -> bool,
    passt: impl Fn(&str) -> bool,
) -> Option<String> {
    let mut andere = andere_laufwerke(pfad).peekable();
    if andere.peek().is_none() || da(pfad) {
        return None;
    }
    let mut treffer = andere.filter(|p| da(p) && passt(p));
    let erster = treffer.next()?;
    treffer.next().is_none().then_some(erster)
}

/// Stellt eine Auswahl auf neue Laufwerksbuchstaben um. Die Entscheidungen hängen an der
/// [`FotoId`](kern::auswahl::FotoId), in der kein Buchstabe steht, und passen dadurch weiter.
///
/// `da` sagt, ob es einen Ordner gibt. `ist_ziel` sagt, ob dort fertige Bilder dieser Auswahl
/// liegen: Ein bloß gleichnamiger Ordner auf einem anderen Laufwerk wird nie zum Ziel.
/// Gibt zurück, ob sich etwas geändert hat.
pub fn laufwerke_anpassen(
    auswahl: &mut Auswahl,
    da: impl Fn(&str) -> bool,
    ist_ziel: impl Fn(&str, &AuswahlId) -> bool,
) -> bool {
    let mut geaendert = false;
    for nr in 0..auswahl.ordner.len() {
        let alt = auswahl.ordner[nr].pfad.clone();
        let Some(neu) = umgezogen(&alt, &da, |_| true) else {
            continue;
        };
        if auswahl.ordner.iter().any(|o| o.pfad == neu) {
            continue;
        }
        for schritt in &mut auswahl.verlauf {
            if let Schritt::OrdnerZurueck { ordner, .. } = schritt
                && *ordner == alt
            {
                ordner.clone_from(&neu);
            }
        }
        auswahl.ordner[nr].pfad = neu;
        geaendert = true;
    }
    if let Some(neu) = umgezogen(&auswahl.ablage.ort, &da, |p| ist_ziel(p, &auswahl.id)) {
        auswahl.ablage.ort = neu;
        geaendert = true;
    }
    geaendert
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use kern::auswahl::OrdnerWahl;

    #[test]
    fn netzwerkpfad_wird_beim_start_nicht_abgefragt() {
        let zeit = NaiveDate::from_ymd_opt(2026, 7, 1)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap();
        let mut auswahl = Auswahl::neu(AuswahlId("netz".into()), zeit);
        auswahl
            .ordner
            .push(OrdnerWahl::neu("\\\\offline-nas\\share\\fotos"));
        auswahl.ablage.ort = "\\\\offline-nas\\share\\ziel".into();
        let gefragt = std::cell::RefCell::new(Vec::new());
        let geaendert = laufwerke_anpassen(
            &mut auswahl,
            |pfad| {
                gefragt.borrow_mut().push(pfad.to_owned());
                false
            },
            |_, _| false,
        );
        assert!(!geaendert);
        let gefragt = gefragt.into_inner();
        assert!(gefragt.is_empty(), "Netzwerkpfade abgefragt: {gefragt:?}");
    }
}
