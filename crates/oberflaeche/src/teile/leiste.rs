//! Schwebende Leiste und das Feld für Werkzeuge darin.

use egui::{Align, InnerResponse, Layout, Margin, Ui, UiBuilder};

use crate::{
    Aussehen,
    farben::{Platzhalter, Tiefe, durchsichtig},
    kennung::{Merkmal, melden},
};

/// Fläche, auf der Bauteile nebeneinander liegen. Sie wird so groß wie ihr Inhalt.
#[derive(Clone, Copy, Debug)]
pub struct Leiste<'a> {
    teil: &'a str,
    art: Art,
    ecken: f32,
    innen: Margin,
    abstand: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Art {
    Schwebend,
    Feld,
    Fach,
}

impl<'a> Leiste<'a> {
    /// Schwebt über der Ansicht. `teil` ist die Klasse im Prototyp, zum Beispiel `bar unten`.
    pub fn neu(teil: &'a str) -> Self {
        Self {
            teil,
            art: Art::Schwebend,
            ecken: 18.0,
            innen: Margin::ZERO,
            abstand: 8.0,
        }
    }

    /// Helleres Feld in der unteren Leiste, in dem ein Werkzeug liegt.
    pub fn feld(teil: &'a str) -> Self {
        Self {
            art: Art::Feld,
            ecken: 16.0,
            innen: Margin::symmetric(12, 10),
            ..Self::neu(teil)
        }
    }

    /// Fach für eine Reihe von Knöpfen mit Häkchen.
    pub fn fach(teil: &'a str) -> Self {
        Self {
            art: Art::Fach,
            ecken: 12.0,
            innen: Margin::same(3),
            abstand: 4.0,
            ..Self::neu(teil)
        }
    }

    pub fn ecken(mut self, ecken: f32) -> Self {
        self.ecken = ecken;
        self
    }

    pub fn innen(mut self, innen: impl Into<Margin>) -> Self {
        self.innen = innen.into();
        self
    }

    pub fn abstand(mut self, abstand: f32) -> Self {
        self.abstand = abstand;
        self
    }

    pub fn zeige<R>(self, ui: &mut Ui, inhalt: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        let farben = Aussehen::von(ui.ctx()).farben;
        let platz = Platzhalter::neu(ui.painter());
        let innen = ui.available_rect_before_wrap() - self.innen;
        let bauen = UiBuilder::new()
            .max_rect(innen)
            .layout(Layout::top_down(Align::Min));
        let mut kind = ui.new_child(bauen);
        kind.spacing_mut().item_spacing.x = self.abstand;
        let ergebnis = kind.horizontal(inhalt).inner;
        let lage = kind.min_rect() + self.innen;
        let (fuellung, tiefe) = match self.art {
            Art::Schwebend => (farben.flaeche, Tiefe::Schwebend),
            Art::Feld => (farben.hoch, Tiefe::Flach),
            Art::Fach => (durchsichtig(farben.flaeche, 0.6), Tiefe::Flach),
        };
        platz.flaeche(ui.painter(), lage, self.ecken, fuellung, tiefe, &farben);
        melden(ui.ctx(), || {
            Merkmal::neu(self.teil, lage)
                .grund(fuellung)
                .ecken(self.ecken)
        });
        let antwort = ui.allocate_rect(lage, egui::Sense::hover());
        InnerResponse::new(ergebnis, antwort)
    }
}
