//! Alle Ansichten. Jede Datei zeichnet einen Teil und hat dieselbe Form:
//!
//! ```ignore
//! pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>)
//! ```
//!
//! Der Platz ist `ui.max_rect()`. Was zu sehen ist, steht in `blatt.z` und `blatt.bilder`. Was der
//! Mensch tut, geht mit [`Blatt::befehl`] hinaus. Nur Rollstand, Bewegungen und Aufgeklapptes merkt
//! sich ein Teil selbst, im Speicher von egui. Beispiel: `docs/bauplan.md`, „So sieht ein Teil aus“.

pub mod aehnliche;
pub mod ansehen;
pub mod aussuchen;
pub mod einfuehrung;
pub mod einstellungen;
pub mod hilfe;
pub mod ordner;
pub mod programm;
pub mod start;

use egui::{Layout, Rect, Ui, UiBuilder};
use kern::{
    befehl::Befehl,
    zustand::{Ansicht, Zustand},
};

use crate::{bilder::Bilder, flug::Fluege};

/// Was jeder Teil einer Ansicht bekommt.
pub struct Blatt<'a> {
    pub z: &'a Zustand,
    pub bilder: &'a Bilder,
    pub fluege: &'a mut Fluege,
    befehle: Vec<Befehl>,
}

impl<'a> Blatt<'a> {
    pub fn neu(z: &'a Zustand, bilder: &'a Bilder, fluege: &'a mut Fluege) -> Self {
        Self {
            z,
            bilder,
            fluege,
            befehle: Vec::new(),
        }
    }

    /// Meldet, was der Mensch getan hat. Ausgeführt wird es nach dem Zeichnen.
    pub fn befehl(&mut self, befehl: Befehl) {
        self.befehle.push(befehl);
    }

    pub(crate) fn fertig(self) -> Vec<Befehl> {
        self.befehle
    }
}

/// Zeichnet einen Teil an seinen Platz. Zurück kommt die Fläche, die er wirklich belegt hat.
pub fn an(
    ui: &mut Ui,
    lage: Rect,
    blatt: &mut Blatt<'_>,
    teil: impl FnOnce(&mut Ui, &mut Blatt<'_>),
) -> Rect {
    let platz = UiBuilder::new()
        .max_rect(lage)
        .layout(Layout::top_down(egui::Align::Min));
    let mut kind = ui.new_child(platz);
    teil(&mut kind, blatt);
    kind.min_rect()
}

/// Der Inhalt unter der Kopfzeile.
pub(crate) fn inhalt(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let ganz = ui.ctx().content_rect();
    if blatt.z.ansicht == Ansicht::Aussuchen && blatt.z.vergleich.is_none() {
        aehnliche::hinaus(ui, blatt);
    }
    let teil = match blatt.z.ansicht {
        Ansicht::Start => start::zeichnen,
        Ansicht::Ordner => ordner::zeichnen,
        Ansicht::Aussuchen if blatt.z.vergleich.is_some() => aehnliche::zeichnen,
        Ansicht::Aussuchen => aussuchen::zeichnen,
        Ansicht::Ansehen => ansehen::zeichnen,
    };
    an(ui, ganz, blatt, teil);
}

/// Ein großes Bild oder die Diashow liegt über der ganzen Ansicht samt Kopfzeile.
pub(crate) fn verdeckt(z: &Zustand) -> bool {
    z.ansicht == Ansicht::Ansehen && z.ansehen.gross.is_some()
}

/// Was die ganze Ansicht samt Kopfzeile überdeckt.
pub(crate) fn darueber(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let ganz = ui.ctx().content_rect();
    if verdeckt(blatt.z) {
        let teil = if blatt.z.ansehen.diashow {
            ansehen::diashow::zeichnen
        } else {
            ansehen::gross::zeichnen
        };
        an(ui, ganz, blatt, teil);
    }
    if blatt.z.export.is_some() && matches!(blatt.z.ansicht, Ansicht::Start | Ansicht::Ordner) {
        // Im Kachelmenü beginnt er auch auf der Ordnerseite (S6)
        an(ui, ganz, blatt, ansehen::export::zeichnen);
    }
    if einfuehrung::offen(ui.ctx(), blatt.z) {
        an(ui, ganz, blatt, einfuehrung::zeichnen);
    }
    if blatt.z.ansicht == Ansicht::Aussuchen {
        aehnliche::gross(ui, blatt);
    }
    einstellungen::zeichnen(ui, blatt);
    programm::bericht(ui.ctx(), blatt);
}
