//! Umschaltung mit gleitender Fläche und Schalter.

use egui::{Align, Color32, Rect, Response, Role, Sense, Ui, Vec2, Widget, WidgetInfo, pos2, vec2};

use super::{
    Bild, Schrift, Stand, Untergrund, fokusring, id, liste::zu_sehen, maler_auf, mit_hinweis,
    taster,
};
use crate::{
    Aussehen,
    bewegung::{Uebergang, bewegt},
    farben::{Tiefe, auflegen, durchsichtig, flaeche, rund, schatten},
    kennung::{Merkmal, melden},
    schrift::{GRUND, Schnitt},
    symbole::Symbol,
};

/// Eine Möglichkeit in einer [`Umschaltung`].
#[derive(Clone, Copy, Debug)]
pub struct Teil<'a> {
    /// Hängt an der Kennung: `wert` „Quer“ in „filter“ ergibt `filter:Quer`.
    wert: &'a str,
    text: &'a str,
    name: &'a str,
    bild: Option<Bild>,
    rechts_frei: f32,
}

impl<'a> Teil<'a> {
    pub fn text(text: &'a str) -> Self {
        Self {
            wert: text,
            text,
            name: text,
            bild: None,
            rechts_frei: 0.0,
        }
    }

    /// Nur ein Bild. Der Name steht im Hinweis.
    pub fn bild(wert: &'a str, name: &'a str, bild: Bild) -> Self {
        Self {
            wert,
            text: "",
            name,
            bild: Some(bild),
            rechts_frei: 0.0,
        }
    }

    pub fn symbol(wert: &'a str, name: &'a str, symbol: Symbol) -> Self {
        Self::bild(wert, name, Bild::Symbol(symbol))
    }

    /// Bild vor dem Text.
    pub fn mit_bild(self, bild: Bild) -> Self {
        Self {
            bild: Some(bild),
            ..self
        }
    }

    /// Kennung, wenn sie anders lautet als der Text.
    pub fn wert(self, wert: &'a str) -> Self {
        Self { wert, ..self }
    }

    /// Rückt den Inhalt nach links, damit rechts Platz für einen kleinen Pfeil bleibt.
    pub(crate) fn rechts_frei(self, breite: f32) -> Self {
        Self {
            rechts_frei: breite,
            ..self
        }
    }

    fn breite(&self, ui: &Ui, innen: f32, symbol: f32, schnitt: Schnitt) -> f32 {
        let bild = self.bild.map_or(0.0, |b| b.platz(symbol).x);
        let text = Schrift::neu(GRUND, schnitt, Color32::BLACK).breite(ui, self.text);
        let luft = if bild > 0.0 && text > 0.0 { LUFT } else { 0.0 };
        bild + luft + text + 2.0 * innen
    }
}

/// Zwischen Bild und Text
const LUFT: f32 = 7.0;
/// Rand um die gleitende Fläche
const RAND: f32 = 3.0;

/// Wahl aus wenigen Möglichkeiten nebeneinander. Die Fläche gleitet zur gewählten.
pub struct Umschaltung<'a> {
    teil: &'a str,
    teile: &'a [Teil<'a>],
    gewaehlt: usize,
    auf: Untergrund,
    breite: Option<f32>,
    hoehe: f32,
    innen: f32,
    symbol: f32,
    gleich: bool,
    gemeldet: Option<&'static str>,
    sonst: Schnitt,
}

