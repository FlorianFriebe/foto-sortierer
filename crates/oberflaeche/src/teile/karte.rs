//! Auswahlkarten: eine Form für jede Entscheidung mit Bild.

use egui::{
    Align, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Widget, WidgetInfo, pos2, vec2,
};

use super::{Bild, Schrift, Stand, fokusring, gefaerbt, gerundet, mit_druck, mit_hinweis, taster};
use crate::{
    Aussehen,
    farben::rund,
    kennung::{Merkmal, melden},
    schrift::{GRUND, NEBEN, Schnitt},
};

/// Karte mit Bild, Name und Erklärung. Die gewählte ist gefüllt und umrandet.
pub struct Auswahlkarte<'a> {
    teil: &'a str,
    text: &'a str,
    erklaerung: Option<&'a str>,
    bild: Option<Bild>,
    an: bool,
    hochkant: bool,
    bildplatz: f32,
}

impl<'a> Auswahlkarte<'a> {
    pub fn neu(teil: &'a str, text: &'a str) -> Self {
        Self {
            teil,
            text,
            erklaerung: None,
            bild: None,
            an: false,
            hochkant: false,
            bildplatz: 0.0,
        }
    }

    pub fn erklaerung(mut self, erklaerung: &'a str) -> Self {
        self.erklaerung = Some(erklaerung);
        self
    }

    pub fn bild(mut self, bild: Bild) -> Self {
        self.bild = Some(bild);
        self
    }

    /// Bilder verschiedener Breite stehen mittig in einer so breiten Spalte.
    pub fn bildplatz(mut self, breite: f32) -> Self {
        self.bildplatz = breite;
        self
    }

    pub fn an(mut self, an: bool) -> Self {
        self.an = an;
        self
    }

    /// Bild über dem Namen, für drei Karten nebeneinander.
    pub fn hochkant(mut self) -> Self {
        self.hochkant = true;
        self
    }
}

impl Widget for Auswahlkarte<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let farben = Aussehen::von(ui.ctx()).farben;
        let (vorn, neben) = if self.an {
            (farben.aufaw, farben.aufaw)
        } else {
            (farben.text, farben.leise)
        };
        let breite = ui.available_width();
        let titel = Schrift::neu(GRUND, Schnitt::Halbfett, vorn).zeile_hoch(1.3);
        let klein = Schrift::neu(NEBEN, Schnitt::Normal, neben).zeile_hoch(1.35);
        let bild = self.bild.map_or(egui::Vec2::ZERO, |b| b.platz(20.0));
        let bildplatz = bild.x.max(self.bildplatz);
        let platz = if self.hochkant {
            breite - 8.0
        } else {
            breite
                - 24.0
                - if bildplatz > 0.0 {
                    bildplatz + 12.0
                } else {
                    0.0
                }
        };
        let oben = titel.zeile(ui, self.text, platz);
        let gekuerzt = oben.elided;
        let unten = self
            .erklaerung
            .map(|e| (e, klein.zeilen(ui, e, platz, usize::MAX)));
        let texthoehe = oben.size().y + unten.as_ref().map_or(0.0, |(_, u)| u.size().y);
        let hoehe = if self.hochkant {
            78.0_f32.max(12.0 + bild.y + 8.0 + texthoehe + 10.0)
        } else {
            56.0_f32.max(texthoehe + 20.0)
        };

        let (_, lage) = ui.allocate_space(vec2(breite, hoehe));
        let info = WidgetInfo::selected(Role::RadioButton, ui.is_enabled(), self.an, self.text);
        let antwort = taster(ui, self.teil, lage, Sense::click(), info);
        let stand = Stand::von(ui.ctx(), &antwort);
        let grund = if self.an {
            farben.aw
        } else if stand.ueberfahren {
            farben.druck
        } else {
            farben.hoch
        };
        let ecken = if self.an { 20.0 } else { 14.0 };
        let ecken_jetzt = gerundet(ui.ctx(), antwort.id, ecken);
        let grund_jetzt = gefaerbt(ui.ctx(), antwort.id, grund);
        let faktor = if stand.gedrueckt { 0.97 } else { 1.0 };
        mit_druck(ui, &antwort, lage, faktor, |ui| {
            let maler = ui.painter();
            maler.rect_filled(lage, rund(ecken_jetzt), grund_jetzt);
            if self.an {
                let rand = Stroke::new(2.0, farben.akz);
                maler.rect_stroke(lage, rund(ecken_jetzt), rand, StrokeKind::Inside);
            }
            melden(ui.ctx(), || {
                Merkmal::neu(self.teil, lage).grund(grund).ecken(ecken)
            });
            let mitte = lage.center();
            let (bildmitte, mut y, links) = if self.hochkant {
                let y = lage.bottom() - 10.0 - texthoehe;
                (pos2(mitte.x, y - 8.0 - bild.y / 2.0), y, lage.left() + 4.0)
            } else {
                let x = lage.left() + 12.0;
                let links = if bildplatz > 0.0 {
                    x + bildplatz + 12.0
                } else {
                    x
                };
                (
                    pos2(x + bildplatz / 2.0, mitte.y),
                    mitte.y - texthoehe / 2.0,
                    links,
                )
            };
            if let Some(b) = self.bild {
                b.zeichnen(ui, maler, bildmitte, 20.0, vorn);
            }
            let richtung = if self.hochkant {
                Align::Center
            } else {
                Align::Min
            };
            let kasten =
                |y: f32, hoehe: f32| Rect::from_min_size(pos2(links, y), vec2(platz, hoehe));
            titel.schreiben(ui, maler, kasten(y, oben.size().y), richtung, self.text);
            y += oben.size().y;
            if let Some((text, satz)) = unten {
                let frei = (platz - satz.size().x) * richtung.to_factor();
                klein.setzen(ui, maler, pos2(links + frei, y), satz, text);
            }
        });
        if stand.tastatur {
            fokusring(ui, lage, ecken, 2.0);
        }
        mit_hinweis(antwort, gekuerzt, self.text, None)
    }
}
