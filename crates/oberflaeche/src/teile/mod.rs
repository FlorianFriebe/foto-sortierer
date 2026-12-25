//! Bauteile, aus denen alle Ansichten bestehen (docs/design.md, Abschnitt 3).
//!
//! Jedes Bauteil bekommt die Kennung aus dem Prototyp (`data-a`). Sie muss im Fenster einmalig sein.

pub(crate) mod anzeige;
mod entscheiden;
pub(crate) mod feld;
pub(crate) mod fertig;
mod karte;
mod knopf;
mod leiste;
pub(crate) mod liste;
pub mod menue;
mod regler;
mod umschaltung;

pub use anzeige::{Faecher, Fortschritt, KleinesBild, Ring};
pub use entscheiden::Entscheidungsknopf;
pub(crate) use feld::alles_markieren;
pub use feld::{Textfeld, Zahlenfeld};
pub use fertig::{FertigesBild, Sicht};
pub use karte::Auswahlkarte;
pub use knopf::{Art, Knopf, Werkzeugknopf, taste};
pub(crate) use knopf::{Tastengroesse, taste_in, tastenbreite};
pub use leiste::Leiste;
pub use liste::{Auswahlliste, Eintrag};
pub use menue::Menuepunkt;
pub(crate) use regler::beim_foto_loslassen;
pub use regler::{Einheit, Regler, Reglerart};
pub use umschaltung::{Schalter, Teil, Umschaltung};

use std::{borrow::Borrow, sync::Arc};

use egui::{
    Align, Color32, Context, Event, Galley, Id, Painter, Pos2, Rect, Response, Sense, Stroke,
    StrokeKind, Ui, Vec2, WidgetInfo,
    emath::TSTransform,
    layers::{PaintList, ShapeIdx},
    pos2,
    text::{LayoutJob, TextFormat, TextWrapping},
    vec2,
};

use kern::auswahl::Schriftart;

use crate::{
    Aussehen,
    bewegung::{Uebergang, bewegt},
    farben::{Farben, rund},
    kennung::{self, Merkmal, kennung, melden},
    schrift::{Schnitt, fotoschrift, grundlinie, schmale_ziffern, schrift},
    symbole::{Symbol, Zeilen, symbol, zeilen},
};

/// Deckkraft gesperrter Bauteile
pub(crate) const GESPERRT: f32 = 0.45;

/// Worauf ein Bauteil liegt. Danach richtet sich seine eigene Fläche.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Untergrund {
    /// Karten und Leisten
    #[default]
    Karte,
    /// das hellere Feld in der unteren Leiste
    Feld,
}

/// Was gerade mit einem Bauteil geschieht.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stand {
    pub ueberfahren: bool,
    pub gedrueckt: bool,
    /// mit der Tastatur gewählt
    pub tastatur: bool,
}

impl Stand {
    pub(crate) fn von(ctx: &Context, antwort: &Response) -> Self {
        // Immer fragen, sonst entgeht ihr ein Mausklick, solange nichts gewählt ist
        let tastatur = tastatur_zuletzt(ctx);
        ctx.data(|daten| daten.get_temp(vorgabe()))
            .unwrap_or_else(|| Self {
                ueberfahren: antwort.hovered(),
                gedrueckt: antwort.is_pointer_button_down_on(),
                tastatur: tastatur && antwort.has_focus(),
            })
    }

    /// Ein Feld zum Tippen zeigt seinen Ring auch nach einem Klick.
    fn von_feld(ctx: &Context, antwort: &Response) -> Self {
        let stand = Self::von(ctx, antwort);
        Self {
            tastatur: stand.tastatur || antwort.has_focus(),
            ..stand
        }
    }
}

/// Ob zuletzt eine Taste gedrückt wurde und nicht die Maus. Nur dann ist zu sehen, was gewählt ist.
fn tastatur_zuletzt(ctx: &Context) -> bool {
    let platz = Id::unique("oberflaeche::tastatur");
    let bild = ctx.cumulative_pass_nr();
    let (stand, vorher) = ctx.data(|d| d.get_temp(platz)).unwrap_or((u64::MAX, true));
    if stand == bild {
        return vorher;
    }
    let jetzt = ctx.input(|i| {
        i.events
            .iter()
            .fold(vorher, |bisher, ereignis| match ereignis {
                Event::Key { pressed: true, .. } => true,
                Event::PointerButton { pressed: true, .. } => false,
                _ => bisher,
            })
    });
    ctx.data_mut(|d| d.insert_temp(platz, (bild, jetzt)));
    jetzt
}

fn vorgabe() -> Id {
    Id::unique("oberflaeche::stand")
}

