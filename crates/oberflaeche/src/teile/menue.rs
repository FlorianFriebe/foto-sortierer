//! Menü zu einer Karte oder Kachel, das sich an der Maus öffnet.
//!
//! ```text
//! if menue::gerufen(ui, &karte) {
//!     menue::oeffnen(ui, &karte);
//! }
//! // In jedem Bild, auch wenn es zu ist
//! let gewaehlt = menue::zeigen(ui, &karte, &[Menuepunkt::neu("nur", Symbol::Abspielen, "Starten")]);
//! ```
//!
//! Rechtsklick, Menütaste und Umschalt+F10 rufen es. Pfeile, Pos1, Ende und Tab wandern, Enter
//! wählt, Esc schließt. Danach liegt die Tastatur wieder auf der Karte.

use egui::{
    Color32, EventFilter, Id, Key, Modifiers, Popup, Pos2, Response, Role, Sense, Ui, WidgetInfo,
    pos2, vec2,
};

use super::{Bild, Schrift, Stand, fokusring, gefaerbt, liste::zu_sehen, mit_hinweis, taster_mit};
use crate::{
    Aussehen,
    aufklapp::Aufklappfeld,
    farben::rund,
    kennung::{Merkmal, melden},
    schrift::{GRUND, KLEIN, Schnitt},
    symbole::Symbol,
};

const BREITE: f32 = 260.0;
const SYMBOL: f32 = 18.0;

/// Eine Zeile im Menü.
#[derive(Clone, Copy, Debug)]
pub struct Menuepunkt<'a> {
    teil: &'a str,
    zeichen: Symbol,
    text: &'a str,
    erklaerung: Option<&'a str>,
    an: bool,
}

impl<'a> Menuepunkt<'a> {
    pub fn neu(teil: &'a str, zeichen: Symbol, text: &'a str) -> Self {
        Self {
            teil,
            zeichen,
            text,
            erklaerung: None,
            an: true,
        }
    }

    /// Kleiner Satz darunter.
    pub fn erklaerung(mut self, erklaerung: &'a str) -> Self {
        self.erklaerung = Some(erklaerung);
        self
    }

    /// Gesperrt steht der Punkt blass da, die Tasten überspringen ihn.
    pub fn gesperrt(mut self, gesperrt: bool) -> Self {
        self.an = !gesperrt;
        self
    }
}

/// Ob gerade das Menü zu diesem Bauteil verlangt wird.
pub fn gerufen(ui: &Ui, bauteil: &Response) -> bool {
    bauteil.secondary_clicked()
        || bauteil.has_focus()
            && ui.input_mut(|i| {
                i.consume_key(Modifiers::NONE, Key::Menu)
                    || i.consume_key(Modifiers::SHIFT, Key::F10)
            })
}

/// Öffnet das Menü an der Maus, mit der Tastatur mitten auf dem Bauteil.
pub fn oeffnen(ui: &Ui, bauteil: &Response) {
    let maus = ui.input(|i| {
        let rechts = i.pointer.secondary_clicked();
        i.pointer.interact_pos().filter(|_| rechts)
    });
    let ort = maus.unwrap_or(bauteil.rect.center());
    ui.data_mut(|d| d.insert_temp(bauteil.id.with("menue"), ort));
    offen_lassen(ui, bauteil);
}

/// Lässt das Menü nach einer Wahl offen, wenn dort noch etwas kommt.
pub fn offen_lassen(ui: &Ui, bauteil: &Response) {
    Popup::open_id(ui.ctx(), Popup::default_response_id(bauteil));
}

/// Das leere Feld des Menüs, wenn etwas anderes als Zeilen hineinsoll.
pub fn feld<'a>(ui: &Ui, bauteil: &'a Response) -> Aufklappfeld<'a> {
    let ort: Option<Pos2> = ui.data(|d| d.get_temp(bauteil.id.with("menue")));
    Aufklappfeld::neu(bauteil).am_punkt(ort.unwrap_or(bauteil.rect.center()))
}

