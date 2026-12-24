//! Felder zum Tippen: Text, mehrere Zeilen, Zahlen.

use std::sync::Arc;

use egui::{
    Align, Align2, Color32, Frame, Galley, Id, Margin, Rect, Response, ScrollArea, TextBuffer,
    TextEdit, Ui, UiBuilder, Widget, WidgetInfo,
    text::{CCursor, CCursorRange, LayoutJob, TextWrapping},
    vec2,
};

use super::{Schrift, Stand, Untergrund, fokusring, id, knopf::kleiner_knopf, mit_hinweis};
use crate::{
    Aussehen,
    farben::{Tiefe, flaeche, rund},
    kennung::{Merkmal, kennung, melden},
    schrift::{GRUND, Schnitt},
    symbole::Symbol,
};

/// Höhe der Beschriftung über einem Feld
const ZEILE: f32 = 20.3;

/// Was ein Feld zum Tippen ausmacht. Fläche und Rahmen zeichnet das Bauteil darum.
pub(super) struct Eingabe<'a> {
    pub teil: &'a str,
    pub name: &'a str,
    pub lage: Rect,
    pub innen: f32,
    pub schrift: (f32, Schnitt),
    pub farbe: Color32,
    pub waagerecht: Align,
    pub hoechstens: usize,
    pub leer: &'a str,
}

impl Eingabe<'_> {
    fn schrift(&self) -> Schrift {
        Schrift::neu(self.schrift.0, self.schrift.1, self.farbe)
    }

    /// Eine Zeile. Ist sie zu lang und wird gerade nicht getippt, endet sie mit „…“.
    pub fn zeige(&self, ui: &mut Ui, text: &mut dyn TextBuffer) -> Response {
        let schrift = self.schrift();
        let feld = id(self.teil);
        let tippt = ui.memory(|m| m.has_focus(feld));
        let platz = self.lage.width() - 2.0 * self.innen;
        let gekuerzt = !tippt && schrift.breite(ui, text.as_str()) > platz + 0.5;
        let waagerecht = self.waagerecht;
        let mut setzen = move |ui: &Ui, text: &dyn TextBuffer, _: f32| -> Arc<Galley> {
            let mut satz = LayoutJob::single_section(text.as_str().to_owned(), schrift.format());
            satz.break_on_newline = false;
            satz.halign = waagerecht;
            if gekuerzt {
                satz.wrap = TextWrapping::truncate_at_width(platz);
            } else {
                satz.wrap = TextWrapping::no_max_width();
                satz.keep_trailing_whitespace = true;
            }
            ui.fonts_mut(|f| f.layout_job(satz))
        };
        let vorher = text.as_str().to_owned();
        let farben = Aussehen::von(ui.ctx()).farben;
        let feld = TextEdit::singleline(text)
            .id(feld)
            .frame(Frame::NONE.inner_margin(Margin::symmetric(self.innen as i8, 0)))
            .align(Align2([waagerecht, Align::Center]))
            .min_size(self.lage.size())
            .desired_width(self.lage.width())
            .char_limit(self.hoechstens)
            .hint_text(leertext(self.leer, schrift, farben.leise))
            .layouter(&mut setzen);
        // Eigener Bereich, damit ein Feld, das über den Rand ragt, die Umgebung nicht breiter macht
        let satz = schrift.zeile(ui, &vorher, f32::INFINITY);
        let oben = self.lage.center().y - satz.size().y / 2.0;
        let lage = self
            .lage
            .translate(vec2(0.0, schrift.versatz(ui, oben, &satz)));
        let mut kind = ui.new_child(UiBuilder::new().max_rect(lage).id_salt(self.teil));
        let antwort = kind.put(lage, feld);
        self.beschriften(ui, &antwort);
        mit_hinweis(antwort, gekuerzt, &vorher, None)
    }

    fn beschriften(&self, ui: &Ui, antwort: &Response) {
        if !self.name.is_empty() {
            kennung(ui.ctx(), antwort, self.teil, self.name);
        }
        if antwort.gained_focus() {
            antwort.scroll_to_me(None);
        }
    }
}