impl<'a> Umschaltung<'a> {
    pub fn neu(teil: &'a str, teile: &'a [Teil<'a>], gewaehlt: usize) -> Self {
        let nur_bilder = teile.iter().all(|t| t.text.is_empty());
        Self {
            teil,
            teile,
            gewaehlt,
            auf: Untergrund::Karte,
            breite: None,
            hoehe: 40.0,
            innen: if nur_bilder { 9.0 } else { 10.0 },
            symbol: 18.0,
            gleich: false,
            gemeldet: None,
            sonst: Schnitt::Normal,
        }
    }

    /// Unter einer Beschriftung sind auch die nicht gewählten etwas kräftiger.
    pub fn beschriftet(mut self) -> Self {
        self.sonst = Schnitt::Mittel;
        self
    }

    pub fn auf(mut self, auf: Untergrund) -> Self {
        self.auf = auf;
        self
    }

    pub fn breite(mut self, breite: f32) -> Self {
        self.breite = Some(breite);
        self
    }

    pub fn hoehe(mut self, hoehe: f32) -> Self {
        self.hoehe = hoehe;
        self
    }

    /// Abstand vom Rand eines Teils zu seinem Inhalt.
    pub fn innen(mut self, innen: f32) -> Self {
        self.innen = innen;
        self
    }

    pub fn symbolgroesse(mut self, groesse: f32) -> Self {
        self.symbol = groesse;
        self
    }

    /// Alle Teile gleich breit, statt nach ihrem Inhalt.
    pub fn gleich_breit(mut self) -> Self {
        self.gleich = true;
        self
    }

    /// Wie die Leiste in der Vorlage heißt, wenn nicht nur „seg“.
    pub fn gemeldet_als(mut self, name: &'static str) -> Self {
        self.gemeldet = Some(name);
        self
    }

    fn schnitt(&self, i: usize) -> Schnitt {
        if i == self.gewaehlt {
            Schnitt::Halbfett
        } else {
            self.sonst
        }
    }

    fn breiten(&self, ui: &Ui) -> Vec<f32> {
        let teile = self.teile.iter().enumerate();
        teile
            .map(|(i, t)| t.breite(ui, self.innen, self.symbol, self.schnitt(i)))
            .collect()
    }

    /// So breit wird sie, wenn genug Platz ist.
    pub(crate) fn bedarf(&self, ui: &Ui) -> f32 {
        self.breiten(ui).iter().sum::<f32>() + 2.0 * RAND
    }

    /// Gibt die Stelle zurück, die gerade neu gewählt wurde.
    pub fn zeige(self, ui: &mut Ui) -> Option<usize> {
        let farben = Aussehen::von(ui.ctx()).farben;
        let schnitt = |i: usize| self.schnitt(i);
        let mut breiten = self.breiten(ui);
        let inhalt: f32 = breiten.iter().sum();
        let breite = self
            .breite
            .unwrap_or_else(|| (inhalt + 2.0 * RAND).min(ui.available_width()));
        let anzahl = breiten.len().max(1) as f32;
        let platz = breite - 2.0 * RAND;
        if self.gleich {
            breiten.fill(platz / anzahl);
        } else {
            let frei = platz - inhalt;
            for b in &mut breiten {
                // Reicht der Platz nicht, werden alle im selben Verhältnis schmaler
                *b = if frei >= 0.0 {
                    *b + frei / anzahl
                } else {
                    *b * platz / inhalt
                };
            }
        }

        let (_, lage) = ui.allocate_space(vec2(breite, self.hoehe));
        let maler = ui.painter().clone();
        let (gemeldet, deckend) = match self.auf {
            Untergrund::Karte => (farben.hoch, farben.hoch),
            Untergrund::Feld => {
                let hell = durchsichtig(farben.flaeche, 0.7);
                (hell, auflegen(farben.hoch, hell))
            }
        };
        flaeche(&maler, lage, 12.0, deckend, Tiefe::Vertieft, &farben);
        let nur_bilder = self.teile.iter().all(|t| t.text.is_empty());
        melden(ui.ctx(), || {
            let sonst = if nur_bilder { "seg ico" } else { "seg" };
            Merkmal::neu(self.gemeldet.unwrap_or(sonst), lage)
                .grund(gemeldet)
                .ecken(12.0)
        });

        let innen = lage.shrink(RAND);
        let mut x = innen.left();
        let lagen: Vec<Rect> = breiten
            .iter()
            .map(|b| {
                let teil = Rect::from_min_size(pos2(x, innen.top()), vec2(*b, innen.height()));
                x += b;
                teil
            })
            .collect();
        if let Some(ziel) = lagen.get(self.gewaehlt) {
            // Nur waagerecht und im Verhältnis zur Leiste, damit Scrollen nichts gleiten lässt
            let von = vec2(ziel.left() - lage.left(), ziel.width());
            let jetzt = bewegt(ui.ctx(), id(self.teil), von, Uebergang::Umschalten);
            let ort = pos2(lage.left() + jetzt.x, ziel.top());
            let gleitend = Rect::from_min_size(ort, vec2(jetzt.y, ziel.height()));
            let dunkel = Color32::from_black_alpha(0x30);
            schatten(&maler, gleitend, 9.0, [0.0, 1.0], 3.0, 0.0, dunkel);
            maler.rect_filled(gleitend, rund(9.0), farben.wahl);
            melden(ui.ctx(), || {
                Merkmal::neu("m", *ziel).grund(farben.wahl).ecken(9.0)
            });
        }

        let mut neu = None;
        for (i, (t, lage)) in self.teile.iter().zip(lagen).enumerate() {
            let kennung = format!("{}:{}", self.teil, t.wert);
            let an = i == self.gewaehlt;
            let info = WidgetInfo::selected(Role::Button, ui.is_enabled(), an, t.name);
            let antwort = taster(ui, &kennung, lage, Sense::click(), info);
            let stand = Stand::von(ui.ctx(), &antwort);
            let schrift = Schrift::neu(GRUND, schnitt(i), farben.text);
            let bild = t.bild.map_or(0.0, |b| b.platz(self.symbol).x);
            let luft = if bild > 0.0 && !t.text.is_empty() {
                LUFT
            } else {
                0.0
            };
            // Etwas über den Innenabstand hinaus darf der Text, bevor er gekürzt wird
            let platz = (lage.width() - bild - luft - self.innen.min(6.0)).max(0.0);
            let satz = schrift.zeile(ui, t.text, platz);
            let gekuerzt = satz.elided;
            let mut x = lage.center().x - (bild + luft + satz.size().x + t.rechts_frei) / 2.0;
            if let Some(b) = t.bild {
                let mitte = pos2(x + bild / 2.0, lage.center().y);
                b.zeichnen(ui, &maler, mitte, self.symbol, farben.text);
                x += bild + luft;
            }
            if !t.text.is_empty() {
                let ecke = pos2(x, lage.center().y - satz.size().y / 2.0);
                schrift.malen(ui, &maler, ecke, satz);
            }
            melden(ui.ctx(), || {
                let merkmal = Merkmal::neu(&kennung, lage).ecken(9.0);
                if t.text.is_empty() {
                    merkmal
                } else {
                    merkmal.text(t.text, GRUND, schnitt(i), farben.text)
                }
            });
            if stand.tastatur {
                fokusring(ui, lage, 9.0, 2.0);
            }
            if antwort.clicked() && !an {
                neu = Some(i);
            }
            let hinweis = t.text.is_empty().then_some(t.name);
            mit_hinweis(antwort, gekuerzt, t.text, hinweis);
        }
        neu
    }
}

/// Schalter mit Text davor.
pub struct Schalter<'a> {
    teil: &'a str,
    text: &'a str,
    an: &'a mut bool,
    nur: bool,
    symbol: Option<Symbol>,
    rollt: bool,
}

