//! Fotos fliegen zwischen den Ansichten: aus der Lage, die sie eben noch hatten, an ihre neue.

use std::collections::HashMap;

use egui::{
    Color32, Context, Id, LayerId, Order, Rect, Ui, Vec2, emath::Rot2, load::SizedTexture, vec2,
};
use kern::zustand::Ansicht;

use crate::{
    Aussehen,
    bewegung::{Bewegbar, Kurve, Takt},
    farben::schatten,
    teile::{anzeige::gedrehtes_foto, vergroessert},
};

/// Ein Foto und der Teil davon, der zu sehen ist, von 0 bis 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Foto {
    pub bild: SizedTexture,
    pub ausschnitt: Rect,
}

/// Drehung in Grad, Deckkraft und Ecken an einem Ende des Flugs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ende {
    pub drehung: f32,
    pub deckkraft: f32,
    pub ecken: f32,
}

/// Wie ein Foto fliegt. Zeiten in Millisekunden, wie im Prototyp.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weg {
    pub dauer: f32,
    pub warten: f32,
    /// mit der eingestellten Feder statt gleichmäßig
    pub feder: bool,
    pub von: Ende,
    pub nach: Ende,
}

impl Default for Weg {
    fn default() -> Self {
        let ende = |ecken| Ende {
            drehung: 0.0,
            deckkraft: 1.0,
            ecken,
        };
        Self {
            dauer: 560.0,
            warten: 0.0,
            feder: false,
            von: ende(12.0),
            nach: ende(6.0),
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Flug {
    foto: Foto,
    von: Rect,
    nach: Rect,
    weg: Weg,
    beginn: f64,
    dauer: f64,
    kurve: Kurve,
}

/// Alle Fotos, die gerade fliegen, und wo sie in der Ansicht davor lagen.
///
/// Eine Ansicht merkt sich mit [`Fluege::merken`], wo ihre Fotos liegen. Die nächste fragt in
/// ihrem ersten Bild mit [`Fluege::vorher`] danach und schickt sie mit [`Fluege::holen`] los.
#[derive(Clone, Debug, Default)]
pub struct Fluege {
    ansicht: Option<(Ansicht, bool)>,
    seit: f64,
    neu: bool,
    orte: HashMap<String, Rect>,
    vorher: HashMap<String, Rect>,
    unterwegs: HashMap<String, Flug>,
}

impl Fluege {
    /// Vor dem Zeichnen. Wechselt die Ansicht, bleibt von der alten nur, wo ihre Fotos lagen.
    pub(crate) fn beginnen(&mut self, ctx: &Context, ansicht: (Ansicht, bool)) -> bool {
        let jetzt = ctx.input(|i| i.time);
        self.neu = self.ansicht.is_some_and(|bisher| bisher != ansicht);
        if self.neu {
            self.vorher = std::mem::take(&mut self.orte);
            self.unterwegs.clear();
            self.seit = jetzt;
        } else {
            self.vorher.clear();
            self.orte.clear();
        }
        if self.ansicht.is_none() {
            self.seit = f64::NEG_INFINITY;
        }
        self.ansicht = Some(ansicht);
        self.unterwegs
            .retain(|_, flug| jetzt < flug.beginn + flug.dauer);
        self.neu
    }

    /// Erstes Bild nach einem Wechsel der Ansicht.
    pub fn neu(&self) -> bool {
        self.neu
    }

    /// Hier liegt ein Foto. In jedem Bild melden.
    pub fn merken(&mut self, name: &str, lage: Rect) {
        self.orte.insert(name.to_owned(), lage);
    }

    /// Wo ein Foto in der Ansicht davor lag. Nur im ersten Bild danach.
    pub fn vorher(&self, name: &str) -> Option<Rect> {
        self.vorher.get(name).copied()
    }

    /// Schickt ein Foto los. `ziel` ist sein Name in der neuen Ansicht.
    pub fn holen(
        &mut self,
        ctx: &Context,
        ziel: &str,
        foto: Foto,
        von: Rect,
        nach: Rect,
        weg: Weg,
    ) {
        let takt = Aussehen::von(ctx).takt;
        if takt.steht() {
            return;
        }
        let flug = Flug {
            foto,
            von,
            nach,
            weg,
            beginn: ctx.input(|i| i.time) + takt.sekunden(weg.warten),
            dauer: takt.sekunden(weg.dauer),
            kurve: if weg.feder {
                Kurve::feder(takt.feder)
            } else {
                Kurve::Glatt
            },
        };
        self.unterwegs.insert(ziel.to_owned(), flug);
    }

    /// Ob das Foto noch fliegt. Die Ansicht lässt seinen Platz so lange leer. `lage` ist, wo es
    /// jetzt landen soll, falls sich das Fenster inzwischen geändert hat.
    pub fn unterwegs(&mut self, ziel: &str, lage: Rect) -> bool {
        self.unterwegs.get_mut(ziel).is_some_and(|flug| {
            flug.nach = lage;
            true
        })
    }

    pub fn laeuft(&self) -> bool {
        !self.unterwegs.is_empty()
    }

    /// Zeichnet alles, was fliegt, über die Ansicht.
    pub(crate) fn zeichnen(&self, ctx: &Context) {
        if self.unterwegs.is_empty() {
            return;
        }
        ctx.request_repaint();
        let jetzt = ctx.input(|i| i.time);
        let ebene = LayerId::new(Order::Middle, Id::unique("fluege"));
        let mut maler = ctx.layer_painter(ebene);
        // Feste Reihenfolge, damit sich Überlagertes nicht abwechselt
        let mut fluege: Vec<_> = self.unterwegs.iter().collect();
        fluege.sort_by(|a, b| b.1.beginn.total_cmp(&a.1.beginn).then(a.0.cmp(b.0)));
        for (_, flug) in fluege {
            let t = ((jetzt - flug.beginn) / flug.dauer).clamp(0.0, 1.0) as f32;
            let t = flug.kurve.wert(t);
            let wert = |von: f32, nach: f32| f32::zwischen(von, nach, t);
            let (von, nach) = (flug.weg.von, flug.weg.nach);
            let lage = Rect::zwischen(flug.von, flug.nach, t);
            if !lage.is_positive() {
                continue;
            }
            let ecken = wert(von.ecken, nach.ecken).clamp(0.5, lage.size().min_elem() / 2.0);
            let drehung = Rot2::from_angle(wert(von.drehung, nach.drehung).to_radians());
            maler.set_opacity(wert(von.deckkraft, nach.deckkraft).clamp(0.0, 1.0));
            let dunkel = Color32::from_black_alpha(0x88);
            schatten(&maler, lage, ecken, [0.0, 10.0], 30.0, -8.0, dunkel);
            let uv = fuellend(flug.foto, lage.size());
            maler.add(gedrehtes_foto(&flug.foto.bild, uv, lage, ecken, drehung));
        }
    }

    /// Lässt Teile einer neuen Ansicht nacheinander erscheinen. `nr` ist ihre Stelle.
    pub fn erscheinen<R>(&self, ui: &mut Ui, nr: usize, inhalt: impl FnOnce(&mut Ui) -> R) -> R {
        let takt = Aussehen::von(ui.ctx()).takt;
        let jetzt = ui.input(|i| i.time);
        let t = erschienen(&takt, jetzt - self.seit, nr);
        if t >= 1.0 {
            return inhalt(ui);
        }
        ui.ctx().request_repaint();
        let wert = Kurve::feder(takt.feder).wert(t);
        ui.scope(|ui| {
            ui.set_opacity(wert.clamp(0.0, 1.0));
            let mitte = ui.max_rect().center();
            let versatz = vec2(0.0, 18.0 * (1.0 - wert));
            ui.with_visual_transform(egui::emath::TSTransform::from_translation(versatz), |ui| {
                vergroessert(ui, mitte, 0.96 + 0.04 * wert, inhalt)
            })
            .inner
        })
        .inner
    }
}

fn erschienen(takt: &Takt, seit: f64, nr: usize) -> f32 {
    let dauer = takt.sekunden(480.0);
    if dauer <= 0.0 {
        return 1.0;
    }
    let warten = takt.sekunden(32.0 * nr as f32);
    ((seit - warten) / dauer).clamp(0.0, 1.0) as f32
}

/// Teil des Ausschnitts, der das Feld ohne Verzerrung füllt. So passt er in jede Zwischenlage.
fn fuellend(foto: Foto, feld: Vec2) -> Rect {
    let sichtbar = foto.bild.size * foto.ausschnitt.size();
    let faktor = (feld.x / sichtbar.x).max(feld.y / sichtbar.y);
    let anteil = feld / (sichtbar * faktor);
    Rect::from_center_size(foto.ausschnitt.center(), foto.ausschnitt.size() * anteil)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{RawInput, TextureId, pos2};

    fn foto() -> Foto {
        Foto {
            bild: SizedTexture::new(TextureId::default(), [300.0, 200.0]),
            ausschnitt: Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        }
    }

    fn bild(ctx: &Context, zeit: f64, mut inhalt: impl FnMut(&Context)) {
        let eingabe = RawInput {
            time: Some(zeit),
            ..Default::default()
        };
        let mut aus = ctx.run_ui(eingabe, |ui| inhalt(ui.ctx()));
        aus.textures_delta.clear();
    }

    #[test]
    fn neue_ansicht_kennt_den_ort_der_alten_nur_im_ersten_bild() {
        let ctx = Context::default();
        let mut fluege = Fluege::default();
        let lage = Rect::from_min_size(pos2(10.0, 20.0), vec2(300.0, 200.0));
        bild(&ctx, 0.0, |ctx| {
            assert!(!fluege.beginnen(ctx, (Ansicht::Aussuchen, false)));
            fluege.merken("karte", lage);
        });
        bild(&ctx, 0.1, |ctx| {
            assert!(fluege.beginnen(ctx, (Ansicht::Ansehen, false)));
            assert_eq!(fluege.vorher("karte"), Some(lage));
        });
        bild(&ctx, 0.2, |ctx| {
            assert!(!fluege.beginnen(ctx, (Ansicht::Ansehen, false)));
            assert_eq!(fluege.vorher("karte"), None);
        });
    }

    #[test]
    fn flug_endet_von_allein_und_beim_naechsten_wechsel_sofort() {
        let ctx = Context::default();
        let mut fluege = Fluege::default();
        let (von, nach) = (
            Rect::from_min_size(pos2(0.0, 0.0), vec2(30.0, 20.0)),
            Rect::ZERO,
        );
        bild(&ctx, 0.0, |ctx| {
            fluege.beginnen(ctx, (Ansicht::Aussuchen, false));
            fluege.holen(ctx, "karte", foto(), von, nach, Weg::default());
        });
        bild(&ctx, 0.3, |ctx| {
            fluege.beginnen(ctx, (Ansicht::Aussuchen, false));
            assert!(fluege.unterwegs("karte", nach));
        });
        bild(&ctx, 0.31, |ctx| {
            fluege.beginnen(ctx, (Ansicht::Start, false));
            assert!(!fluege.laeuft(), "Reste aus der alten Ansicht");
            fluege.holen(ctx, "karte", foto(), von, nach, Weg::default());
        });
        bild(&ctx, 1.0, |ctx| {
            fluege.beginnen(ctx, (Ansicht::Start, false));
            assert!(!fluege.laeuft());
        });
    }

    #[test]
    fn foto_wird_unterwegs_nicht_verzerrt() {
        for feld in [vec2(300.0, 200.0), vec2(100.0, 100.0), vec2(40.0, 400.0)] {
            let uv = fuellend(foto(), feld);
            let gezeigt = foto().bild.size * uv.size();
            assert!((gezeigt.x / gezeigt.y - feld.x / feld.y).abs() < 1e-3);
            assert!(uv.width() <= 1.0001 && uv.height() <= 1.0001);
        }
    }
}