fn leertext(text: &str, art: Schrift, farbe: Color32) -> egui::RichText {
    let schrift = crate::schrift::schrift(art.groesse, art.schnitt);
    egui::RichText::new(text).font(schrift).color(farbe)
}

/// Feld, in dem ein Wert als Text steht. Beim Hineingehen ist alles markiert, übernommen wird beim
/// Verlassen, auch mit Enter oder Esc. Gibt den getippten Text zurück.
pub(super) fn werteingabe(
    ui: &mut Ui,
    eingabe: &Eingabe<'_>,
    wert: &str,
) -> (Response, Option<String>) {
    let feld = id(eingabe.teil);
    let merker = feld.with("getippt");
    let mut text = ui
        .data(|daten| daten.get_temp::<String>(merker))
        .unwrap_or_else(|| wert.to_owned());
    let antwort = eingabe.zeige(ui, &mut text);
    if antwort.gained_focus() {
        alles_markieren(ui, feld, &text);
    }
    if antwort.has_focus() {
        ui.data_mut(|daten| daten.insert_temp(merker, text));
        return (antwort, None);
    }
    ui.data_mut(|daten| daten.remove::<String>(merker));
    let getippt = (antwort.lost_focus() && text != wert).then_some(text);
    (antwort, getippt)
}

/// Beim Hineingehen, damit Tippen den alten Wert ersetzt.
pub(crate) fn alles_markieren(ui: &Ui, feld: Id, text: &str) {
    let mut stand = TextEdit::load_state(ui.ctx(), feld).unwrap_or_default();
    let ende = CCursor::new(text.chars().count());
    stand
        .cursor
        .set_char_range(Some(CCursorRange::two(CCursor::new(0), ende)));
    TextEdit::store_state(ui.ctx(), feld, stand);
}

/// Die Zahl am Anfang eines Textes, mit Komma oder Punkt und jedem Minuszeichen.
pub(super) fn zahl_lesen(text: &str) -> Option<f32> {
    let text = text.trim().replace(',', ".").replace(['−', '–'], "-");
    let ende = text
        .char_indices()
        .find(|(i, c)| !(c.is_ascii_digit() || *c == '.' || *i == 0 && "+-".contains(*c)))
        .map_or(text.len(), |(i, _)| i);
    text[..ende].parse().ok().filter(|z: &f32| z.is_finite())
}

/// Feld für Text, eine Zeile oder mehrere, mit oder ohne Beschriftung darüber.
pub struct Textfeld<'a> {
    teil: &'a str,
    name: &'a str,
    text: &'a mut String,
    beschriftung: bool,
    leer: &'a str,
    auf: Untergrund,
    hoehe: f32,
    innen: f32,
    waagerecht: Align,
    hoechstens: usize,
    mehrzeilig: bool,
}

impl<'a> Textfeld<'a> {
    /// `name` steht über dem Feld.
    pub fn neu(teil: &'a str, name: &'a str, text: &'a mut String) -> Self {
        Self {
            teil,
            name,
            text,
            beschriftung: true,
            leer: "",
            auf: Untergrund::Karte,
            hoehe: 42.0,
            innen: 12.0,
            waagerecht: Align::Min,
            hoechstens: usize::MAX,
            mehrzeilig: false,
        }
    }

    /// Mehrere Zeilen. Was nicht hineinpasst, lässt sich scrollen.
    pub fn mehrzeilig(teil: &'a str, name: &'a str, text: &'a mut String) -> Self {
        Self {
            beschriftung: false,
            auf: Untergrund::Feld,
            hoehe: 108.0,
            mehrzeilig: true,
            ..Self::neu(teil, name, text)
        }
    }

    /// Der Name wird nur vorgelesen.
    pub fn ohne_beschriftung(mut self) -> Self {
        self.beschriftung = false;
        self
    }

    /// Steht blass im Feld, solange es leer ist.
    pub fn leer(mut self, leer: &'a str) -> Self {
        self.leer = leer;
        self
    }

    pub fn auf(mut self, auf: Untergrund) -> Self {
        self.auf = auf;
        self
    }

