//! Was im Fenster schon einen Knopf oder eine Taste hat, aber noch kein Bild. Es sagt Bescheid,
//! statt eine leere Fläche zu öffnen oder ungesehen etwas am Foto zu ändern.
//!
//! Wer ein Paket baut, streicht hier seine Zeile. Mit der letzten verschwindet die Datei.

use kern::befehl::{Befehl, Hinweis};

/// Lässt nur durch, was es schon gibt. Dazu kommt, was stattdessen zu melden ist.
pub fn gebaut(befehle: Vec<Befehl>) -> (Vec<Befehl>, Vec<Hinweis>) {
    let mut hinweise = Vec::new();
    let befehle = befehle.into_iter().filter(|befehl| {
        let was = match befehl {
            Befehl::VergleichOeffnen => "Vergleichen",  // D36
            Befehl::Vollansicht(true) => "Vollansicht", // C35
            Befehl::GrossZeigen(_) => "Groß ansehen",   // D39
            Befehl::Diashow(true) => "Diashow",         // D39
            _ => return true,
        };
        let hinweis = Hinweis::NochNichtGebaut(was);
        if !hinweise.contains(&hinweis) {
            hinweise.push(hinweis);
        }
        false
    });
    (befehle.collect(), hinweise)
}
