//! Was im Fenster schon einen Knopf oder eine Taste hat, aber noch kein Bild. Es sagt Bescheid,
//! statt eine leere Fläche zu öffnen oder ungesehen etwas am Foto zu ändern.
//!
//! Wer ein Paket baut, streicht hier seine Zeile. Mit der letzten verschwindet die Datei.

use kern::{
    befehl::{Befehl, Hinweis},
    zustand::{Werkzeug, Zustand},
};

/// Lässt nur durch, was es schon gibt. Dazu kommt, was stattdessen zu melden ist.
pub fn gebaut(z: &Zustand, befehle: Vec<Befehl>) -> (Vec<Befehl>, Vec<Hinweis>) {
    let mut hinweise = Vec::new();
    let befehle = befehle.into_iter().filter(|befehl| {
        let was = match befehl {
            Befehl::VergleichOeffnen => "Vergleichen",  // D36
            Befehl::Vollansicht(true) => "Vollansicht", // C35
            // C31
            Befehl::WerkzeugOeffnen(w @ Werkzeug::Anpassen)
            | Befehl::WerkzeugUmschalten(w @ Werkzeug::Anpassen)
                if z.werkzeug != Some(*w) =>
            {
                "Anpassen"
            }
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
