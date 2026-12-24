//! Regler mit Strichgriff und eintippbarem Wert.

use std::ops::RangeInclusive;

use egui::{
    Align, Context, CursorIcon, EventFilter, Id, Key, Rect, Response, Role, Sense, Ui, Widget,
    WidgetInfo, accesskit::Action, pos2, vec2,
};

use kern::auswahl::FotoId;

use super::{
    Schrift, Stand,
    feld::{Eingabe, werteingabe, zahl_lesen},
    fokusring, taster,
};
use crate::{
    Aussehen,
    bewegung::{Uebergang, bewegt},
    farben::{Farben, Tiefe, durchsichtig, flaeche, rund},
    kennung::{Merkmal, melden},
    schrift::{GRUND, Schnitt},
};

/// Was hinter dem Wert steht.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Einheit {
    /// mit Vorzeichen, zum Beispiel „+20“
    #[default]
    Ohne,
    Prozent,
    Punkte,
    /// Vergrößerung, eine Stelle nach dem Komma
    Mal,
    Megabyte,
    Grad,
}

impl Einheit {
    /// Schreibt einen Wert wie im Prototyp.
    pub fn schreiben(self, wert: f32) -> String {
        let eine_stelle = |wert: f32| format!("{wert:.1}").replace('.', ",");
        let glatt = |wert: f32| {
            let text = format!("{}", (wert * 1000.0).round() / 1000.0).replace('.', ",");
            if text == "-0" { "0".to_owned() } else { text }
        };
        let plus = if wert > 0.0 { "+" } else { "" };
        match self {
            Self::Ohne => format!("{plus}{}", glatt(wert)),
            Self::Prozent => format!("{} %", glatt(wert)),
            Self::Punkte => format!("{} px", glatt(wert)),
            Self::Mal => format!("{}×", eine_stelle(wert)),
            Self::Megabyte => format!("{} MB", eine_stelle(wert)),
            Self::Grad if wert.fract() == 0.0 => format!("{plus}{}°", glatt(wert)),
            Self::Grad => format!("{plus}{}°", eine_stelle(wert)),
        }
    }
}

/// Wo der Regler steht. Davon hängen Höhe und Anordnung ab.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reglerart {
    /// in Karten
    #[default]
    Karte,
    /// in Zuschnitt und Anpassen
    Leiste,
    /// in den schmalen Spalten bei Text
    Schmal,
    /// in den Einstellungen: Wert neben dem Balken, der Name steht links in der Zeile
    Zeile,
}

struct Masse {
    kopf: f32,
    abstand: f32,
    bahn: f32,
    /// Rand über und unter dem Balken
    balken: f32,
    /// Rand über und unter dem Griff
    griff: f32,
    /// Rand über und unter den Teilstrichen
    teilung: f32,
    wert: f32,
}

impl Reglerart {
    const fn masse(self) -> Masse {
        match self {
            Self::Karte | Self::Zeile => Masse {
                kopf: 24.3,
                abstand: 2.0,
                bahn: 28.0,
                balken: 8.0,
                griff: 4.0,
                teilung: 8.0,
                wert: 62.0,
            },
            Self::Leiste => Masse {
                kopf: 20.0,
                abstand: 0.0,
                bahn: 24.0,
                balken: 7.0,
                griff: 3.0,
                teilung: 7.0,
                wert: 58.0,
            },
            Self::Schmal => Masse {
                kopf: 20.0,
                abstand: 0.0,
                bahn: 16.0,
                balken: 4.0,
                griff: 0.0,
                teilung: 7.0,
                wert: 58.0,
            },
        }
    }
}

const GRIFF: f32 = 3.0;

/// Regler. Ziehen, Pfeiltasten und Eintippen ändern den Wert, Doppelklick setzt ihn zurück.
/// Bereiche mit Minuswerten füllen ab 0 und rasten dort beim Ziehen ein.
pub struct Regler<'a> {
    teil: &'a str,
    text: &'a str,
    wert: &'a mut f32,
    bereich: RangeInclusive<f32>,
    schritt: f32,
    einheit: Einheit,
    ausgang: f32,
    einrasten: f32,
    art: Reglerart,
}

fn gewaehlt() -> Id {
    Id::unique("regler::gewaehlt")
}

