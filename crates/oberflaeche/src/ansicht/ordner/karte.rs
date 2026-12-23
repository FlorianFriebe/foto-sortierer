//! Karte mit vier Reitern (B22): Auswahl, Rahmen, Ablage, Qualität.

use egui::{Id, Ui};

use super::{ablage, auswahl, qualitaet, rahmen, vorlage};
use crate::ansicht::Blatt;

/// Welcher Reiter offen ist. Das weiß nur die Oberfläche.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reiter {
    #[default]
    Auswahl,
    Rahmen,
    Ablage,
    Qualitaet,
}

fn platz() -> Id {
    Id::unique("ordner::reiter")
}

/// Platz: rechts, 392 breit, Höhe nach Inhalt.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    match ui.data(|d| d.get_temp(platz())).unwrap_or_default() {
        Reiter::Auswahl => {
            vorlage::zeichnen(ui, blatt);
            auswahl::zeichnen(ui, blatt);
        }
        Reiter::Rahmen => rahmen::zeichnen(ui, blatt),
        Reiter::Ablage => ablage::zeichnen(ui, blatt),
        Reiter::Qualitaet => qualitaet::zeichnen(ui, blatt),
    }
}
