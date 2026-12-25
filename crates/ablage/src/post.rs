//! Was ein zweiter Start dem laufenden Programm mitgibt (F46).
//!
//! Zettel in einer Datei im eigenen Ordner: kein Netz, und nur derselbe Benutzer kommt daran. Jeder
//! Zettel ist der ganze Pfad einer Datei. Beide Seiten halten die Datei fest, solange sie darin
//! arbeiten, deshalb geht keiner verloren und keiner kommt doppelt an.

use std::fs::{self, File};
use std::io::{self, ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::orte::Orte;
use crate::stand::datei;

/// Mehr passt nicht hinein, in Bytes. Ein Zettel ist unter einem Kilobyte groß.
const HOECHSTENS: u64 = 64 * 1024;

/// Älter ist ein Zettel nur, wenn ihn niemand mehr abgeholt hat, etwa nach einem Absturz. Eine
/// Übergabe von gestern soll beim nächsten Start nicht aufgehen.
const GILT: Duration = Duration::from_secs(60);

fn oeffnen(orte: &Orte) -> io::Result<File> {
    let post = datei::zum_sperren(&orte.post())?;
    post.lock()?;
    Ok(post)
}

pub fn einwerfen(orte: &Orte, pfad: &Path) -> io::Result<()> {
    let mut zettel = serde_json::to_vec(pfad)?;
    zettel.push(b'\n');
    let mut post = oeffnen(orte)?;
    let bisher = post.seek(SeekFrom::End(0))?;
    if bisher + zettel.len() as u64 > HOECHSTENS {
        return Err(ErrorKind::StorageFull.into());
    }
    post.write_all(&zettel)
}

/// Liegt etwas darin? Das kostet fast nichts und darf oft gefragt werden.
pub fn wartet(orte: &Orte) -> bool {
    fs::metadata(orte.post()).is_ok_and(|post| post.len() > 0)
}

/// Nimmt alle Zettel heraus. Was kein Zettel ist, verschwindet mit.
pub fn abholen(orte: &Orte) -> io::Result<Vec<PathBuf>> {
    let mut post = oeffnen(orte)?;
    let mut inhalt = Vec::new();
    Read::by_ref(&mut post)
        .take(HOECHSTENS)
        .read_to_end(&mut inhalt)?;
    post.set_len(0)?;
    let zeilen = inhalt.split(|b| *b == b'\n');
    let zettel = zeilen.filter_map(|zeile| serde_json::from_slice::<PathBuf>(zeile).ok());
    Ok(zettel.filter(|pfad| pfad.is_absolute()).collect())
}

/// Wie [`abholen`], aber für den Beginn des Programms: ohne das, was von früher liegen blieb.
pub fn beim_start(orte: &Orte) -> io::Result<Vec<PathBuf>> {
    if !wartet(orte) {
        return Ok(Vec::new());
    }
    let seit = fs::metadata(orte.post())?.modified()?.elapsed();
    let zettel = abholen(orte)?;
    // Ein Zeitpunkt in der Zukunft heißt nur, dass die Uhr gestellt wurde.
    let frisch = seit.is_ok_and(|seit| seit <= GILT);
    Ok(if frisch { zettel } else { Vec::new() })
}