/// Vor dem Zeichnen: Kommt ein anderes Foto, ist kein Regler mehr gewählt. Sonst verstellte ein
/// Pfeil dort das Licht, statt Ja oder Nein zu heißen.
pub(crate) fn beim_foto_loslassen(ctx: &Context, foto: Option<&FotoId>) {
    let merker = Id::unique("regler::foto");
    let vorher: Option<Option<FotoId>> = ctx.data(|d| d.get_temp(merker));
    if vorher.as_ref().is_some_and(|v| v.as_ref() == foto) {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(merker, foto.cloned()));
    if let Some(regler) = ctx.data(|d| d.get_temp::<Id>(gewaehlt())) {
        ctx.memory_mut(|m| m.surrender_focus(regler));
    }
}

impl<'a> Regler<'a> {
    pub fn neu(
        teil: &'a str,
        text: &'a str,
        wert: &'a mut f32,
        bereich: RangeInclusive<f32>,
    ) -> Self {
        let (von, bis) = (*bereich.start(), *bereich.end());
        Self {
            teil,
            text,
            wert,
            schritt: 1.0,
            einheit: Einheit::Ohne,
            ausgang: 0.0_f32.clamp(von, bis),
            einrasten: if von < 0.0 { (bis - von) / 60.0 } else { 0.0 },
            art: Reglerart::Karte,
            bereich,
        }
    }

    pub fn schritt(mut self, schritt: f32) -> Self {
        self.schritt = schritt;
        self
    }

    pub fn einheit(mut self, einheit: Einheit) -> Self {
        self.einheit = einheit;
        self
    }

    /// Wert nach einem Doppelklick.
    pub fn ausgang(mut self, ausgang: f32) -> Self {
        self.ausgang = ausgang;
        self
    }

    /// So nah an 0 rastet er ein. Vorgabe ist ein Sechzigstel des Bereichs.
    pub fn einrasten(mut self, abstand: f32) -> Self {
        self.einrasten = abstand;
        self
    }

    pub fn art(mut self, art: Reglerart) -> Self {
        self.art = art;
        self
    }

    fn passend(&self, wert: f32) -> f32 {
        let (von, bis) = (*self.bereich.start(), *self.bereich.end());
        let schritte = ((wert - von) / self.schritt).round();
        let wert = (von + schritte * self.schritt).clamp(von, bis);
        // Schritte von 0,1 ergeben sonst 0,30000001
        (wert * 1000.0).round() / 1000.0
    }

    fn anteil(&self, wert: f32) -> f32 {
        let (von, bis) = (*self.bereich.start(), *self.bereich.end());
        ((wert - von) / (bis - von)).clamp(0.0, 1.0)
    }

