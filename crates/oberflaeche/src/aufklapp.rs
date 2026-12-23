//! Aufklappfeld: öffnet sich an einem Knopf, bleibt im Fenster, schließt mit Esc oder Klick daneben.

use egui::{
    Color32, Context, Frame, Popup, PopupAnchor, PopupCloseBehavior, Pos2, Rect, RectAlign,
    Response, ScrollArea, Shape, Stroke, StrokeKind, Ui, epaint::RectShape, layers::ShapeIdx, pos2,
    scroll_area::ScrollBarVisibility,
};

use crate::{
    Aussehen,
    bewegung::{Uebergang, bewegt},
    farben::{Farben, Platzhalter, Tiefe, rund, schattenform},
    kennung::{Merkmal, melden},
    teile::vergroessert,
};

/// So weit bleibt es vom Rand des Fensters weg.
const RAND: f32 = 12.0;
/// Abstand zum Knopf
const LUECKE: f32 = 10.0;
/// Danach richtet sich die Lage, auch wenn das Feld schmaler ist. So liegt es in der Vorlage.
const BREITE: f32 = 312.0;

/// Wo das Feld liegt.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Platz {
    /// mittig am Knopf
    Knopf,
    /// am Rand des Fensters, über dieser Höhe
    Rand { links: bool, ueber: f32 },
    /// an der Maus, etwa bei einem Menü
    Punkt(Pos2),
}

/// Feld, das sich beim Klick auf einen Knopf öffnet, oben oder unten, wo Platz ist.
///
/// Es wächst mit der Feder und schließt mit Esc, einem Klick daneben, `ui.close()` oder erneutem
/// Klick auf den Knopf.
pub struct Aufklappfeld<'a> {
    knopf: &'a Response,
    breite: f32,
    innen: f32,
    abstand: f32,
    platz: Platz,
}

impl<'a> Aufklappfeld<'a> {
    pub fn neu(knopf: &'a Response) -> Self {
        Self {
            knopf,
            breite: BREITE,
            innen: 20.0,
            abstand: 16.0,
            platz: Platz::Knopf,
        }
    }

    pub fn breite(mut self, breite: f32) -> Self {
        self.breite = breite;
        self
    }

    /// Abstand vom Rand zum Inhalt.
    pub fn innen(mut self, innen: f32) -> Self {
        self.innen = innen;
        self
    }

    /// Abstand zwischen den Zeilen.
    pub fn abstand(mut self, abstand: f32) -> Self {
        self.abstand = abstand;
        self
    }

    /// Links oder rechts am Fenster statt am Knopf, damit das Foto zu sehen bleibt.
    /// `ueber` ist die Oberkante dessen, was darunter liegt.
    pub fn am_rand(mut self, links: bool, ueber: f32) -> Self {
        self.platz = Platz::Rand { links, ueber };
        self
    }

    /// An dieser Stelle statt am Knopf. Ein Klick auf den Knopf öffnet es dann nicht, das macht
    /// [`menue::oeffnen`](crate::teile::menue::oeffnen).
    pub(crate) fn am_punkt(mut self, ort: Pos2) -> Self {
        self.platz = Platz::Punkt(ort);
        self
    }

    /// Ob das Feld zu diesem Knopf gerade offen ist.
    pub fn ist_offen(knopf: &Response) -> bool {
        Popup::is_id_open(&knopf.ctx, Popup::default_response_id(knopf))
    }

    /// Anker für egui und die Richtung, in die sich das Feld öffnet.
    fn lage(&self, fenster: Rect) -> (Rect, bool) {
        let knopf = self.knopf.rect;
        match self.platz {
            Platz::Knopf => {
                let oben = knopf.top() - fenster.top() > fenster.height() / 2.0;
                let links = (knopf.center().x - BREITE / 2.0)
                    .min(fenster.right() - BREITE - RAND)
                    .max(fenster.left() + RAND);
                let anker = Rect::from_x_y_ranges(links..=links + self.breite, knopf.y_range());
                (anker, oben)
            }
            Platz::Rand { links, ueber } => {
                let rand = 16.0;
                let x = if links {
                    fenster.left() + rand
                } else {
                    fenster.right() - rand - BREITE
                };
                (
                    Rect::from_min_max(pos2(x, ueber), pos2(x + self.breite, ueber)),
                    true,
                )
            }
            Platz::Punkt(ort) => {
                let oben = ort.y - fenster.top() > fenster.height() / 2.0;
                let links = ort
                    .x
                    .min(fenster.right() - self.breite - RAND)
                    .max(fenster.left() + RAND);
                let anker = Rect::from_x_y_ranges(links..=links + self.breite, ort.y..=ort.y);
                (anker, oben)
            }
        }
    }

    fn luecke(&self) -> f32 {
        match self.platz {
            Platz::Punkt(_) => 6.0,
            _ => LUECKE,
        }
    }

