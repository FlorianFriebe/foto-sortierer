//! Der Bilderrahmen-Swiper bleibt benutzbar: Wo er ablegt, schreibt der Foto-Sortierer nichts.

use std::path::{Path, PathBuf};
use std::sync::{PoisonError, RwLock};

use super::FORTSCHRITT;
use crate::orte::Orte;

/// Bekannte Zielordner des Vorgängers. Auf einem Rechner gibt es ihn nur einmal.
static ZIELE: RwLock<Vec<PathBuf>> = RwLock::new(Vec::new());

/// Liegt hier der Fortschritt des Vorgängers? Dann ist es sein Zielordner.
pub fn ist_zielordner(ordner: &Path) -> bool {
    ordner.join(FORTSCHRITT).is_file()
}

/// Merkt sich diese Zielordner, soweit seine Bilder darin liegen. In einem leeren gibt es nichts zu
/// schützen, und wo der Foto-Sortierer schon ablegt, geht es weiter.
pub fn merken(ziele: Vec<PathBuf>) {
    let seine_bilder = |ziel: &PathBuf| {
        let gibt_es = |name: &str| ziel.join(name).is_dir();
        (gibt_es("Quer") || gibt_es("Hochkant")) && !Orte::kopie(ziel).is_file()
    };
    let neue: Vec<_> = ziele
        .into_iter()
        .filter(seine_bilder)
        .map(|ziel| vergleichbar(&aufgeloest(&ziel)))
        .collect();
    let mut bekannt = ZIELE.write().unwrap_or_else(PoisonError::into_inner);
    for ziel in neue {
        if !bekannt.contains(&ziel) {
            bekannt.push(ziel);
        }
    }
}

/// Legt der Vorgänger hier oder in einem Ordner darüber ab? Verknüpfungen zählen mit, und der
/// Ordner selbst darf noch fehlen. Schreibt nichts.
pub fn gehoert_vorgaenger(ordner: &Path) -> bool {
    let echt = aufgeloest(ordner);
    let darueber = |pfad: &Path| {
        let mut alle = pfad.ancestors().filter(|p| !p.as_os_str().is_empty());
        alle.any(ist_zielordner)
    };
    if darueber(ordner) || darueber(&echt) {
        return true;
    }
    let echt = vergleichbar(&echt);
    let bekannt = ZIELE.read().unwrap_or_else(PoisonError::into_inner);
    bekannt.iter().any(|ziel| echt.starts_with(ziel))
}

/// Wo der Ordner wirklich liegt. Was es noch nicht gibt, hängt am nächsten vorhandenen darüber.
fn aufgeloest(ordner: &Path) -> PathBuf {
    ordner
        .ancestors()
        .find_map(|da| Some((da.canonicalize().ok()?, da)))
        .and_then(|(echt, da)| Some(echt.join(ordner.strip_prefix(da).ok()?)))
        .unwrap_or_else(|| ordner.to_owned())
}

/// Windows unterscheidet Groß und Klein nicht.
fn vergleichbar(pfad: &Path) -> PathBuf {
    pfad.to_string_lossy().to_lowercase().into()
}
