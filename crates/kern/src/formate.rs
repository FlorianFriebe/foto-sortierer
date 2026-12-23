//! Welche Dateien als Foto gelten, und zu welchem Ordner ein gewählter Pfad gehört. Die einzige
//! Stelle dafür, `ablage` sucht mit derselben Liste.

use std::path::Path;

/// Endungen, die als Foto gelten.
pub const ENDUNGEN: [&str; 13] = [
    "jpg", "jpeg", "jpe", "jfif", "png", "webp", "bmp", "tif", "tiff", "gif", "heic", "heif",
    "avif",
];

pub fn ist_foto(pfad: &Path) -> bool {
    let pfad = pfad.to_string_lossy();
    let endung = zerlegen(&pfad).1.rsplit_once('.');
    endung.is_some_and(|(name, e)| {
        !name.is_empty() && ENDUNGEN.iter().any(|foto| e.eq_ignore_ascii_case(foto))
    })
}

/// Zieht jemand ein Foto hinein, ist sein Ordner gemeint.
pub fn gemeinter_ordner(pfad: &Path) -> String {
    let text = pfad.to_string_lossy();
    if ist_foto(pfad) {
        zerlegen(&text).0.to_owned()
    } else {
        text.into_owned()
    }
}

/// Trennt Ordner und Dateiname. Es sind Pfade von Windows, `Path` kennt `\` aber nur dort als
/// Trenner. Der Ordner endet nur dann mit einem, wenn er sonst etwas anderes hieße, wie bei `D:\`
/// und der Freigabe `\\nas\fotos\`.
fn zerlegen(pfad: &str) -> (&str, &str) {
    const TRENNER: [char; 2] = ['\\', '/'];
    let Some(stelle) = pfad.rfind(TRENNER) else {
        return ("", pfad);
    };
    let ordner = pfad[..stelle].trim_end_matches(TRENNER);
    let freigabe = pfad
        .strip_prefix(r"\\")
        .or_else(|| pfad.strip_prefix("//"))
        .is_some_and(|_| {
            let mut teile = ordner.split(TRENNER).filter(|teil| !teil.is_empty());
            teile.by_ref().take(2).count() == 2 && teile.next().is_none()
        });
    let wurzel = ordner.is_empty() || ordner.ends_with(':') || freigabe;
    // Der Trenner ist immer ein Byte lang.
    let ende = ordner.len() + usize::from(wurzel);
    (&pfad[..ende], &pfad[stelle + 1..])
}
