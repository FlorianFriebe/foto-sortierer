//! Auswahlliste. Sie öffnet sich in einem [`Aufklappfeld`].

use egui::{
    Align, Color32, EventFilter, Key, Modifiers, Rect, Response, Role, Sense, Ui, WidgetInfo, pos2,
    vec2,
};

use super::{Bild, Schrift, Stand, fokusring, gefaerbt, mit_hinweis, taster};
use crate::{
    Aussehen,
    aufklapp::Aufklappfeld,
    farben::rund,
    kennung::{Merkmal, melden},
    schrift::{GRUND, Schnitt},
    symbole::Symbol,
};

/// Eine Zeile in einer [`Auswahlliste`].
#[derive(Clone, Copy, Debug)]
pub struct Eintrag<'a> {
    pub teil: &'a str,
    pub text: &'a str,
    /// Erklärung darunter
    pub erklaerung: Option<&'a str>,
}

/// Feld, das die gewählte Möglichkeit zeigt und beim Klick alle aufklappt.
pub struct Auswahlliste<'a> {
    teil: &'a str,
    name: &'a str,
    eintraege: &'a [Eintrag<'a>],
    gewaehlt: usize,
    breite: Option<f32>,
}

const HOEHE: f32 = 36.0;
/// Schriftgröße in den schmalen Spalten
const TEXT: f32 = 13.5;

impl<'a> Auswahlliste<'a> {
    pub fn neu(
        teil: &'a str,
        name: &'a str,
        eintraege: &'a [Eintrag<'a>],
        gewaehlt: usize,
    ) -> Self {
        Self {
            teil,
            name,
            eintraege,
            gewaehlt,
            breite: None,
        }
    }

    /// Breite der aufgeklappten Liste.
    pub fn listenbreite(mut self, breite: f32) -> Self {
        self.breite = Some(breite);
        self
    }

    /// Gibt die Stelle zurück, die gerade neu gewählt wurde.
    pub fn zeige(self, ui: &mut Ui) -> Option<usize> {
        let gezeigt = self.eintraege.get(self.gewaehlt).map_or("", |e| e.text);
        let antwort = feld(ui, self.teil, self.name, gezeigt);
        let breite = self.breite.unwrap_or_else(|| {
            if self.eintraege.iter().any(|e| e.erklaerung.is_some()) {
                290.0
            } else {
                210.0
            }
        });
        Aufklappfeld::neu(&antwort)
            .breite(breite)
            .innen(8.0)
            .abstand(2.0)
            .zeige(ui, |ui| self.liste(ui))
            .flatten()
    }

    fn liste(&self, ui: &mut Ui) -> Option<usize> {
        let antworten: Vec<Response> = self
            .eintraege
            .iter()
            .enumerate()
            .map(|(i, e)| zeile(ui, e, i == self.gewaehlt))
            .collect();
        // Beim Öffnen steht die Tastatur auf dem gewählten Eintrag
        let im_blick = antworten.iter().position(Response::has_focus);
        match im_blick {
            None => {
                if ui.is_enabled()
                    && let Some(a) = antworten.get(self.gewaehlt).or(antworten.first())
                {
                    a.request_focus();
                }
            }
            Some(i) => {
                let pfeile = EventFilter {
                    vertical_arrows: true,
                    ..Default::default()
                };
                ui.memory_mut(|m| m.set_focus_lock_filter(antworten[i].id, pfeile));
                let druecke = |taste| ui.input_mut(|e| e.consume_key(Modifiers::NONE, taste));
                let letzte = antworten.len() - 1;
                let neu = if druecke(Key::ArrowDown) {
                    (i + 1).min(letzte)
                } else if druecke(Key::ArrowUp) {
                    i.saturating_sub(1)
                } else if druecke(Key::Home) {
                    0
                } else if druecke(Key::End) {
                    letzte
                } else {
                    i
                };
                if neu != i {
                    antworten[neu].request_focus();
                }
            }
        }
        let geklickt = antworten.iter().position(Response::clicked);
        if geklickt.is_some() {
            ui.close();
        }
        geklickt.filter(|i| *i != self.gewaehlt)
    }
}