impl<'a> Schalter<'a> {
    pub fn neu(teil: &'a str, text: &'a str, an: &'a mut bool) -> Self {
        Self {
            teil,
            text,
            an,
            nur: false,
            symbol: None,
            rollt: false,
        }
    }

    /// Symbol vor dem Text.
    pub fn symbol(mut self, symbol: Symbol) -> Self {
        self.symbol = Some(symbol);
        self
    }

    /// Steht in einer Liste, die rollt. Ganz aus dem Blick wird er nicht gezeichnet, bleibt aber mit
    /// der Tastatur zu erreichen.
    pub(crate) fn rollt(mut self) -> Self {
        self.rollt = true;
        self
    }

    /// Ohne sichtbaren Text, wenn er schon daneben steht.
    pub fn ohne_text(mut self) -> Self {
        self.nur = true;
        self
    }
}

const BAHN: Vec2 = vec2(46.0, 28.0);

impl Widget for Schalter<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let farben = Aussehen::von(ui.ctx()).farben;
        let groesse = if self.nur {
            vec2(BAHN.x, 44.0)
        } else {
            vec2(ui.available_width(), 40.0)
        };
        let (_, lage) = ui.allocate_space(groesse);
        let info = WidgetInfo::selected(Role::Switch, ui.is_enabled(), *self.an, self.text);
        let mut antwort = taster(ui, self.teil, lage, Sense::click(), info);
        if antwort.clicked() {
            *self.an = !*self.an;
            antwort.mark_changed();
        }
        if self.rollt && !zu_sehen(ui, lage) {
            return antwort;
        }
        let an = *self.an;
        let stand = Stand::von(ui.ctx(), &antwort);
        let maler = ui.painter();
        melden(ui.ctx(), || Merkmal::neu(self.teil, lage));

        let bahn = Rect::from_min_size(
            pos2(lage.right() - BAHN.x, lage.center().y - BAHN.y / 2.0),
            BAHN,
        );
        let mut gekuerzt = false;
        if !self.nur {
            let mut kasten = Rect::from_min_max(lage.min, pos2(bahn.left() - 10.0, lage.bottom()));
            if let Some(symbol) = self.symbol {
                let mitte = pos2(lage.left() + 10.0, lage.center().y);
                Bild::Symbol(symbol).zeichnen(ui, maler, mitte, 20.0, farben.text);
                kasten.min.x += 30.0;
            }
            gekuerzt = Schrift::neu(GRUND, Schnitt::Mittel, farben.text).schreiben(
                ui,
                maler,
                kasten,
                Align::Min,
                self.text,
            );
        }
        let grund = if an { farben.akz } else { farben.druck };
        let jetzt = bewegt(ui.ctx(), antwort.id.with("bahn"), grund, Uebergang::Faerben);
        flaeche(maler, bahn, 14.0, jetzt, Tiefe::Vertieft, &farben);
        melden(ui.ctx(), || {
            Merkmal::neu("form", bahn).grund(grund).ecken(14.0)
        });
        let breite = |sonst: f32| if stand.gedrueckt { 26.0 } else { sonst };
        let knopf = if an {
            Rect::from_min_size(pos2(21.0, 3.0), vec2(breite(22.0), 22.0))
        } else {
            Rect::from_min_size(pos2(5.0, 5.0), vec2(breite(18.0), 18.0))
        };
        let knopf =
            bewegt(ui.ctx(), antwort.id, knopf, Uebergang::Druecken).translate(bahn.min.to_vec2());
        // Beim Drücken wächst er nach innen, nie über die Bahn hinaus
        let zu_weit = (knopf.right() - (bahn.right() - 3.0)).max(0.0);
        let knopf = knopf.translate(vec2(-zu_weit, 0.0));
        let ecken = knopf.height() / 2.0;
        let dunkel = Color32::from_black_alpha(0x44);
        if ui.is_enabled() {
            schatten(maler, knopf, ecken, [0.0, 1.0], 3.0, 0.0, dunkel);
        }
        let farbe = if an { farben.aufakz } else { farben.leise };
        maler_auf(ui, grund, farbe, &farben).rect_filled(knopf, rund(ecken), farbe);
        if stand.tastatur {
            fokusring(ui, lage, 0.0, 2.0);
        }
        mit_hinweis(antwort, gekuerzt, self.text, None)
    }
}
