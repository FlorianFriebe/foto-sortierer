//! Fotos in einem Ordner und seinen Unterordnern finden. Liest nur Namen, Größen und Zeiten.

use std::collections::BTreeSet;
use std::fs::{self, DirEntry, Metadata};
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use chrono::{DateTime, Local};
use kern::auswahl::FotoId;
use kern::namen::natuerlich;
use kern::zustand::FotoInfo;

use crate::orte::Orte;
use crate::stand::eigene_dateien;

/// Endungen, die als Foto gelten.
pub const ENDUNGEN: [&str; 13] = [
    "jpg", "jpeg", "jpe", "jfif", "png", "webp", "bmp", "tif", "tiff", "gif", "heic", "heif",
    "avif",
];

pub fn ist_foto(pfad: &Path) -> bool {
    pfad.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        ENDUNGEN
            .iter()
            .any(|bekannt| e.eq_ignore_ascii_case(bekannt))
    })
}

#[derive(Debug)]
pub struct Fund {
    /// der durchsuchte Ordner, bei einem Foto der Ordner darum
    pub ordner: PathBuf,
    /// nach Ordner und Name geordnet, Maße und Aufnahmezeit kommen später
    pub fotos: Vec<FotoInfo>,
    /// Unterordner, die sich nicht öffnen ließen
    pub verschlossen: Vec<PathBuf>,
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
    let ordner = if pfad.is_file() {
        pfad.parent().unwrap_or(pfad)
    } else {
        pfad
    };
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
        let ist_ziel = self.ziele.contains(&vergleichbar(ordner)) || Orte::kopie(ordner).is_file();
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

fn info(pfad: PathBuf, daten: &Metadata) -> FotoInfo {
    let geaendert = daten.modified().unwrap_or(UNIX_EPOCH);
    let zeit = DateTime::<Local>::from(geaendert);
    FotoInfo {
        id: FotoId::neu(&pfad.to_string_lossy(), daten.len(), zeit.timestamp()),
        name: pfad
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        pfad,
        breite: 0,
        hoehe: 0,
        zeit: zeit.naive_local(),
        aufnahme_bekannt: false,
        aehnlich: None,
        verwackelt: false,
        vorschlag: None,
    }
}
