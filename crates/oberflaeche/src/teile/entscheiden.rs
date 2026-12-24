//! Die beiden großen Knöpfe für Ja und Nein.

use egui::{Align, Align2, Rect, Response, Role, Sense, Ui, Vec2, Widget, WidgetInfo, pos2, vec2};
use kern::auswahl::Entscheidung;

use super::{
    Schrift, Stand, fokusring, gefaerbt, gerundet,
    knopf::{Tastengroesse, taste_in, tastenbreite},
    mit_hinweis, taster,
};
use crate::{
    Aussehen,
    bewegung::{Uebergang, bewegt},
    farben::{Tiefe, flaeche, mischen},
    kennung::{Merkmal, melden},
    schrift::Schnitt,
    symbole::{Symbol, kreuz, symbol},
};

const HOEHE: f32 = 54.0;
const SYMBOL: f32 = 26.0;
const LUFT: f32 = 9.0;

/// Knopf für Ja oder Nein: Herz oder Kreuz, der Name und die Taste außen.
pub struct Entscheidungsknopf<'a> {
    was: Entscheidung,
    breite: f32,
    taste: Option<&'a str>,
    gewaehlt: bool,
    gedrueckt: bool,
    ohne_namen: bool,
}

impl<'a> Entscheidungsknopf<'a> {
    pub fn neu(was: Entscheidung, breite: f32) -> Self {
        Self {
            was,
            breite,
            taste: None,
            gewaehlt: false,
            gedrueckt: false,
            ohne_namen: false,
        }
    }

    pub fn taste(mut self, taste: Option<&'a str>) -> Self {
        self.taste = taste;
        self
    }

    /// Das Foto ist gerade so weit gewischt, dass es hierauf hinausläuft.
    pub fn gewaehlt(mut self, gewaehlt: bool) -> Self {
        self.gewaehlt = gewaehlt;
        self
    }

    /// Sieht gedrückt aus, weil gerade seine Taste gedrückt wurde.
    pub fn gedrueckt(mut self, gedrueckt: bool) -> Self {
        self.gedrueckt = gedrueckt;
        self
    }

    /// Nur Symbol und Taste.
    pub fn ohne_namen(mut self, ohne: bool) -> Self {
        self.ohne_namen = ohne;
        self
    }
}

impl Widget for Entscheidungsknopf<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let Aussehen { farben, tasten, .. } = Aussehen::von(ui.ctx());
        let ja = self.was == Entscheidung::Ja;
        let (teil, name, hinweis) = if ja {
            ("ja", "Ja", "Behalten")
        } else {
            ("nein", "Nein", "Nicht behalten")
        };
        let (_, lage) = ui.allocate_space(vec2(self.breite, HOEHE));
        let info = WidgetInfo::labeled(Role::Button, ui.is_enabled(), name);
        let antwort = taster(ui, teil, lage, Sense::click(), info);
        let mut stand = Stand::von(ui.ctx(), &antwort);
        stand.gedrueckt |= self.gedrueckt;

        let (fuellung, vorn) = match (ja, stand.ueberfahren) {
            (true, false) => (farben.akz, farben.aufakz),
            (true, true) => (mischen(farben.akz, farben.text, 0.1), farben.aufakz),
            (false, false) => (farben.rw, farben.aufrw),
            (false, true) => (mischen(farben.rw, farben.rot, 0.18), farben.aufrw),
        };
        let ecken = if stand.gedrueckt { 20.0 } else { HOEHE / 2.0 };
        let ecken_jetzt = gerundet(ui.ctx(), antwort.id, ecken);
        let fuellung_jetzt = gefaerbt(ui.ctx(), antwort.id, fuellung);
        let maler = ui.painter();
        let tiefe = Tiefe::Kraeftig;
        flaeche(maler, lage, ecken_jetzt, fuellung_jetzt, tiefe, &farben);
        melden(ui.ctx(), || {
            Merkmal::neu(teil, lage).grund(fuellung).ecken(ecken)
        });

        // Von links: Taste, Kreuz, Nein oder Herz, Ja, Taste
        let schrift = Schrift::neu(15.0, Schnitt::Halbfett, vorn);
        let wort = if self.ohne_namen {
            0.0
        } else {
            LUFT + schrift.breite(ui, name)
        };
        let taste = self.taste.filter(|_| tasten);
        let taste = taste.map(|t| (t, LUFT + tastenbreite(ui, t, Tastengroesse::Normal)));
        // Eine selbst vergebene Taste kann zu lang sein
        let taste = taste.filter(|(_, b)| b + SYMBOL + wort + 2.0 * LUFT <= self.breite);
        let neben = taste.map_or(0.0, |(_, breite)| breite);
        let mitte = lage.center().y;
        let mut x = lage.center().x - (neben + SYMBOL + wort) / 2.0;
        if !ja {
            x += neben;
        }
        let voll = stand.ueberfahren || stand.gedrueckt || self.gewaehlt;
        let groesser = if stand.gedrueckt || self.gewaehlt {
            1.12
        } else {
            1.0
        };
        let id = antwort.id.with("symbol");
        let groesse = SYMBOL * bewegt(ui.ctx(), id, groesser, Uebergang::Symbol);
        let ort = pos2(x + SYMBOL / 2.0, mitte);
        if ja {
            symbol(maler, ort, groesse, Symbol::Herz, voll, 0.0, vorn);
        } else {
            kreuz(maler, ort, groesse, voll, vorn);
        }
        melden(ui.ctx(), || {
            let platz = Rect::from_center_size(ort, Vec2::splat(groesse));
            Merkmal::neu("symbol", platz)
        });
        if !self.ohne_namen {
            let ecke = pos2(x + SYMBOL + LUFT, lage.top());
            let kasten = Rect::from_min_size(ecke, vec2(wort - LUFT, HOEHE));
            schrift.schreiben(ui, maler, kasten, Align::Min, name);
        }
        if let Some((taste, breite)) = taste {
            let x = if ja {
                x + SYMBOL + wort + LUFT
            } else {
                x - breite
            };
            let ort = pos2(x, mitte);
            let groesse = Tastengroesse::Normal;
            taste_in(ui, maler, ort, Align2::LEFT_CENTER, taste, groesse, vorn);
        }
        if stand.tastatur {
            fokusring(ui, lage, ecken, 2.0);
        }
        mit_hinweis(antwort, false, name, Some(hinweis))
    }
}