    /// `None`, solange es zu ist.
    pub fn zeige<R>(self, ui: &Ui, inhalt: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        let ctx = ui.ctx();
        let farben = Aussehen::von(ctx).farben;
        let knopf = self.knopf;
        let feld = Popup::default_response_id(knopf);
        let war_offen = Popup::is_id_open(ctx, feld);
        let umschalten = knopf.clicked() && !matches!(self.platz, Platz::Punkt(_));
        let offen = war_offen != umschalten;
        let uebergang = if offen {
            Uebergang::AufklappenAuf
        } else {
            Uebergang::AufklappenZu
        };
        let ziel = if offen { 1.0 } else { 0.0 };
        let auf: f32 = bewegt(ctx, feld.with("auf"), ziel, uebergang);
        if umschalten {
            Popup::toggle_id(ctx, feld);
        }
        let fenster = ctx.content_rect();
        let (anker, nach_oben) = self.lage(fenster);
        let luecke = self.luecke();
        let ausrichtung = if nach_oben {
            RectAlign::TOP_START
        } else {
            RectAlign::BOTTOM_START
        };
        // Zum Schließen bleibt es noch kurz stehen, nimmt aber nichts mehr an
        let mut aufklapp = Popup::from_response(knopf)
            .anchor(PopupAnchor::ParentRect(anker))
            .align(ausrichtung)
            .align_alternatives(&[])
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .frame(Frame::NONE)
            .gap(luecke)
            .width(self.breite)
            .interactable(offen);
        aufklapp = if offen {
            aufklapp.open_memory(None)
        } else {
            aufklapp.open(auf > 0.01)
        };
        // Es wächst aus dem Knopf heraus
        let x = match self.platz {
            Platz::Knopf => knopf.rect.center().x.clamp(anker.left(), anker.right()),
            Platz::Rand { links: true, .. } => anker.left(),
            Platz::Rand { links: false, .. } => anker.right(),
            Platz::Punkt(ort) => ort.x.clamp(anker.left(), anker.right()),
        };
        let wurzel = if nach_oben {
            pos2(x, anker.top() - luecke)
        } else {
            pos2(x, anker.bottom() + luecke)
        };
        let gezeigt = aufklapp.show(|ui| {
            if !offen {
                ui.disable();
            }
            ui.set_opacity(auf.clamp(0.0, 1.0));
            ui.set_width(self.breite);
            let flaeche = Hintergrund::neu(ui);
            vergroessert(ui, wurzel, 0.7 + 0.3 * auf, |ui: &mut Ui| {
                let ergebnis = ScrollArea::vertical()
                    .max_height(fenster.height() - 100.0)
                    // Sonst bliebe es so niedrig wie zuvor, wenn der Inhalt wächst
                    .min_scrolled_height(fenster.height() - 100.0)
                    .scroll_bar_visibility(ScrollBarVisibility::VisibleWhenNeeded)
                    .show(ui, |ui| {
                        let innen = Frame::NONE.inner_margin(self.innen);
                        innen.show(ui, |ui| {
                            ui.set_width(self.breite - 2.0 * self.innen);
                            ui.spacing_mut().item_spacing.y = self.abstand;
                            inhalt(ui)
                        })
                    });
                let mut lage = ergebnis.inner_rect;
                lage.set_height(lage.height().min(ergebnis.content_size.y));
                flaeche.zeichnen(ui, lage, &farben);
                ergebnis.inner.inner
            })
        });
        if war_offen && !Popup::is_id_open(ctx, feld) && !knopf.clicked() {
            // Zurück dorthin, wo die Tastatur vorher war
            knopf.request_focus();
        }
        gezeigt.map(|g| g.inner)
    }
}

/// Schließt alles Aufgeklappte, etwa beim Wechsel der Ansicht.
pub fn alles_schliessen(ctx: &Context) {
    Popup::close_all(ctx);
}

/// Schatten, Rand und Fläche hinter dem Inhalt. Die Größe steht erst danach fest.
struct Hintergrund {
    schatten: ShapeIdx,
    rand: ShapeIdx,
    platz: Platzhalter,
}

impl Hintergrund {
    fn neu(ui: &Ui) -> Self {
        Self {
            schatten: ui.painter().add(Shape::Noop),
            rand: ui.painter().add(Shape::Noop),
            platz: Platzhalter::neu(ui.painter()),
        }
    }

    fn zeichnen(self, ui: &Ui, lage: Rect, farben: &Farben) {
        const ECKEN: f32 = 20.0;
        let maler = ui.painter().with_clip_rect(Rect::EVERYTHING);
        let (linie, dunkel) = if farben.dunkel {
            (Color32::from_white_alpha(0x14), Color32::BLACK)
        } else {
            (
                Color32::from_black_alpha(0x0f),
                Color32::from_black_alpha(0x55),
            )
        };
        let schatten = schattenform(lage, ECKEN, [0.0, 20.0], 50.0, -10.0, dunkel);
        let schatten = schatten.into_iter().flatten().map(Shape::from);
        maler.set(self.schatten, Shape::Vec(schatten.collect()));
        let strich = Stroke::new(1.0, linie);
        let rand = RectShape::stroke(lage, rund(ECKEN), strich, StrokeKind::Outside);
        maler.set(self.rand, rand);
        self.platz
            .flaeche(&maler, lage, ECKEN, farben.flaeche, Tiefe::Kante, farben);
        melden(ui.ctx(), || {
            Merkmal::neu("pop", lage).grund(farben.flaeche).ecken(ECKEN)
        });
    }
}