    pub fn hoehe(mut self, hoehe: f32) -> Self {
        self.hoehe = hoehe;
        self
    }

    pub fn innen(mut self, innen: f32) -> Self {
        self.innen = innen;
        self
    }

    pub fn mittig(mut self) -> Self {
        self.waagerecht = Align::Center;
        self
    }

    /// Höchste Zahl an Zeichen.
    pub fn hoechstens(mut self, zeichen: usize) -> Self {
        self.hoechstens = zeichen;
        self
    }

    fn mehrere_zeilen(&mut self, ui: &mut Ui, lage: Rect, schrift: Schrift) -> Response {
        let blass = Aussehen::von(ui.ctx()).farben.leise;
        let mut setzen = |ui: &Ui, text: &dyn TextBuffer, breite: f32| -> Arc<Galley> {
            let format = schrift.zeile_hoch(1.5).format();
            let mut satz = LayoutJob::single_section(text.as_str().to_owned(), format);
            satz.wrap.max_width = breite;
            satz.keep_trailing_whitespace = true;
            ui.fonts_mut(|f| f.layout_job(satz))
        };
        let innen = lage.shrink2(vec2(0.0, 1.0));
        let rahmen = Frame::NONE.inner_margin(Margin::symmetric(self.innen as i8, 9));
        let mut kind = ui.new_child(UiBuilder::new().max_rect(innen).id_salt(self.teil));
        kind.set_clip_rect(ui.clip_rect().intersect(innen));
        ScrollArea::vertical()
            .id_salt(self.teil)
            .auto_shrink(false)
            .show(&mut kind, |ui| {
                ui.add(
                    TextEdit::multiline(self.text)
                        .id(id(self.teil))
                        .frame(rahmen)
                        .desired_width(f32::INFINITY)
                        .min_size(innen.size())
                        .char_limit(self.hoechstens)
                        .hint_text(leertext(self.leer, schrift, blass))
                        .layouter(&mut setzen),
                )
            })
            .inner
    }
}

impl Widget for Textfeld<'_> {
    fn ui(mut self, ui: &mut Ui) -> Response {
        let farben = Aussehen::von(ui.ctx()).farben;
        let breite = ui.available_width();
        let mut kopf = 0.0;
        if self.beschriftung {
            let schrift = Schrift::neu(GRUND, Schnitt::Mittel, farben.text);
            let satz = schrift.zeile(ui, self.name, breite);
            kopf = ZEILE + 5.0;
            let ecke = ui.cursor().min;
            schrift.setzen(ui, ui.painter(), ecke, satz, self.name);
        }
        let (_, ganz) = ui.allocate_space(vec2(breite, kopf + self.hoehe));
        let mut lage = ganz;
        lage.min.y += kopf;

        let grund = match self.auf {
            Untergrund::Karte => farben.hoch,
            Untergrund::Feld => farben.flaeche,
        };
        let tiefe = if self.auf == Untergrund::Karte && self.beschriftung {
            Tiefe::Vertieft
        } else {
            Tiefe::Flach
        };
        flaeche(ui.painter(), lage, 12.0, grund, tiefe, &farben);
        let schnitt = if self.beschriftung {
            Schnitt::Mittel
        } else {
            Schnitt::Normal
        };
        let schrift = Schrift::neu(GRUND, schnitt, farben.text);
        let eingabe = Eingabe {
            teil: self.teil,
            name: self.name,
            lage,
            innen: self.innen,
            schrift: (GRUND, schnitt),
            farbe: farben.text,
            waagerecht: self.waagerecht,
            hoechstens: self.hoechstens,
            leer: self.leer,
        };
        let antwort = if self.mehrzeilig {
            let antwort = self.mehrere_zeilen(ui, lage, schrift);
            eingabe.beschriften(ui, &antwort);
            antwort
        } else {
            eingabe.zeige(ui, self.text)
        };
        melden(ui.ctx(), || {
            let merkmal = Merkmal::neu("feld", lage).grund(grund).ecken(12.0);
            if self.text.is_empty() {
                merkmal
            } else {
                merkmal.text(self.text, GRUND, schnitt, farben.text)
            }
        });
        if Stand::von_feld(ui.ctx(), &antwort).tastatur {
            fokusring(ui, lage, 12.0, if self.mehrzeilig { 2.0 } else { 0.0 });
        }
        antwort
    }
}

