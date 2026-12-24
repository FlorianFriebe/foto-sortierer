//! Auswahlliste. Sie öffnet sich in einem [`Aufklappfeld`].

use egui::{Align, Color32, Rect, Response, Role, Sense, Ui, WidgetInfo, pos2, vec2};
use kern::auswahl::Schriftart;

use super::{Bild, Schrift, Stand, fokusring, gefaerbt, menue::zeilentasten, mit_hinweis, taster};
use crate::{
    Aussehen,
    aufklapp::Aufklappfeld,
    farben::{Tiefe, flaeche, rund},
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
    in_karte: bool,
    offen_dunkler: bool,
    art: Schriftart,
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
            in_karte: false,
            offen_dunkler: false,
            art: Schriftart::Klar,
        }
    }

    /// Neben einer Überschrift in einer Karte: etwas niedriger, mit eigener Fläche.
    pub fn in_karte(mut self) -> Self {
        self.in_karte = true;
        self
    }

    /// Solange die Liste offen ist, bleibt das Feld dunkler, so in der Leiste für den Text.
    pub fn offen_dunkler(mut self) -> Self {
        self.offen_dunkler = true;
        self
    }

    /// Das Gewählte steht in dieser Schrift da.
    pub(crate) fn in_art(mut self, art: Schriftart) -> Self {
        self.art = art;
        self
    }

    /// Breite der aufgeklappten Liste.
    pub fn listenbreite(mut self, breite: f32) -> Self {
        self.breite = Some(breite);
        self
    }

    /// Gibt die Stelle zurück, die gerade neu gewählt wurde.
    pub fn zeige(self, ui: &mut Ui) -> Option<usize> {
        let antwort = self.feld(ui);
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

    /// Nur das Feld. Was darunter aufklappt, zeichnet der Aufrufer selbst.
    pub(crate) fn feld(&self, ui: &mut Ui) -> Response {
        let gezeigt = self.eintraege.get(self.gewaehlt).map_or("", |e| e.text);
        feld(
            ui,
            self.teil,
            self.name,
            gezeigt,
            self.in_karte,
            self.offen_dunkler,
            self.art,
        )
    }

    fn liste(&self, ui: &mut Ui) -> Option<usize> {
        let antworten: Vec<Response> = self
            .eintraege
            .iter()
            .enumerate()
            .map(|(i, e)| zeile(ui, e, i == self.gewaehlt, Schriftart::Klar))
            .collect();
        // Beim Öffnen steht die Tastatur auf dem gewählten Eintrag
        zeilentasten(ui, &antworten, self.gewaehlt);
        let geklickt = antworten.iter().position(Response::clicked);
        if geklickt.is_some() {
            ui.close();
        }
        geklickt.filter(|i| *i != self.gewaehlt)
    }
}