/// Zeichnet Bauteile in einem festen Stand, für die Musterseite.
pub fn zeige_als<R>(ui: &mut Ui, stand: Stand, inhalt: impl FnOnce(&mut Ui) -> R) -> R {
    ui.data_mut(|daten| daten.insert_temp(vorgabe(), stand));
    let ergebnis = inhalt(ui);
    ui.data_mut(|daten| daten.remove::<Stand>(vorgabe()));
    ergebnis
}

/// Kleines Bild in Knöpfen und Karten.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bild {
    Symbol(Symbol),
    /// gefülltes Symbol
    Voll(Symbol),
    /// Umriss eines Formats: Breite zu Höhe, längere Seite in Punkten
    Form(f32, f32, f32),
    /// Umriss in Knöpfen, mit dünnerem Strich
    KleineForm(f32, f32, f32),
    /// Querformat und Hochformat nebeneinander, längere Seite in Punkten
    BeideFormen(f32),
    /// Ausrichtung von Text
    Zeilen(Zeilen),
}

impl Bild {
    /// `groesse` gilt für Symbole. Formen bringen ihre eigene mit.
    fn platz(self, groesse: f32) -> Vec2 {
        match self {
            Self::Symbol(_) | Self::Voll(_) | Self::Zeilen(_) => Vec2::splat(groesse),
            Self::Form(b, h, laenge) | Self::KleineForm(b, h, laenge) => {
                vec2(b, h) * (laenge / b.max(h))
            }
            Self::BeideFormen(laenge) => vec2(laenge * 5.0 / 3.0 + 4.0, laenge),
        }
    }

    pub(crate) fn zeichnen(
        self,
        ui: &Ui,
        maler: &Painter,
        mitte: Pos2,
        groesse: f32,
        farbe: Color32,
    ) {
        let platz = Rect::from_center_size(mitte, self.platz(groesse));
        let umriss = |lage: Rect, ecken: f32, strich: f32| {
            let strich = Stroke::new(strich, farbe);
            maler.rect_stroke(lage, rund(ecken), strich, StrokeKind::Inside);
        };
        match self {
            Self::Symbol(zeichen) => symbol(maler, mitte, groesse, zeichen, false, 0.0, farbe),
            Self::Voll(zeichen) => symbol(maler, mitte, groesse, zeichen, true, 0.0, farbe),
            Self::Zeilen(art) => zeilen(maler, mitte, groesse, art, farbe),
            Self::Form(..) => umriss(platz, 4.0, 2.0),
            Self::KleineForm(..) => umriss(platz, 3.0, 1.8),
            Self::BeideFormen(laenge) => {
                let kurz = laenge * 2.0 / 3.0;
                let quer = pos2(platz.left(), platz.bottom() - kurz);
                umriss(Rect::from_min_size(quer, vec2(laenge, kurz)), 4.0, 2.0);
                let hoch = pos2(platz.right() - kurz, platz.top());
                umriss(Rect::from_min_size(hoch, vec2(kurz, laenge)), 4.0, 2.0);
            }
        }
        if matches!(self, Self::Symbol(_) | Self::Voll(_) | Self::Zeilen(_)) {
            melden(ui.ctx(), || Merkmal::neu("symbol", platz));
        }
    }
}

/// Eine Schriftart in Größe, Stärke und Farbe.
#[derive(Clone, Copy)]
pub(crate) struct Schrift {
    groesse: f32,
    schnitt: Schnitt,
    farbe: Color32,
    /// Zeilenhöhe im Verhältnis zur Größe
    zeile: f32,
    /// zusätzlicher Abstand zwischen Buchstaben im Verhältnis zur Größe
    sperrung: f32,
    /// Schrift vom Foto statt der des Programms
    art: Schriftart,
    schmale_ziffern: bool,
}

impl Schrift {
    pub(crate) fn neu(groesse: f32, schnitt: Schnitt, farbe: Color32) -> Self {
        Self {
            groesse,
            schnitt,
            farbe,
            zeile: 1.45,
            sperrung: 0.0,
            art: Schriftart::Klar,
            schmale_ziffern: false,
        }
    }

    /// In einer Schrift, die es für den Text auf dem Foto gibt.
    pub(crate) fn in_art(self, art: Schriftart) -> Self {
        Self { art, ..self }
    }

    pub(crate) fn zeile_hoch(self, zeile: f32) -> Self {
        Self { zeile, ..self }
    }

    /// Buchstabenabstand wie `letter-spacing` in em, bei Überschriften leicht negativ.
    pub(crate) fn gesperrt(self, sperrung: f32) -> Self {
        Self { sperrung, ..self }
    }

    /// Ziffern so breit, wie sie aussehen. Gibt es nur in [`Schnitt::Mittel`].
    pub(crate) fn schmale_ziffern(self, schmal: bool) -> Self {
        let schmale_ziffern = schmal && self.schnitt == Schnitt::Mittel;
        Self {
            schmale_ziffern,
            ..self
        }
    }

