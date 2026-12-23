//! Welche Dateien als Foto gelten. Die einzige Stelle dafür, `ablage` sucht mit derselben Liste.
//!
//! Der Name sagt nicht, ob es überhaupt eine Datei ist: Auch ein Ordner darf `X.gif` heißen. Das
//! weiß nur, wer am Datenträger nachsieht, siehe `ablage::suche::gemeinter_ordner`.

use std::path::Path;

/// Endungen, die als Foto gelten.
pub const ENDUNGEN: [&str; 13] = [
    "jpg", "jpeg", "jpe", "jfif", "png", "webp", "bmp", "tif", "tiff", "gif", "heic", "heif",
    "avif",
];

pub fn ist_foto(pfad: &Path) -> bool {
    let pfad = pfad.to_string_lossy();
    // Es sind Pfade von Windows, `Path` kennt `\` aber nur dort als Trenner.
    let datei = pfad.rsplit(['\\', '/']).next().unwrap_or_default();
    datei.rsplit_once('.').is_some_and(|(name, e)| {
        !name.is_empty() && ENDUNGEN.iter().any(|foto| e.eq_ignore_ascii_case(foto))
    })
}
