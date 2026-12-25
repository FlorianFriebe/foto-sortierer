//! Übergabe mit Foto-Collage (F46): Datei annehmen, auch von einem zweiten Start, und fertige
//! Auswahl zurückgeben.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf, absolute};
use std::sync::{Arc, Weak};
use std::time::Duration;

use ablage::orte::Orte;
use ablage::post;
use eframe::egui::Context;
use kern::befehl::{Befehl, Meldung};
use kern::uebergabe;

use super::ordner::{DIALOG, Offen};
use super::stil::dateiname;
use super::{Rueckweg, Werkzeug};

/// So oft sieht das laufende Programm nach, ob ein zweiter Start etwas mitgegeben hat.
const PAUSE: Duration = Duration::from_millis(250);

pub fn ausfuehren(w: &mut Werkzeug<'_>) {
    w.fehlt("Übergabe an Foto-Collage");
}

/// Die Übergabe, mit der das Programm aufgerufen wurde. Ein Ordner ist keine, für ihn gibt es
/// einen eigenen Weg.
pub fn mitgegeben() -> Option<PathBuf> {
    let pfad = absolute(std::env::args_os().nth(1)?).ok()?;
    ist_uebergabe(&pfad).then_some(pfad)
}

/// Auch eine Datei, die es nicht gibt: Dann soll jemand erfahren, dass sie fehlt.
fn ist_uebergabe(pfad: &Path) -> bool {
    let endung = pfad.extension();
    pfad.is_file() || !pfad.is_dir() && endung.is_some_and(|e| e.eq_ignore_ascii_case("json"))
}

/// Liest eine Übergabe. Die Datei wird nur gelesen.
pub fn einlesen(pfad: &Path) -> Befehl {
    let inhalt = lesen(pfad).map_err(|fehler| fehler.to_string());
    match inhalt.and_then(|inhalt| uebergabe::lesen(&inhalt)) {
        Ok(uebergabe) => Befehl::UebergabeOeffnen(Box::new(uebergabe)),
        Err(grund) => Befehl::Gemeldet(Meldung::Fehler(format!("{}: {grund}", dateiname(pfad)))),
    }
}

/// Ein Byte über der Grenze reicht, damit eine zu große Datei als solche auffällt.
fn lesen(pfad: &Path) -> std::io::Result<Vec<u8>> {
    // Aus einem Gerät oder einer Leitung käme vielleicht nie etwas.
    if !std::fs::metadata(pfad)?.is_file() {
        return Err(std::io::Error::other("Das ist keine Datei."));
    }
    let mut inhalt = Vec::new();
    File::open(pfad)?
        .take(uebergabe::HOECHSTENS as u64 + 1)
        .read_to_end(&mut inhalt)?;
    Ok(inhalt)
}

/// Verlässt das Feld, in dem gerade getippt wird. Es übernimmt den Text beim nächsten Zeichnen.
/// Erst danach darf eine Übergabe die Ansicht wechseln, sonst ginge er verloren.
pub fn eingabe_abschliessen(ctx: &Context) {
    ctx.memory_mut(|m| {
        if let Some(feld) = m.focused() {
            m.surrender_focus(feld);
        }
    });
}

/// Nimmt Übergaben an, solange der Wert lebt: zuerst die vom Aufruf, dann die von jedem weiteren
/// Start.
pub struct Briefkasten {
    _offen: Arc<()>,
}

impl Briefkasten {
    pub fn starten(
        orte: &Orte,
        aufruf: Option<PathBuf>,
        rueckweg: Rueckweg,
    ) -> std::io::Result<Self> {
        let offen = Arc::new(());
        let noch_offen = Arc::downgrade(&offen);
        let orte = orte.clone();
        std::thread::Builder::new()
            .name("Übergabe".into())
            .spawn(move || annehmen(&orte, aufruf, &rueckweg, &noch_offen))?;
        Ok(Self { _offen: offen })
    }
}

fn annehmen(orte: &Orte, aufruf: Option<PathBuf>, rueckweg: &Rueckweg, offen: &Weak<()>) {
    // War der Aufruf eben noch ein zweiter Start, liegt sein eigener Zettel hier.
    let mut liegt = post::beim_start(orte).unwrap_or_default();
    liegt.retain(|pfad| Some(pfad) != aufruf.as_ref());
    for pfad in aufruf.into_iter().chain(liegt) {
        rueckweg.befehl(einlesen(&pfad));
    }
    while offen.strong_count() > 0 {
        // Ein offener Dialog gehört zu dem, was gerade zu sehen ist. Bis er zu ist, bleibt es dabei.
        if post::wartet(orte)
            && let Some(_kein_dialog) = Offen::neu(&DIALOG)
            && let Ok(pfade) = post::abholen(orte)
        {
            for pfad in pfade {
                rueckweg.befehl(einlesen(&pfad));
            }
        }
        std::thread::sleep(PAUSE);
    }
}

/// Der Start neben einem laufenden Programm: gibt ihm die Übergabe und wartet, bis sie dort ist.
pub struct Weiterreichen {
    uebergabe: Option<PathBuf>,
    eingeworfen: bool,
    /// So oft wird noch nachgesehen, alle 100 ms
    versuche: u32,
}

impl Weiterreichen {
    pub fn neu(uebergabe: Option<PathBuf>) -> Self {
        Self {
            // Schließt das erste Programm gerade, sichert es vorher noch.
            versuche: if uebergabe.is_some() { 150 } else { 30 },
            uebergabe,
            eingeworfen: false,
        }
    }

    /// Zählt einen Versuch. `false`: Mehr sind es nicht.
    pub fn weiter(&mut self) -> bool {
        let noch = self.versuche > 0;
        self.versuche = self.versuche.saturating_sub(1);
        noch
    }

    /// Hat das laufende Programm alles, was es bekommen soll?
    pub fn angekommen(&mut self, orte: &Orte) -> bool {
        let Some(uebergabe) = &self.uebergabe else {
            return true;
        };
        if !self.eingeworfen {
            self.eingeworfen = post::einwerfen(orte, uebergabe).is_ok();
            return false;
        }
        let da = !post::wartet(orte);
        if da {
            self.versuche = self.versuche.min(30);
        }
        da
    }

    /// Ging die Übergabe verloren? Dann soll es das aufrufende Programm am Rückgabewert merken.
    pub fn gescheitert(&self) -> bool {
        self.uebergabe.is_some() && !self.eingeworfen
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nur_dateien_sind_uebergaben() {
        let ordner = tempfile::tempdir().unwrap_or_else(|f| panic!("{f}"));
        assert!(!ist_uebergabe(ordner.path()));
        assert!(!ist_uebergabe(&ordner.path().join("--irgendwas")));
        assert!(ist_uebergabe(&ordner.path().join("fehlt.JSON")));
        assert!(ist_uebergabe(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")
        ));
    }
}