/// Zeigt das Menü, solange es offen ist, und gibt die Stelle des gewählten Punkts zurück.
pub fn zeigen(ui: &Ui, bauteil: &Response, punkte: &[Menuepunkt<'_>]) -> Option<usize> {
    feld(ui, bauteil)
        .breite(BREITE)
        .innen(8.0)
        .abstand(2.0)
        .zeige(ui, |ui| {
            let zeilen: Vec<Response> = punkte
                .iter()
                .map(|p| ui.add_enabled_ui(p.an, |ui| zeile(ui, bauteil.id, p)).inner)
                .collect();
            let freie = zeilen.iter().zip(punkte).filter(|(_, p)| p.an);
            let freie: Vec<Response> = freie.map(|(z, _)| z.clone()).collect();
            zeilentasten(ui, &freie, 0);
            let gewaehlt = zeilen.iter().position(Response::clicked);
            if gewaehlt.is_some() {
                ui.close();
            }
            gewaehlt
        })
        .flatten()
}

/// Tasten in einer aufgeklappten Liste. Zuerst liegt die Tastatur auf der Zeile `beginn`.
/// Mit Tab geht es im Kreis, damit sie nicht hinter das Aufgeklappte gerät.
pub(crate) fn zeilentasten(ui: &Ui, zeilen: &[Response], beginn: usize) {
    // Beim Zugehen nimmt die Liste nichts mehr an
    if zeilen.is_empty() || !ui.is_enabled() {
        return;
    }
    let anzahl = zeilen.len();
    let waehlen = |nr: usize| {
        zeilen[nr].request_focus();
        ui.ctx().request_repaint();
    };
    let Some(i) = zeilen.iter().position(Response::has_focus) else {
        return waehlen(beginn.min(anzahl - 1));
    };
    let eigene = EventFilter {
        tab: true,
        horizontal_arrows: true,
        vertical_arrows: true,
        ..Default::default()
    };
    ui.memory_mut(|m| m.set_focus_lock_filter(zeilen[i].id, eigene));
    let druecke = |m, taste| ui.input_mut(|e| e.consume_key(m, taste));
    // Umschalt+Tab zuerst: Ohne Zusatztaste gefragt, zählte es auch als Tab
    let neu = if druecke(Modifiers::SHIFT, Key::Tab) {
        (i + anzahl - 1) % anzahl
    } else if druecke(Modifiers::NONE, Key::Tab) {
        (i + 1) % anzahl
    } else if druecke(Modifiers::NONE, Key::ArrowDown) {
        (i + 1).min(anzahl - 1)
    } else if druecke(Modifiers::NONE, Key::ArrowUp) {
        i.saturating_sub(1)
    } else if druecke(Modifiers::NONE, Key::Home) {
        0
    } else if druecke(Modifiers::NONE, Key::End) {
        anzahl - 1
    } else {
        i
    };
    if neu != i {
        waehlen(neu);
    }
}

pub(crate) fn zeile(ui: &mut Ui, bauteil: Id, punkt: &Menuepunkt<'_>) -> Response {
    let farben = Aussehen::von(ui.ctx()).farben;
    let breite = ui.available_width();
    let text_links = 12.0 + SYMBOL + 10.0;
    let platz = (breite - text_links - 12.0).max(0.0);
    let titel = Schrift::neu(GRUND, Schnitt::Mittel, farben.text);
    let klein = Schrift::neu(KLEIN, Schnitt::Normal, farben.leise);
    let oben = titel.zeile(ui, punkt.text, platz);
    let unten = punkt.erklaerung.map(|e| (e, klein.zeilen(ui, e, platz, 2)));
    let inhalt = oben.size().y + unten.as_ref().map_or(0.0, |(_, u)| u.size().y);
    let (_, lage) = ui.allocate_space(vec2(breite, 40.0_f32.max(inhalt + 12.0)));

    let info = WidgetInfo::labeled(Role::Button, punkt.an, punkt.text);
    // Ein Menü geht noch zu, während das nächste schon aufgeht. Deshalb gehört die Zeile zum Bauteil.
    let id = bauteil.with(punkt.teil);
    let antwort = taster_mit(ui, id, punkt.teil, lage, Sense::click(), info);
    if !zu_sehen(ui, lage) {
        return antwort;
    }
    let stand = Stand::von(ui.ctx(), &antwort);
    let grund = (punkt.an && stand.ueberfahren).then_some(farben.hoch);
    let maler = ui.painter();
    let jetzt = gefaerbt(ui.ctx(), antwort.id, grund.unwrap_or(Color32::TRANSPARENT));
    maler.rect_filled(lage, rund(12.0), jetzt);
    melden(ui.ctx(), || Merkmal {
        grund,
        ..Merkmal::neu(punkt.teil, lage).ecken(12.0)
    });
    let mitte = pos2(lage.left() + 12.0 + SYMBOL / 2.0, lage.center().y);
    Bild::Symbol(punkt.zeichen).zeichnen(ui, maler, mitte, SYMBOL, farben.text);

    let mut ecke = pos2(lage.left() + text_links, lage.center().y - inhalt / 2.0);
    let hoehe = oben.size().y;
    let gekuerzt = oben.elided;
    titel.setzen(ui, maler, ecke, oben, punkt.text);
    ecke.y += hoehe;
    if let Some((text, satz)) = unten {
        klein.setzen(ui, maler, ecke, satz, text);
    }
    if stand.tastatur {
        fokusring(ui, lage, 12.0, -2.0);
    }
    mit_hinweis(antwort, gekuerzt, punkt.text, None)
}
