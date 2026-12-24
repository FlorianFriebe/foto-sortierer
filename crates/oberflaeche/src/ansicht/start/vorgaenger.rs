//! Karte „Aus dem Bilderrahmen-Swiper übernehmen“ (N10): was es dort gibt, und danach, was sich
//! nicht übernehmen ließ.

use egui::{Align, Id, Layout, Rect, Role, Sense, Ui, UiBuilder, WidgetInfo, pos2, vec2};
use kern::{
    befehl::Befehl,
    uebernahme::{Fund, Vorgaenger},
    zustand::Zustand,
};

use crate::{
    Aussehen,
    farben::{Tiefe, flaeche},
    kennung::{Merkmal, melden},
    schrift::{GRUND, Schnitt},
    symbole::{Symbol, symbol},
    teile::{Art, Knopf, Schrift},
};

const ECKEN: f32 = 22.0;
const INNEN_X: f32 = 24.0;
const INNEN_Y: f32 = 20.0;
const ZEILE: f32 = 8.0;
/// Platz für das Zeichen vor jeder Zeile, die etwas Übriggebliebenes nennt
const EINZUG: f32 = 24.0;
const KNOPF: f32 = 40.0;
const KNOPF_LUECKE: f32 = 8.0;
const TITEL: &str = "Aus dem Bilderrahmen-Swiper übernehmen";

/// Was auf der Karte steht.
struct Inhalt {
    titel: &'static str,
    saetze: Vec<String>,
    /// steht mit Warnzeichen darunter
    rest: Vec<String>,
    uebernehmen: &'static str,
}

impl Inhalt {
    fn von(karte: &Vorgaenger, z: &Zustand) -> Self {
        let merker = &z.einstellungen.vorgaenger;
        let uebernehmen = match (karte.laeuft, merker.uebernommen) {
            (true, _) => "Wird übernommen …",
            (_, true) => "Noch einmal übernehmen",
            _ => "Übernehmen",
        };
        if merker.uebernommen {
            return Self {
                titel: "Aus dem Bilderrahmen-Swiper übernommen",
                saetze: vec![
                    "Das ging nicht mit. „Noch einmal übernehmen“ holt nur nach, was fehlt.".into(),
                ],
                rest: merker.rest.clone(),
                uebernehmen,
            };
        }
        let zahlen = zahlen(&karte.fund);
        let nur_lesen = "Der Bilderrahmen-Swiper wird nur gelesen. Du kannst ihn weiter benutzen.";
        Self {
            titel: TITEL,
            saetze: zahlen.into_iter().chain([nur_lesen.into()]).collect(),
            rest: karte.fund.unlesbar.clone(),
            uebernehmen,
        }
    }

    /// Alles in einem Satz, für Vorleseprogramme.
    fn vorlesen(&self) -> String {
        let zeilen = self.saetze.iter().chain(&self.rest);
        let zeilen = zeilen.map(String::as_str);
        let alles: Vec<_> = std::iter::once(self.titel).chain(zeilen).collect();
        alles.join("\n")
    }
}

fn zahlen(f: &Fund) -> Option<String> {
    let teile = [
        (f.auswahlen, "Auswahl", "Auswahlen"),
        (f.ja, "Foto behalten", "Fotos behalten"),
        (f.nein, "aussortiert", "aussortiert"),
        (f.bearbeitet, "Bearbeitung", "Bearbeitungen"),
        (f.orte, "Ort", "Orte"),
        (f.stile, "eigener Stil", "eigene Stile"),
        (f.vorlagen, "Vorlage", "Vorlagen"),
        (f.tasten, "geänderte Taste", "geänderte Tasten"),
    ];
    let teile: Vec<_> = teile
        .into_iter()
        .filter(|(n, ..)| *n > 0)
        .map(|(n, eins, viele)| format!("{n} {}", if n == 1 { eins } else { viele }))
        .collect();
    (!teile.is_empty()).then(|| teile.join(" · "))
}

