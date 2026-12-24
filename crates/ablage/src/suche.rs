//! Fotos in einem Ordner und seinen Unterordnern finden. Liest nur Namen, Größen und Zeiten.

use std::collections::BTreeSet;
use std::fs::{self, DirEntry, Metadata};
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use chrono::{DateTime, Local};
use kern::auswahl::FotoId;
pub use kern::formate::{ENDUNGEN, ist_foto};
use kern::namen::natuerlich;
use kern::zustand::FotoInfo;

use crate::orte::Orte;
use crate::stand::eigene_dateien;
use crate::uebernahme::ist_zielordner;

#[derive(Debug)]
pub struct Fund {
    /// der durchsuchte Ordner, bei einem Foto der Ordner darum
    pub ordner: PathBuf,
    /// nach Ordner und Name geordnet, Maße und Aufnahmezeit kommen später
    pub fotos: Vec<FotoInfo>,
    /// Unterordner, die sich nicht öffnen ließen
    pub verschlossen: Vec<PathBuf>,
}

/// Der Ordner, den jemand mit `pfad` meint: er selbst, bei einer Datei der darum. Am Namen ist das
/// nicht zu erkennen, deshalb sieht das am Datenträger nach und kann dauern.
pub fn gemeinter_ordner(pfad: &Path) -> &Path {
    if pfad.is_file() {
        pfad.parent().unwrap_or(pfad)
    } else {
        pfad
    }
}

/// Durchsucht `pfad` samt Unterordnern. Versteckte Ordner und `ziele` bleiben außen vor,
/// ebenso jeder Unterordner, der Ziel einer anderen Auswahl war.
///
/// `weiter` wird für jeden Eintrag gefragt, `false` bricht ab.
pub fn ordner_lesen(
    pfad: &Path,
    ziele: &[PathBuf],
    weiter: &mut dyn FnMut() -> bool,
) -> io::Result<Fund> {
    let ordner = gemeinter_ordner(pfad);
    let mut suche = Suche {
        ziele: ziele.iter().map(|z| vergleichbar(z)).collect(),
        wurzeln: vec![ordner.canonicalize()?],
        fotos: Vec::new(),
        verschlossen: Vec::new(),
        weiter,
    };
    suche.durchgehen(ordner, true)?;
    Ok(Fund {
        ordner: ordner.to_owned(),
        fotos: suche.fotos,
        verschlossen: suche.verschlossen,
    })
}

/// Unterordner, die das Programm im Zielordner anlegt.
const EIGENE: [&str; 2] = ["Quer", "Hochkant"];

struct Suche<'a> {
    ziele: Vec<String>,
    /// Bereiche, die schon durchsucht werden. Verknüpfungen dorthin führen im Kreis.
    wurzeln: Vec<PathBuf>,
    fotos: Vec<FotoInfo>,
    verschlossen: Vec<PathBuf>,
    weiter: &'a mut dyn FnMut() -> bool,
}