    fn hoehe(self) -> f32 {
        self.groesse * self.zeile
    }

    fn format(self) -> TextFormat {
        let schriftart = if self.schmale_ziffern {
            schmale_ziffern(self.groesse)
        } else if self.art == Schriftart::Klar {
            schrift(self.groesse, self.schnitt)
        } else {
            fotoschrift(self.groesse, self.art)
        };
        TextFormat {
            line_height: Some(self.hoehe()),
            extra_letter_spacing: self.sperrung * self.groesse,
            ..TextFormat::simple(schriftart, self.farbe)
        }
    }

    /// Eine Zeile. Was nicht in `breite` passt, endet mit „…“.
    pub(crate) fn zeile(self, ui: &Ui, text: &str, breite: f32) -> Arc<Galley> {
        // Ein Hauch mehr, damit Rundung nie zum Kürzen führt
        self.zeilen(ui, text, breite + 0.5, 1)
    }

    pub(crate) fn zeilen(self, ui: &Ui, text: &str, breite: f32, hoechstens: usize) -> Arc<Galley> {
        let mut satz = LayoutJob::single_section(text.to_owned(), self.format());
        satz.wrap = TextWrapping {
            max_width: breite.max(0.0),
            max_rows: hoechstens,
            break_anywhere: hoechstens == 1,
            overflow_character: Some('…'),
        };
        ui.fonts_mut(|f| f.layout_job(satz))
    }

    pub(crate) fn breite(self, ui: &Ui, text: &str) -> f32 {
        self.zeile(ui, text, f32::INFINITY).size().x
    }

    /// Setzt gesetzten Text an seine Stelle. `text` ist der ganze Wortlaut.
    pub(crate) fn setzen(
        self,
        ui: &Ui,
        maler: &Painter,
        ecke: Pos2,
        satz: Arc<Galley>,
        text: &str,
    ) {
        let lage = Rect::from_min_size(ecke, satz.size());
        self.malen(ui, maler, ecke, satz);
        melden(ui.ctx(), || {
            Merkmal::neu("text", lage).text(text, self.groesse, self.schnitt, self.farbe)
        });
    }

    /// Trägt den Text beim Bauteil selbst ein, wo die Vorlage ihn nicht einzeln führt.
    pub(crate) fn nennen(self, merkmal: Merkmal, text: &str) -> Merkmal {
        merkmal.text(text, self.groesse, self.schnitt, self.farbe)
    }

    pub(crate) fn malen(self, ui: &Ui, maler: &Painter, ecke: Pos2, satz: Arc<Galley>) {
        let ecke = ecke + vec2(0.0, self.versatz(ui, ecke.y, &satz));
        maler.galley(ecke, satz, self.farbe);
    }

    /// Rückt die Grundlinie auf den Bildpunkt, auf dem sie im Browser liegt. egui rundet anders.
    fn versatz(self, ui: &Ui, oben: f32, satz: &Galley) -> f32 {
        let punkte = ui.pixels_per_point();
        let runden = |wert: f32| (wert * punkte).round() / punkte;
        let erste = satz
            .rows
            .first()
            .and_then(|reihe| Some(reihe.pos.y + reihe.glyphs.first()?.pos.y));
        erste.map_or(0.0, |ist| {
            let soll = oben + self.hoehe() / 2.0 + grundlinie(self.art) * self.groesse;
            runden(soll) - runden(ist) - oben
        })
    }

    /// Schreibt eine Zeile in einen Kasten, senkrecht mittig. Sagt, ob sie gekürzt ist.
    pub(crate) fn schreiben(
        self,
        ui: &Ui,
        maler: &Painter,
        kasten: Rect,
        waagerecht: Align,
        text: &str,
    ) -> bool {
        let satz = self.zeile(ui, text, kasten.width());
        let gekuerzt = satz.elided;
        let frei = kasten.size() - satz.size();
        let ecke = kasten.min + vec2(frei.x * waagerecht.to_factor(), frei.y / 2.0);
        self.setzen(ui, maler, ecke, satz, text);
        gekuerzt
    }
}

/// Zeigt den ganzen Wortlaut beim Überfahren, wenn er gekürzt ist, sonst den Hinweis.
pub(crate) fn mit_hinweis(
    antwort: Response,
    gekuerzt: bool,
    text: &str,
    hinweis: Option<&str>,
) -> Response {
    let zeigen = match (gekuerzt, hinweis) {
        (true, Some(hinweis)) => format!("{text}\n{hinweis}"),
        (true, None) => text.to_owned(),
        (false, Some(hinweis)) => hinweis.to_owned(),
        (false, None) => return antwort,
    };
    antwort.on_hover_text(zeigen)
}

