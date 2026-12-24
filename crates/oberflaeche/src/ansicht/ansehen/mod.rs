//! Fertige Bilder ansehen (D38): Zeilen je Ordner, darunter die Leiste.

pub mod diashow;
pub mod export;
pub mod gross;
pub mod markieren;

use egui::Ui;
use kern::{befehl::Befehl, zustand::Ansicht};

use super::aussuchen::abschluss::{fuss, mitte, ordner_oeffnen};
use crate::{ansicht::Blatt, symbole::Symbol, teile::Knopf};

/// Platz: das ganze Fenster.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    vorerst(ui, blatt);
    if !blatt.z.ansehen.markiert.is_empty() {
        markieren::zeichnen(ui, blatt);
    }
    export::zeichnen(ui, blatt);
}

/// Bis D38 die Zeilen mit den Bildern zeichnet: wie viele es sind und wo sie liegen.
fn vorerst(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let Some(auswahl) = blatt.z.aktiv() else {
        return;
    };
    let ja = blatt.z.zahlen(auswahl).ja;
    // Dort, wo später die Bilder liegen
    let platz = ui.max_rect();
    let platz = platz.with_max_y(platz.top() + platz.height() * 0.75);
    if ja == 0 {
        let satz = "Sag beim Aussuchen Ja zu einem Foto, dann ist es hier dabei.";
        mitte(ui, platz, Symbol::Bilder, "Noch kein Bild", &[satz]);
    } else {
        let titel = match ja {
            1 => "1 Bild behalten".to_owned(),
            n => format!("{n} Bilder behalten"),
        };
        let ort = format!("Fertig zugeschnitten in {}", auswahl.ablage.ort);
        let spaeter = "Die Übersicht mit allen Bildern kommt im fertigen Programm.";
        mitte(ui, platz, Symbol::Bilder, &titel, &[&ort, spaeter]);
    }
    fuss(ui, |ui| {
        let weiter = Knopf::neu("go:aussuchen", "Weiter aussuchen").hoehe(48.0);
        if ui.add(weiter).clicked() {
            blatt.befehl(Befehl::AnsichtOeffnen(Ansicht::Aussuchen));
        }
        if ja > 0 {
            ordner_oeffnen(ui, blatt);
        }
    });
}
