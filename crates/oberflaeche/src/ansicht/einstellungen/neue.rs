//! Bereich „Neue Auswahlen“ (E43): wie zuletzt beginnen, Zielordner, eigene Bilderrahmen.

use egui::{Align, Ui, Vec2, vec2};
use kern::{auswahl::Rahmen, befehl::Befehl, rahmen::verhaeltnis_text};

use super::{
    tasten::SPALTE,
    zeilen::{eigene, schalter},
};
use crate::{
    Aussehen,
    ansicht::{Blatt, ordner::ablage::pfadzeile},
    schrift::{GRUND, Schnitt},
    teile::{self, Art, Knopf, Schrift},
};

/// Platz: rechts neben der Navigation, rollt.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    let gilt = &blatt.z.einstellungen;
    let mut wie_zuletzt = gilt.wie_zuletzt;
    schalter(
        ui,
        "szul",
        "Wie zuletzt beginnen",
        "Übernimmt Rahmen, Ablage und Qualität der letzten Auswahl.",
        &mut wie_zuletzt,
    );
    if wie_zuletzt != gilt.wie_zuletzt {
        let mut neu = gilt.clone();
        neu.wie_zuletzt = wie_zuletzt;
        blatt.befehl(Befehl::EinstellungenSetzen(Box::new(neu)));
    }
    eigene(ui, "Zielordner", "Vorschlag für neue Auswahlen.", |ui| {
        if pfadzeile(ui, "stdort", "stdpfad", &gilt.zielordner) {
            blatt.befehl(Befehl::VorgabeZielordnerSuchen);
        }
    });
    if gilt.rahmen.is_empty() {
        let klein = "Legst du beim Einrichten einer Auswahl an.";
        eigene(ui, "Eigene Bilderrahmen", klein, |ui| {
            let farbe = Aussehen::von(ui.ctx()).farben.leise;
            let (_, lage) = ui.allocate_space(vec2(SPALTE, 20.3));
            let schrift = Schrift::neu(GRUND, Schnitt::Normal, farbe);
            schrift.schreiben(ui, ui.painter(), lage, Align::Max, "Noch keine");
        });
    }
    for (nr, rahmen) in gilt.rahmen.iter().enumerate() {
        eigener_rahmen(ui, blatt, nr, rahmen);
    }
}

/// Auswahlen, die ihn schon nutzen, behalten ihre Maße.
fn eigener_rahmen(ui: &mut Ui, blatt: &mut Blatt<'_>, nr: usize, rahmen: &Rahmen) {
    let Rahmen { breite, hoehe, .. } = *rahmen;
    let masse = format!("{breite} × {hoehe}, {}", verhaeltnis_text(breite, hoehe));
    eigene(ui, &rahmen.name, &masse, |ui| {
        // Nicht `rfweg` wie im Prototyp: Dahinter kann die Karte mit denselben Rahmen offen sein
        let teil = format!("erfweg:{nr}");
        let vorlesen = format!("{} entfernen", rahmen.name);
        let knopf = Knopf::neu(&teil, "Entfernen").art(Art::Normal);
        let antwort = ui.add(knopf.vorlesen(&vorlesen).breite(SPALTE));
        if antwort.clicked() {
            // Der nächste rückt an diese Stelle. Nach dem letzten bleibt die Tastatur in der Nähe
            if antwort.has_focus() && nr + 1 == blatt.z.einstellungen.rahmen.len() {
                let davor = nr.checked_sub(1).map(|nr| format!("erfweg:{nr}"));
                let davor = teile::id(davor.as_deref().unwrap_or("stdort"));
                ui.memory_mut(|m| m.request_focus(davor));
            }
            blatt.befehl(Befehl::RahmenEntfernen(nr));
        }
    });
}
