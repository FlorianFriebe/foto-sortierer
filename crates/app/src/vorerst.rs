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
            Befehl::HorizontZeichnen(true) => "Horizont zeichnen", // C30
            Befehl::WerkzeugOeffnen(w) | Befehl::WerkzeugUmschalten(w)
                if z.werkzeug != Some(*w) =>
            {
                match w {
                    Werkzeug::Zuschnitt => return true,
                    Werkzeug::Anpassen => "Anpassen", // C31
                    Werkzeug::Text => "Text",         // C32 bis C34
                }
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
