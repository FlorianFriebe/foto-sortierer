//! Die Zeilen, aus denen die Einstellungen bestehen (E40): Überschrift, Wahl, Schalter, Regler.
//! Jede steht in einem festen Raster, links der Text und rechts das Bedienteil.

use std::ops::RangeInclusive;

use egui::{Align, Id, Response, Role, Sense, Ui, Vec2, WidgetInfo, vec2};

use super::tasten::{SPALTE, zeile};
use crate::{
    Aussehen,
    schrift::{NEBEN, Schnitt},
    teile::{Einheit, Regler, Reglerart, Schalter, Schrift, Teil, Umschaltung},
};

/// Höhe einer Zeile, wenn der Text nicht mehr braucht, und Abstand zur nächsten
pub const HOEHE: f32 = 62.0;
const LUECKE: f32 = 4.0;

/// Überschrift einer Gruppe. Vor der ersten ist kein Abstand.
pub fn gruppe(ui: &mut Ui, titel: &str) {
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    if ui.min_rect().height() > HOEHE {
        ui.add_space(18.0);
    }
    let farben = Aussehen::von(ui.ctx()).farben;
    let (_, lage) = ui.allocate_space(vec2(ui.available_width(), 18.0));
    let schrift = Schrift::neu(NEBEN, Schnitt::Halbfett, farben.akz);
    schrift.schreiben(ui, ui.painter(), lage, Align::Min, titel);
    let id = Id::unique("einstellungen::gruppe").with(titel);
    let antwort = ui.interact(lage, id, Sense::hover());
    antwort.widget_info(|| WidgetInfo::labeled(Role::Heading, true, titel));
    ui.add_space(2.0 + LUECKE);
}

/// Eine Zeile mit eigenem Bedienteil.
pub fn eigene(ui: &mut Ui, titel: &str, klein: &str, inhalt: impl FnOnce(&mut Ui)) {
    let klein = (!klein.is_empty()).then_some(klein);
    zeile(ui, titel, Schnitt::Halbfett, klein, HOEHE, inhalt);
    ui.add_space(LUECKE);
}

/// Wahl aus wenigen Möglichkeiten. `teile` nennt zu jedem Wert, wie er heißt.
pub fn wahl<T: Copy + PartialEq>(
    ui: &mut Ui,
    teil: &str,
    (titel, klein): (&str, &str),
    teile: &[(T, &str)],
    wert: &mut T,
) {
    let texte: Vec<_> = teile.iter().map(|(_, text)| Teil::text(text)).collect();
    // Alle Werte stehen in der Liste. Fehlte einer, wäre keiner gewählt
    let hier = teile.iter().position(|(w, _)| w == wert);
    let hier = hier.unwrap_or(usize::MAX);
    eigene(ui, titel, klein, |ui| {
        if let Some(neu) = Umschaltung::neu(teil, &texte, hier)
            .breite(SPALTE)
            .zeige(ui)
        {
            *wert = teile[neu].0;
        }
    });
}

pub fn schalter(ui: &mut Ui, teil: &str, titel: &str, klein: &str, an: &mut bool) {
    eigene(ui, titel, klein, |ui| {
        ui.add_space(SPALTE - 46.0);
        ui.add(Schalter::neu(teil, titel, an).ohne_text());
    });
}

/// Womit ein Regler rechnet.
pub struct Reglerwerte {
    pub bereich: RangeInclusive<f32>,
    pub schritt: f32,
    pub einheit: Einheit,
    /// nach einem Doppelklick
    pub ausgang: f32,
}

pub fn regler(
    ui: &mut Ui,
    teil: &str,
    (titel, klein): (&str, &str),
    werte: Reglerwerte,
    wert: &mut f32,
) -> Option<Response> {
    let mut antwort = None;
    eigene(ui, titel, klein, |ui| {
        let regler = Regler::neu(teil, titel, wert, werte.bereich)
            .schritt(werte.schritt)
            .einheit(werte.einheit)
            .ausgang(werte.ausgang)
            .art(Reglerart::Zeile);
        antwort = Some(ui.add(regler));
    });
    antwort
}