/// Ganze Zahl mit Minus und Plus. Sie lässt sich auch tippen.
pub struct Zahlenfeld<'a> {
    teil: &'a str,
    name: &'a str,
    wert: &'a mut u32,
    bereich: std::ops::RangeInclusive<u32>,
}

impl<'a> Zahlenfeld<'a> {
    pub fn neu(
        teil: &'a str,
        name: &'a str,
        wert: &'a mut u32,
        bereich: std::ops::RangeInclusive<u32>,
    ) -> Self {
        Self {
            teil,
            name,
            wert,
            bereich,
        }
    }
}

impl Widget for Zahlenfeld<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let farben = Aussehen::von(ui.ctx()).farben;
        let (_, lage) = ui.allocate_space(vec2(40.0 + 6.0 + 64.0 + 6.0 + 40.0, 40.0));
        let knopf = vec2(40.0, 40.0);
        let feld = Rect::from_center_size(lage.center(), vec2(64.0, 40.0));
        let vorher = *self.wert;
        let (von, bis) = (*self.bereich.start(), *self.bereich.end());

        let weniger = kleiner_knopf(
            ui,
            &format!("{}:-1", self.teil),
            "Eins weniger",
            Rect::from_min_size(lage.min, knopf),
            Symbol::Minus,
        );
        if weniger.clicked() {
            *self.wert = vorher.saturating_sub(1).clamp(von, bis);
        }

        ui.painter().rect_filled(feld, rund(12.0), farben.hoch);
        let kennung = format!("{}:wert", self.teil);
        let eingabe = Eingabe {
            teil: &kennung,
            name: self.name,
            lage: feld,
            innen: 4.0,
            schrift: (17.0, Schnitt::Halbfett),
            farbe: farben.text,
            waagerecht: Align::Center,
            hoechstens: 5,
            leer: "",
        };
        let gezeigt = self.wert.to_string();
        let (mut antwort, getippt) = werteingabe(ui, &eingabe, &gezeigt);
        if let Some(zahl) = getippt.as_deref().and_then(zahl_lesen) {
            *self.wert = (zahl.round().max(0.0) as u32).clamp(von, bis);
        }
        antwort.widget_info(|| {
            let mut info = WidgetInfo::drag_value(ui.is_enabled(), f64::from(*self.wert));
            info.label = Some(self.name.to_owned());
            info
        });
        melden(ui.ctx(), || {
            Merkmal::neu("feld", feld)
                .grund(farben.hoch)
                .ecken(12.0)
                .text(&gezeigt, 17.0, Schnitt::Halbfett, farben.text)
        });
        if Stand::von_feld(ui.ctx(), &antwort).tastatur {
            fokusring(ui, feld, 12.0, 0.0);
        }

        let mehr = kleiner_knopf(
            ui,
            &format!("{}:1", self.teil),
            "Eins mehr",
            Rect::from_min_size(lage.right_top() - vec2(40.0, 0.0), knopf),
            Symbol::Plus,
        );
        if mehr.clicked() {
            *self.wert = vorher.saturating_add(1).clamp(von, bis);
        }
        if *self.wert != vorher {
            antwort.mark_changed();
        }
        antwort
    }
}

#[cfg(test)]
mod tests {
    use super::zahl_lesen;

    #[test]
    fn zahlen_wie_man_sie_tippt() {
        for (text, zahl) in [
            ("12", Some(12.0)),
            (" 92 %", Some(92.0)),
            ("+7,5°", Some(7.5)),
            ("−3", Some(-3.0)),
            ("1.25×", Some(1.25)),
            ("3 MB", Some(3.0)),
            ("", None),
            ("viel", None),
            ("-", None),
            ("1,2,3", None),
        ] {
            assert_eq!(zahl_lesen(text), zahl, "{text}");
        }
    }
}