    /// Ziehen, Doppelklick, Tasten und Vorleseprogramme.
    fn bedienen(&mut self, ui: &Ui, antwort: &Response, bahn: Rect) {
        let (von, bis) = (*self.bereich.start(), *self.bereich.end());
        if antwort.is_pointer_button_down_on()
            && let Some(ort) = antwort.interact_pointer_pos()
        {
            let weg = (ort.x - bahn.left() - GRIFF / 2.0) / (bahn.width() - GRIFF);
            let roh = von + weg.clamp(0.0, 1.0) * (bis - von);
            *self.wert = if roh.abs() < self.einrasten {
                0.0
            } else {
                self.passend(roh)
            };
        }
        if antwort.double_clicked() {
            *self.wert = self.ausgang;
        }
        let mut schritte = 0.0;
        if antwort.has_focus() {
            let pfeile = EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                ..Default::default()
            };
            ui.memory_mut(|m| m.set_focus_lock_filter(antwort.id, pfeile));
            schritte += ui.input_mut(|i| {
                let mut zaehlen = |taste| i.count_and_consume_key(Default::default(), taste) as f32;
                let mehr = zaehlen(Key::ArrowRight) + zaehlen(Key::ArrowUp);
                let weniger = zaehlen(Key::ArrowLeft) + zaehlen(Key::ArrowDown);
                let weit = zaehlen(Key::PageUp) - zaehlen(Key::PageDown);
                mehr - weniger + 10.0 * weit
            });
            for (taste, ende) in [(Key::Home, von), (Key::End, bis)] {
                if ui.input_mut(|i| i.consume_key(Default::default(), taste)) {
                    *self.wert = ende;
                }
            }
        }
        ui.input(|i| {
            schritte += i.num_accesskit_action_requests(antwort.id, Action::Increment) as f32;
            schritte -= i.num_accesskit_action_requests(antwort.id, Action::Decrement) as f32;
        });
        if schritte != 0.0 {
            *self.wert = self.passend(*self.wert + schritte * self.schritt);
        }
    }

    fn malen(&self, ui: &Ui, antwort: &Response, bahn: Rect, farben: &Farben) {
        let masse = self.art.masse();
        let im_feld = matches!(self.art, Reglerart::Leiste | Reglerart::Schmal);
        let stand = Stand::von(ui.ctx(), antwort);
        if antwort.is_pointer_button_down_on() {
            if im_feld {
                // In der Leiste unter dem Foto heißen → und ← danach wieder Ja und Nein
                antwort.surrender_focus();
            } else {
                // Danach lässt er sich mit den Pfeiltasten genauer stellen
                antwort.request_focus();
            }
        }
        if antwort.has_focus() {
            ui.data_mut(|d| d.insert_temp(gewaehlt(), antwort.id));
        }
        let ring = stand.tastatur;
        let maler = ui.painter();

        let balken = bahn.shrink2(vec2(0.0, masse.balken));
        let grund = if im_feld { farben.druck } else { farben.hoch };
        flaeche(maler, balken, 6.0, grund, Tiefe::Vertieft, farben);
        melden(ui.ctx(), || {
            Merkmal::neu("form", balken).grund(grund).ecken(6.0)
        });
        let (jetzt, null) = (
            self.anteil(*self.wert),
            if *self.bereich.start() < 0.0 {
                self.anteil(0.0)
            } else {
                0.0
            },
        );
        let bei = |anteil: f32| balken.left() + anteil * balken.width();
        let voll = Rect::from_x_y_ranges(
            bei(jetzt.min(null))..=bei(jetzt.max(null)),
            balken.y_range(),
        );
        // Der Balken gibt die Ecken vor, die Füllung ist gerade abgeschnitten
        maler
            .with_clip_rect(maler.clip_rect().intersect(voll))
            .rect_filled(balken, rund(6.0), farben.akz);

        let teilung = if stand.gedrueckt || ring { 1.0 } else { 0.0 };
        let sichtbar = bewegt(
            ui.ctx(),
            antwort.id.with("teilung"),
            teilung,
            Uebergang::AufklappenAuf,
        )
        .clamp(0.0, 1.0);
        if sichtbar > 0.0 {
            let feld = bahn.shrink2(vec2(1.0, masse.teilung));
            let farbe = durchsichtig(farben.text, 0.55 * 0.6 * sichtbar);
            let hoehe = feld.height() * (0.2 + 0.8 * sichtbar);
            for i in 0..=20 {
                let x = feld.left() + (feld.width() - 1.0) * i as f32 / 20.0;
                let ort = pos2(x, feld.center().y - hoehe / 2.0);
                maler.rect_filled(Rect::from_min_size(ort, vec2(1.0, hoehe)), 0.0, farbe);
            }
        }

        let rand = if stand.gedrueckt { 1.0 } else { masse.griff };
        let rand_jetzt = bewegt(
            ui.ctx(),
            antwort.id.with("griff"),
            rand.min(masse.griff),
            Uebergang::NaechstesFoto,
        );
        let griff = Rect::from_min_size(
            pos2(
                bahn.left() + jetzt * (bahn.width() - GRIFF),
                bahn.top() + rand_jetzt,
            ),
            vec2(GRIFF, bahn.height() - 2.0 * rand_jetzt),
        );
        let hof = if im_feld { farben.hoch } else { farben.flaeche };
        maler.rect_filled(griff.expand(2.0), rund(4.0), hof);
        maler.rect_filled(griff, rund(2.0), farben.text);
        melden(ui.ctx(), || {
            Merkmal::neu("strichgriff", griff)
                .grund(farben.text)
                .ecken(2.0)
        });
        if ring {
            fokusring(ui, griff, 2.0, 4.0);
        }
    }

    fn wertfeld(&mut self, ui: &mut Ui, lage: Rect, farben: &Farben) -> Response {
        let kennung = format!("{}:wert", self.teil);
        let name = format!("{} eintippen", self.text);
        let feld = super::id(&kennung);
        let tippt = ui.memory(|m| m.has_focus(feld));
        let ueber = ui.is_enabled() && ui.rect_contains_pointer(lage);
        if tippt || ueber {
            ui.painter().rect_filled(lage, rund(7.0), farben.hoch);
        }
        let farbe = if tippt { farben.text } else { farben.leise };
        let gezeigt = self.einheit.schreiben(*self.wert);
        let eingabe = Eingabe {
            teil: &kennung,
            name: &name,
            lage,
            innen: 6.0,
            schrift: (GRUND, Schnitt::Mittel),
            farbe,
            waagerecht: Align::Max,
            hoechstens: 12,
            leer: "",
        };
        let (antwort, getippt) = werteingabe(ui, &eingabe, &gezeigt);
        if let Some(zahl) = getippt.as_deref().and_then(zahl_lesen) {
            *self.wert = self.passend(zahl);
        }
        melden(ui.ctx(), || {
            Merkmal::neu("feld", lage).ecken(7.0).text(
                &gezeigt,
                GRUND,
                Schnitt::Mittel,
                farben.leise,
            )
        });
        if antwort.has_focus() {
            fokusring(ui, lage, 7.0, 0.0);
        }
        antwort
    }
}