fn feld(ui: &mut Ui, teil: &str, name: &str, gezeigt: &str) -> Response {
    let farben = Aussehen::von(ui.ctx()).farben;
    let (_, lage) = ui.allocate_space(vec2(ui.available_width(), HOEHE));
    let mut info = WidgetInfo::labeled(Role::ComboBox, ui.is_enabled(), name);
    info.current_text_value = Some(gezeigt.to_owned());
    let antwort = taster(ui, teil, lage, Sense::click(), info);
    let stand = Stand::von(ui.ctx(), &antwort);
    let grund = if stand.ueberfahren {
        farben.druck
    } else {
        farben.flaeche
    };
    let maler = ui.painter();
    let jetzt = gefaerbt(ui.ctx(), antwort.id, grund);
    maler.rect_filled(lage, rund(12.0), jetzt);
    melden(ui.ctx(), || {
        Merkmal::neu(teil, lage).grund(grund).ecken(12.0)
    });
    let pfeil = pos2(lage.right() - 12.0 - 6.0, lage.center().y);
    let kasten = Rect::from_min_max(
        lage.left_top() + vec2(12.0, 0.0),
        pos2(pfeil.x - 6.0 - 6.0, lage.bottom()),
    );
    let gekuerzt = Schrift::neu(TEXT, Schnitt::Mittel, farben.text).schreiben(
        ui,
        maler,
        kasten,
        Align::Min,
        gezeigt,
    );
    Bild::Symbol(Symbol::Aufklappen).zeichnen(ui, maler, pfeil, 12.0, farben.text);
    if stand.tastatur {
        fokusring(ui, lage, 12.0, 2.0);
    }
    mit_hinweis(antwort, gekuerzt, gezeigt, None)
}

fn zeile(ui: &mut Ui, eintrag: &Eintrag<'_>, an: bool) -> Response {
    let farben = Aussehen::von(ui.ctx()).farben;
    let breite = ui.available_width();
    let (vorn, neben) = if an {
        (farben.aufaw, farben.aufaw)
    } else {
        (farben.text, farben.leise)
    };
    let haken = 15.0;
    let platz = breite - 24.0 - if an { haken + 12.0 } else { 0.0 };
    let titel = if eintrag.erklaerung.is_some() {
        Schrift::neu(GRUND, Schnitt::Halbfett, vorn)
    } else {
        Schrift::neu(16.0, Schnitt::Normal, vorn)
    };
    let klein = Schrift::neu(12.5, Schnitt::Normal, neben);
    let oben = titel.zeile(ui, eintrag.text, platz);
    let unten = eintrag
        .erklaerung
        .map(|e| (e, klein.zeilen(ui, e, platz, usize::MAX)));
    let inhalt = oben.size().y + unten.as_ref().map_or(0.0, |(_, u)| u.size().y);
    let (_, lage) = ui.allocate_space(vec2(breite, 44.0_f32.max(inhalt + 12.0)));

    let info = WidgetInfo::selected(Role::ListBoxOption, ui.is_enabled(), an, eintrag.text);
    let antwort = taster(ui, eintrag.teil, lage, Sense::click(), info);
    let stand = Stand::von(ui.ctx(), &antwort);
    let grund = if an {
        Some(farben.aw)
    } else {
        stand.ueberfahren.then_some(farben.hoch)
    };
    let maler = ui.painter();
    let jetzt = gefaerbt(ui.ctx(), antwort.id, grund.unwrap_or(Color32::TRANSPARENT));
    maler.rect_filled(lage, rund(12.0), jetzt);
    melden(ui.ctx(), || Merkmal {
        grund,
        ..Merkmal::neu(eintrag.teil, lage).ecken(12.0)
    });
    let mut ecke = pos2(lage.left() + 12.0, lage.center().y - inhalt / 2.0);
    let hoehe = oben.size().y;
    let gekuerzt = oben.elided;
    titel.setzen(ui, maler, ecke, oben, eintrag.text);
    ecke.y += hoehe;
    if let Some((text, satz)) = unten {
        klein.setzen(ui, maler, ecke, satz, text);
    }
    if an {
        let mitte = pos2(lage.right() - 12.0 - haken / 2.0, lage.center().y);
        Bild::Voll(Symbol::Haken).zeichnen(ui, maler, mitte, haken, vorn);
    }
    if stand.tastatur {
        fokusring(ui, lage, 12.0, -2.0);
    }
    mit_hinweis(antwort, gekuerzt, eintrag.text, None)
}
