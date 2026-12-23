//! Auswahlkarten: eine Form für jede Entscheidung mit Bild.

use std::sync::Arc;

use egui::{
    Align, Color32, Galley, Response, Role, Sense, Stroke, StrokeKind, Ui, Widget, WidgetInfo,
    pos2, vec2,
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
    /// Platz rechts vom Namen, wenn er umbricht statt zu enden, und wie knapp er sein darf
    umbruch: Option<(f32, f32)>,
    mindestens: f32,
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
            umbruch: None,
            mindestens: 0.0,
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

    /// Lange Namen gehen in der nächsten Zeile weiter und lassen rechts so viel Platz frei.
    /// Bliebe ein Wort nur dadurch nicht ganz, genügt `knapp`.
    pub fn umbrechen(mut self, frei: f32, knapp: f32) -> Self {
        self.umbruch = Some((frei, knapp));
        self
    }

    /// Mindestens so hoch wie die Karte daneben.
    pub fn mindestens(mut self, hoehe: f32) -> Self {
        self.mindestens = hoehe;
        self
    }

    /// Höhe, die Name und Erklärung bei dieser Breite brauchen.
    pub(crate) fn hoehe(&self, ui: &Ui, breite: f32) -> f32 {
        self.satz(ui, breite, Color32::PLACEHOLDER, Color32::PLACEHOLDER)
            .hoehe
    }

    fn satz(&self, ui: &Ui, breite: f32, vorn: Color32, neben: Color32) -> Satz {
        let titel = Schrift::neu(GRUND, Schnitt::Halbfett, vorn).zeile_hoch(1.3);
        let klein = Schrift::neu(NEBEN, Schnitt::Normal, neben).zeile_hoch(1.35);
        let bild = self.bild.map_or(egui::Vec2::ZERO, |b| b.platz(20.0));
        let bildplatz = bild.x.max(self.bildplatz);
        let platz = if self.hochkant {
            breite - 8.0
        } else {
            let links = if bildplatz > 0.0 {
                bildplatz + 12.0
            } else {
                0.0
            };
            breite - 24.0 - links
        };
        let oben = match self.umbruch {
            Some((frei, knapp)) => {
                let woerter = self.text.split_whitespace();
                let wort = woerter.map(|w| titel.breite(ui, w)).fold(0.0, f32::max);
                let frei = if wort > platz - frei && wort <= platz - knapp {
                    knapp
                } else {
                    frei
                };
                titel.zeilen(ui, self.text, platz - frei, usize::MAX)
            }
            None => titel.zeile(ui, self.text, platz),
        };
        let unten = self
            .erklaerung
            .map(|e| klein.zeilen(ui, e, platz, usize::MAX));
        let texthoehe = oben.size().y + unten.as_ref().map_or(0.0, |u| u.size().y);
        let hoehe = if self.hochkant {
            78.0_f32.max(12.0 + bild.y + 8.0 + texthoehe + 10.0)
        } else {
            56.0_f32.max(texthoehe + 20.0)
        };
        Satz {
            titel,
            klein,
            bild,
            bildplatz,
            platz,
            oben,
            unten,
            texthoehe,
            hoehe: hoehe.max(self.mindestens),
        }
    }
}

/// Gesetzte Texte und Maße einer Karte.
struct Satz {
    titel: Schrift,
    klein: Schrift,
    bild: egui::Vec2,
    bildplatz: f32,
    platz: f32,
    oben: Arc<Galley>,
    unten: Option<Arc<Galley>>,
    texthoehe: f32,
    hoehe: f32,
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
        let Satz {
            titel,
            klein,
            bild,
            bildplatz,
            platz,
            oben,
            unten,
            texthoehe,
            hoehe,
        } = self.satz(ui, breite, vorn, neben);
        let gekuerzt = oben.elided;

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
            let ecke = |y: f32, satz: &Galley| {
                pos2(links + (platz - satz.size().x) * richtung.to_factor(), y)
            };
            let hoehe = oben.size().y;
            titel.setzen(ui, maler, ecke(y, &oben), oben, self.text);
            y += hoehe;
            if let (Some(text), Some(satz)) = (self.erklaerung, unten) {
                klein.setzen(ui, maler, ecke(y, &satz), satz, text);
            }
        });
        if stand.tastatur {
            fokusring(ui, lage, ecken, 2.0);
        }
        mit_hinweis(antwort, gekuerzt, self.text, None)
    }
}