impl Widget for Regler<'_> {
    fn ui(mut self, ui: &mut Ui) -> Response {
        let farben = Aussehen::von(ui.ctx()).farben;
        let masse = self.art.masse();
        let breite = ui.available_width();
        let vorher = *self.wert;
        let zeile = self.art == Reglerart::Zeile;
        let hoehe = if zeile {
            masse.bahn
        } else {
            masse.kopf + masse.abstand + masse.bahn
        };
        let (_, lage) = ui.allocate_space(vec2(breite, hoehe));

        // Der Wert ragt um seinen Innenabstand hinaus, damit die Zahl am Rand steht
        let kopf = if zeile { masse.bahn } else { masse.kopf };
        let wert = Rect::from_min_size(
            pos2(lage.right() + 6.0 - masse.wert, lage.top()),
            vec2(masse.wert, kopf),
        );
        if !zeile {
            let kasten =
                Rect::from_min_max(lage.min, pos2(wert.left() - 8.0, lage.top() + masse.kopf));
            let gekuerzt = Schrift::neu(GRUND, Schnitt::Mittel, farben.text).schreiben(
                ui,
                ui.painter(),
                kasten,
                Align::Min,
                self.text,
            );
            if gekuerzt {
                let name = super::id(self.teil).with("name");
                ui.interact(kasten, name, Sense::hover())
                    .on_hover_text(self.text);
            }
        }
        let mut bahn = lage;
        if zeile {
            bahn.max.x = wert.left() - 8.0;
        } else {
            bahn.min.y += masse.kopf + masse.abstand;
        }

        let mut info = WidgetInfo::slider(ui.is_enabled(), f64::from(vorher), self.text);
        info.role = Role::Slider;
        let mut antwort = taster(ui, self.teil, bahn, Sense::click_and_drag(), info);
        self.bedienen(ui, &antwort, bahn);
        self.wertfeld(ui, wert, &farben);
        ui.ctx().accesskit_node_builder(antwort.id, |knoten| {
            knoten.set_min_numeric_value(f64::from(*self.bereich.start()));
            knoten.set_max_numeric_value(f64::from(*self.bereich.end()));
            knoten.set_numeric_value_step(f64::from(self.schritt));
            knoten.set_value(self.einheit.schreiben(*self.wert));
            knoten.add_action(Action::Increment);
            knoten.add_action(Action::Decrement);
        });
        self.malen(ui, &antwort, bahn, &farben);
        if *self.wert != vorher {
            antwort.mark_changed();
        }
        antwort.on_hover_cursor(CursorIcon::ResizeHorizontal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn werte_wie_im_prototyp() {
        for (einheit, wert, text) in [
            (Einheit::Ohne, 20.0, "+20"),
            (Einheit::Ohne, 0.0, "0"),
            (Einheit::Ohne, -0.0, "0"),
            (Einheit::Ohne, -7.0, "-7"),
            (Einheit::Prozent, 92.0, "92 %"),
            (Einheit::Punkte, 14.0, "14 px"),
            (Einheit::Mal, 1.0, "1,0×"),
            (Einheit::Megabyte, 2.5, "2,5 MB"),
            (Einheit::Grad, 1.3, "+1,3°"),
            (Einheit::Grad, -2.0, "-2°"),
        ] {
            assert_eq!(einheit.schreiben(wert), text);
        }
    }

    #[test]
    fn schritte_bleiben_glatt() {
        let mut wert = 0.0;
        let regler = Regler::neu("fein", "Begradigen", &mut wert, -45.0..=45.0).schritt(0.1);
        assert_eq!(regler.passend(0.32), 0.3);
        assert_eq!(regler.passend(99.0), 45.0);
        assert_eq!(regler.passend(-99.0), -45.0);
        let mut wert = 100.0;
        let regler = Regler::neu("tg", "Größe", &mut wert, 50.0..=300.0).schritt(5.0);
        assert_eq!(regler.passend(102.4), 100.0);
        assert_eq!(regler.passend(102.6), 105.0);
    }
}