/// Das zugeklappte Feld. Öffnen muss es, wer es zeichnet.
pub(crate) fn feld(
    ui: &mut Ui,
    teil: &str,
    name: &str,
    gezeigt: &str,
    in_karte: bool,
    offen_dunkler: bool,
    art: Schriftart,
) -> Response {
    let farben = Aussehen::von(ui.ctx()).farben;
    let (hoehe, groesse, zeichen, ruhe, tiefe) = if in_karte {
        (34.0, GRUND, 13.0, farben.hoch, Tiefe::Kante)
    } else {
        (HOEHE, TEXT, 12.0, farben.flaeche, Tiefe::Flach)
    };
    let (_, lage) = ui.allocate_space(vec2(ui.available_width(), hoehe));
    let mut info = WidgetInfo::labeled(Role::ComboBox, ui.is_enabled(), name);
    info.current_text_value = Some(gezeigt.to_owned());
    let antwort = taster(ui, teil, lage, Sense::click(), info);
    let stand = Stand::von(ui.ctx(), &antwort);
    let offen = offen_dunkler && Aufklappfeld::ist_offen(&antwort);
    let grund = if stand.ueberfahren || offen {
        farben.druck
    } else {
        ruhe
    };
    let maler = ui.painter();
    let jetzt = gefaerbt(ui.ctx(), antwort.id, grund);
    flaeche(maler, lage, 12.0, jetzt, tiefe, &farben);
    let schrift = Schrift::neu(groesse, Schnitt::Mittel, farben.text).in_art(art);
    if in_karte {
        // Die Vorlage führt Fläche und Auswahlfeld einzeln
        melden(ui.ctx(), || {
            Merkmal::neu("wl klein", lage).grund(grund).ecken(12.0)
        });
        let innen = lage.with_max_x(lage.right() - 3.0);
        melden(ui.ctx(), || {
            schrift.nennen(Merkmal::neu("feld", innen).ecken(12.0), gezeigt)
        });
    } else {
        melden(ui.ctx(), || {
            Merkmal::neu(teil, lage).grund(grund).ecken(12.0)
        });
    }
    let pfeil = pos2(lage.right() - 12.0 - zeichen / 2.0, lage.center().y);
    let kasten = Rect::from_min_max(
        lage.left_top() + vec2(12.0, 0.0),
        pos2(pfeil.x - zeichen / 2.0 - 6.0, lage.bottom()),
    );
    let gekuerzt = if in_karte {
        let satz = schrift.zeile(ui, gezeigt, kasten.width());
        let gekuerzt = satz.elided;
        let ecke = pos2(kasten.left(), kasten.center().y - satz.size().y / 2.0);
        schrift.malen(ui, maler, ecke, satz);
        gekuerzt
    } else {
        schrift.schreiben(ui, maler, kasten, Align::Min, gezeigt)
    };
    Bild::Symbol(Symbol::Aufklappen).zeichnen(ui, maler, pfeil, zeichen, farben.text);
    if stand.tastatur {
        fokusring(ui, lage, 12.0, 2.0);
    }
    mit_hinweis(antwort, gekuerzt, gezeigt, None)
}

/// Eine Zeile, der Text in der Schrift `art`. Was ganz aus dem Blick gerollt ist, wird nicht
/// gezeichnet, bleibt aber mit der Tastatur zu erreichen.
pub(crate) fn zeile(ui: &mut Ui, eintrag: &Eintrag<'_>, an: bool, art: Schriftart) -> Response {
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
        Schrift::neu(16.0, Schnitt::Normal, vorn).in_art(art)
    };
    let klein = Schrift::neu(12.5, Schnitt::Normal, neben);
    let oben = titel.zeile(ui, eintrag.text, platz);
    let unten = eintrag
        .erklaerung
        .map(|e| (e, klein.zeilen(ui, e, platz, usize::MAX)));
    // egui rundet Zeilen auf ganze Bildpunkte, bei fünf Einträgen fehlten sonst zwei
    let inhalt = titel.hoehe()
        + unten
            .as_ref()
            .map_or(0.0, |(_, u)| u.rows.len() as f32 * klein.hoehe());
    let (_, lage) = ui.allocate_space(vec2(breite, 44.0_f32.max(inhalt + 12.0)));

    let info = WidgetInfo::selected(Role::ListBoxOption, ui.is_enabled(), an, eintrag.text);
    let antwort = taster(ui, eintrag.teil, lage, Sense::click(), info);
    if !zu_sehen(ui, lage) {
        return antwort;
    }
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
    let gekuerzt = oben.elided;
    titel.setzen(ui, maler, ecke, oben, eintrag.text);
    ecke.y += titel.hoehe();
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

/// Ob von `lage` in einem Bereich zum Rollen etwas zu sehen ist. egui zeichnet dort drei Punkte
/// über den Rand hinaus, die zählen nicht.
pub(crate) fn zu_sehen(ui: &Ui, lage: Rect) -> bool {
    ui.is_rect_visible(lage.shrink2(vec2(0.0, 4.0)))
}