impl Suche<'_> {
    fn durchgehen(&mut self, ordner: &Path, oben: bool) -> io::Result<()> {
        // Fertige Bilder des Bilderrahmen-Swipers sind auch keine Fotos zum Aussuchen.
        let vorgaenger = ist_zielordner(ordner);
        let ist_ziel = vorgaenger
            || self.ziele.contains(&vergleichbar(ordner))
            || Orte::kopie(ordner).is_file();
        if ist_ziel && !oben {
            return Ok(());
        }
        // Ohne getrennte Ordner liegen fertige Bilder direkt neben den Fotos.
        let eigene = if ist_ziel {
            eigene_dateien(ordner)
        } else {
            BTreeSet::new()
        };
        let mut fotos = Vec::new();
        let mut unterordner = Vec::new();
        for eintrag in fs::read_dir(ordner)? {
            if !(self.weiter)() {
                return Err(io::ErrorKind::Interrupted.into());
            }
            // Verschwindet eine Datei während der Suche, geht es mit der nächsten weiter.
            let Ok(eintrag) = eintrag else { continue };
            let name = eintrag.file_name().to_string_lossy().into_owned();
            if name.starts_with(['.', '$']) {
                continue;
            }
            let Some((daten, verknuepft)) = angaben(&eintrag) else {
                continue;
            };
            let pfad = eintrag.path();
            if daten.is_file() {
                if ist_foto(&pfad) && !eigene.contains(&name.to_lowercase()) {
                    fotos.push((name, info(pfad, &daten)));
                }
                continue;
            }
            if !daten.is_dir()
                || versteckt(&name, &daten)
                || ist_ziel && EIGENE.iter().any(|e| name.eq_ignore_ascii_case(e))
                || verknuepft && !self.neue_wurzel(&pfad)
            {
                continue;
            }
            unterordner.push((name, pfad));
        }
        fotos.sort_by(|a, b| natuerlich(&a.0, &b.0));
        self.fotos.extend(fotos.into_iter().map(|(_, info)| info));
        unterordner.sort_by(|a, b| natuerlich(&a.0, &b.0));
        for (_, pfad) in unterordner {
            match self.durchgehen(&pfad, false) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => return Err(e),
                Err(_) => self.verschlossen.push(pfad),
                Ok(()) => {}
            }
        }
        Ok(())
    }

    /// `false`, wenn die Verknüpfung in einen Bereich führt, der ohnehin durchsucht wird,
    /// oder in einen, der ihn enthält.
    fn neue_wurzel(&mut self, verknuepfung: &Path) -> bool {
        let Ok(echt) = verknuepfung.canonicalize() else {
            return false;
        };
        if self
            .wurzeln
            .iter()
            .any(|w| echt.starts_with(w) || w.starts_with(&echt))
        {
            return false;
        }
        self.wurzeln.push(echt);
        true
    }
}

/// Angaben zum Eintrag, bei Verknüpfungen zu dem, worauf sie zeigen.
fn angaben(eintrag: &DirEntry) -> Option<(Metadata, bool)> {
    // Unter Windows stehen sie schon in der Liste des Ordners, das spart je Foto einen Zugriff.
    let daten = eintrag.metadata().ok()?;
    if daten.is_symlink() {
        return Some((fs::metadata(eintrag.path()).ok()?, true));
    }
    Some((daten, false))
}

fn versteckt(name: &str, daten: &Metadata) -> bool {
    #[cfg(windows)]
    let merkmal = {
        use std::os::windows::fs::MetadataExt;
        daten.file_attributes() & 0x2 != 0
    };
    #[cfg(not(windows))]
    let merkmal = {
        let _ = daten;
        false
    };
    merkmal || name.eq_ignore_ascii_case("System Volume Information")
}

/// Windows unterscheidet weder Groß- und Kleinschreibung noch die Schrägstriche.
fn vergleichbar(pfad: &Path) -> String {
    let text = pfad.to_string_lossy().replace('\\', "/").to_lowercase();
    text.trim_end_matches('/').to_owned()
}

/// Kennung eines einzelnen Fotos, dieselbe wie beim Durchsuchen. `None`, wenn es nicht da ist.
pub(crate) fn kennung(pfad: &Path) -> Option<FotoId> {
    let daten = fs::metadata(pfad).ok().filter(Metadata::is_file)?;
    Some(kennung_aus(pfad, &daten))
}

fn kennung_aus(pfad: &Path, daten: &Metadata) -> FotoId {
    let geaendert = DateTime::<Local>::from(daten.modified().unwrap_or(UNIX_EPOCH));
    FotoId::neu(&pfad.to_string_lossy(), daten.len(), geaendert.timestamp())
}

fn info(pfad: PathBuf, daten: &Metadata) -> FotoInfo {
    let geaendert = daten.modified().unwrap_or(UNIX_EPOCH);
    let zeit = DateTime::<Local>::from(geaendert);
    FotoInfo {
        id: kennung_aus(&pfad, daten),
        name: pfad
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        pfad,
        breite: 0,
        hoehe: 0,
        zeit: zeit.naive_local(),
        geaendert: zeit.timestamp_nanos_opt().unwrap_or_default(),
        aufnahme_bekannt: false,
        aehnlich: None,
        verwackelt: false,
        vorschlag: None,
    }
}