/// Etwas zum Drücken: Fläche, Kennung, Tastatur.
fn taster(ui: &Ui, teil: &str, lage: Rect, sinn: Sense, info: WidgetInfo) -> Response {
    taster_mit(ui, id(teil), teil, lage, sinn, info)
}

/// Wie [`taster`], wenn dieselbe Kennung im Fenster zweimal vorkommt.
pub(crate) fn taster_mit(
    ui: &Ui,
    id: Id,
    teil: &str,
    lage: Rect,
    sinn: Sense,
    info: WidgetInfo,
) -> Response {
    let antwort = ui.interact(lage, id, sinn);
    let name = info.label.clone().unwrap_or_default();
    antwort.widget_info(|| info.clone());
    kennung(ui.ctx(), &antwort, teil, &name);
    if antwort.gained_focus() {
        antwort.scroll_to_me(None);
    }
    antwort
}

pub(crate) fn id(teil: &str) -> Id {
    Id::unique(("teil", teil))
}

/// Ring um das Bauteil, das mit der Tastatur gewählt ist.
pub(crate) fn fokusring(ui: &Ui, lage: Rect, ecken: f32, abstand: f32) {
    let ring = Stroke::new(2.0, Aussehen::von(ui.ctx()).farben.akz);
    let ecken = if ecken > 0.0 { ecken + abstand } else { 0.0 };
    let maler = ui.painter();
    maler.rect_stroke(lage.expand(abstand), rund(ecken), ring, StrokeKind::Outside);
}

/// Bewegt Ecken und Größe beim Drücken und zeichnet den Inhalt entsprechend kleiner.
fn mit_druck(ui: &Ui, antwort: &Response, lage: Rect, faktor: f32, inhalt: impl FnOnce(&Ui)) {
    let faktor = bewegt(
        ui.ctx(),
        antwort.id.with("groesse"),
        faktor,
        Uebergang::Druecken,
    );
    vergroessert(ui, lage.center(), faktor, inhalt);
}

/// Zeichnet um den Faktor größer oder kleiner, von `anker` aus. Eingaben bleiben, wo sie sind.
pub(crate) fn vergroessert<U: Borrow<Ui>, R>(
    ui: U,
    anker: Pos2,
    faktor: f32,
    inhalt: impl FnOnce(U) -> R,
) -> R {
    if (faktor - 1.0).abs() < 1e-4 {
        return inhalt(ui);
    }
    let form = TSTransform::from_translation(anker.to_vec2())
        * TSTransform::from_scaling(faktor)
        * TSTransform::from_translation(-anker.to_vec2());
    let (ctx, ebene) = (ui.borrow().ctx().clone(), ui.borrow().layer_id());
    let beginn = ctx.graphics(|g| g.get(ebene).map_or(ShapeIdx(0), PaintList::next_idx));
    let ab = kennung::stelle(&ctx);
    let ergebnis = inhalt(ui);
    ctx.graphics_mut(|g| {
        let liste = g.entry(ebene);
        liste.transform_range(beginn, liste.next_idx(), form);
    });
    kennung::verwandeln(&ctx, ab, form);
    ergebnis
}

/// Farbe, die beim Überfahren weich wechselt.
pub(crate) fn gefaerbt(ctx: &Context, id: Id, farbe: Color32) -> Color32 {
    bewegt(ctx, id.with("farbe"), farbe, Uebergang::Faerben)
}

/// Ecken, die beim Drücken und Wählen runder werden.
pub(crate) fn gerundet(ctx: &Context, id: Id, ecken: f32) -> f32 {
    bewegt(ctx, id.with("ecken"), ecken, Uebergang::Druecken)
}

/// Maler für Schrift und Symbole auf einer gefüllten Fläche.
///
/// Gesperrte Knöpfe sollen im Ganzen durchscheinen. egui macht jede Form einzeln durchscheinend,
/// Schrift auf kräftigen Farben wäre dadurch zu blass. Das gleicht die höhere Deckkraft aus.
fn maler_auf(ui: &Ui, flaeche: Color32, schrift: Color32, farben: &Farben) -> Painter {
    let mut maler = ui.painter().clone();
    if !ui.is_enabled() && flaeche.a() == 255 {
        let hell = |f: Color32| f32::from(f.r()) + f32::from(f.g()) + f32::from(f.b());
        let grund = hell(farben.flaeche);
        let unter = hell(flaeche) * GESPERRT + grund * (1.0 - GESPERRT);
        let soll = GESPERRT * (hell(schrift) - hell(flaeche)).abs();
        let ist = (hell(schrift) - unter).abs().max(1.0);
        maler.set_opacity((soll / ist).clamp(GESPERRT, 1.0));
    }
    maler
}
