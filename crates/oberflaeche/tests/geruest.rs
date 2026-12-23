//! Hält das Gerüst zusammen: Jeder Teil einer Ansicht hat seine Datei und wird aufgerufen.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

use std::path::{Path, PathBuf};

/// Alle Dateien der Ansichten, die in den Issues #20 bis #47 stehen.
const TEILE: &str = "
start aehnliche hilfe einfuehrung
ordner/kacheln ordner/zeitraum ordner/karte ordner/auswahl ordner/rahmen ordner/ablage
ordner/qualitaet ordner/vorlage
aussuchen/karte aussuchen/leiste aussuchen/vorschau aussuchen/kopf aussuchen/ordnerliste
aussuchen/hinweise aussuchen/zuschnitt_flaeche aussuchen/zuschnitt aussuchen/hilfslinien
aussuchen/horizont aussuchen/anpassen aussuchen/voll aussuchen/abschluss
aussuchen/text/inhalt aussuchen/text/hintergrund aussuchen/text/platz aussuchen/text/textbox
aussuchen/text/schrift
ansehen/markieren ansehen/export ansehen/gross ansehen/diashow
einstellungen/aussehen einstellungen/bedienung einstellungen/tasten einstellungen/neue
einstellungen/ueber
";
/// Diese öffnet erst ein Knopf, den ein späteres Paket baut.
const AUFGEKLAPPT: [&str; 2] = ["aussuchen/text/farbe", "aussuchen/text/stile"];

fn ansicht() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ansicht")
}

fn alle(ordner: &Path, dateien: &mut Vec<PathBuf>) {
    for eintrag in std::fs::read_dir(ordner).unwrap() {
        let pfad = eintrag.unwrap().path();
        if pfad.is_dir() {
            alle(&pfad, dateien);
        } else {
            dateien.push(pfad);
        }
    }
}

#[test]
fn jeder_teil_ist_eingebunden_und_wird_aufgerufen() {
    let mut dateien = Vec::new();
    alle(&ansicht(), &mut dateien);
    let mut quellen: Vec<_> = dateien
        .iter()
        .map(|d| (d.clone(), std::fs::read_to_string(d).unwrap()))
        .collect();
    let rahmen = ansicht().join("../rahmen.rs");
    quellen.push((rahmen.clone(), std::fs::read_to_string(rahmen).unwrap()));
    for teil in TEILE.split_whitespace().chain(AUFGEKLAPPT) {
        let datei = ansicht().join(format!("{teil}.rs"));
        let (_, text) = quellen
            .iter()
            .find(|(d, _)| *d == datei)
            .unwrap_or_else(|| panic!("{teil}.rs fehlt"));
        let name = datei.file_stem().unwrap().to_str().unwrap();
        let mutter = datei.with_file_name("mod.rs");
        let (_, mutter) = quellen.iter().find(|(d, _)| *d == mutter).unwrap();
        assert!(
            mutter.contains(&format!("mod {name};")),
            "{teil}.rs ist nicht eingebunden"
        );
        if AUFGEKLAPPT.contains(&teil) {
            continue;
        }
        assert!(
            text.contains("pub fn zeichnen(") && text.contains("blatt: &mut Blatt<'_>"),
            "{teil}.rs hat nicht die übliche Form"
        );
        let aufruf = format!("{name}::zeichnen");
        assert!(
            quellen
                .iter()
                .any(|(d, text)| *d != datei && text.contains(&aufruf)),
            "{teil}.rs wird nirgends aufgerufen"
        );
    }
}