/// Zeichnet die Karte ab `ecke` und gibt zurück, wie hoch sie ist.
pub fn zeichnen(ui: &mut Ui, karte: &Vorgaenger, lage: Rect, z: &Zustand) -> (f32, Option<Befehl>) {
    let ctx = ui.ctx().clone();
    let f = Aussehen::von(&ctx).farben;
    let inhalt = Inhalt::von(karte, z);
    let breite = (lage.width() - 2.0 * INNEN_X).max(0.0);

    let titel = Schrift::neu(22.0, Schnitt::Halbfett, f.text).gesperrt(-0.015);
    let grund = Schrift::neu(GRUND, Schnitt::Normal, f.text);
    let leise = Schrift::neu(GRUND, Schnitt::Normal, f.leise);
    let letzter = inhalt.saetze.len().saturating_sub(1);

    // Erst setzen, dann zeichnen: Die Fläche darunter richtet sich nach den Zeilen.
    let mut y = INNEN_Y;
    let mut setzen = |schrift: Schrift, text: &str, einzug: f32| {
        let satz = schrift.zeilen(ui, text, breite - einzug, 8);
        let oben = y;
        y += satz.size().y + ZEILE;
        (schrift, satz, text.to_owned(), oben, einzug)
    };
    let mut zeilen = vec![setzen(titel, inhalt.titel, 0.0)];
    for (nr, satz) in inhalt.saetze.iter().enumerate() {
        let schrift = if nr == letzter { leise } else { grund };
        zeilen.push(setzen(schrift, satz, 0.0));
    }
    for satz in &inhalt.rest {
        zeilen.push(setzen(grund, satz, EINZUG));
    }
    let knoepfe = y + ZEILE;
    let hoehe = knoepfe + KNOPF + INNEN_Y;

    let form = Rect::from_min_size(lage.min, vec2(lage.width(), hoehe));
    flaeche(ui.painter(), form, ECKEN, f.flaeche, Tiefe::Schwebend, &f);
    melden(&ctx, || {
        Merkmal::neu("vorgaenger", form)
            .grund(f.flaeche)
            .ecken(ECKEN)
    });
    let gruppe = ui.interact(form, Id::unique("start::vorgaenger"), Sense::hover());
    gruppe.widget_info(|| WidgetInfo::labeled(Role::Group, true, inhalt.vorlesen()));
    for (schrift, satz, text, oben, einzug) in zeilen {
        let ecke = pos2(form.left() + INNEN_X + einzug, form.top() + oben);
        if einzug > 0.0 {
            let mitte = pos2(form.left() + INNEN_X + 8.0, ecke.y + GRUND * 1.45 / 2.0);
            symbol(
                ui.painter(),
                mitte,
                16.0,
                Symbol::Warnung,
                true,
                0.0,
                f.warn,
            );
        }
        schrift.setzen(ui, ui.painter(), ecke, satz, &text);
    }

    let reihe = Rect::from_min_size(
        pos2(form.left() + INNEN_X, form.top() + knoepfe),
        vec2(breite, KNOPF),
    );
    let mut reihe = ui.new_child(
        UiBuilder::new()
            .max_rect(reihe)
            .layout(Layout::left_to_right(Align::Center)),
    );
    reihe.spacing_mut().item_spacing.x = KNOPF_LUECKE;
    let frei = z.einstellungen_offen.is_none() && !karte.laeuft;
    let holen = Knopf::neu("vorgaenger:ja", inhalt.uebernehmen).art(Art::Haupt);
    let holen = reihe.add_enabled(frei, holen);
    let weg = Knopf::neu("vorgaenger:weg", "Ausblenden").art(Art::Normal);
    let weg = reihe.add_enabled(frei, weg);
    let befehl = if holen.clicked() {
        Some(Befehl::VorgaengerUebernehmen)
    } else {
        weg.clicked().then_some(Befehl::VorgaengerAusblenden)
    };
    (hoehe, befehl)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zahlen_nennen_nur_was_es_gibt() {
        let fund = Fund {
            auswahlen: 1,
            ja: 12,
            nein: 3,
            orte: 1,
            tasten: 2,
            ..Default::default()
        };
        let soll = "1 Auswahl · 12 Fotos behalten · 3 aussortiert · 1 Ort · 2 geänderte Tasten";
        assert_eq!(zahlen(&fund).as_deref(), Some(soll));
        assert_eq!(zahlen(&Fund::default()), None);
    }
}
