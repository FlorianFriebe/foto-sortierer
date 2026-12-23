//! Reiter „Auswahl“ (B22): Name, Ablauf und Zielmenge.

use egui::{Align, Context, Rect, Response, Ui, UiBuilder, pos2, vec2};
use kern::{
    auswahl::{Ablauf, Auswahl, NAME_LAENGE, auswahl_name},
    befehl::Befehl,
};

use super::{
    karte::{GRUPPE, LUECKE, auf_karte, feld_vergessen, klapp, ueberschrift, verlauf_beginnen},
    vorlage,
};
use crate::{
    Aussehen,
    ansicht::Blatt,
    kennung::{Merkmal, melden},
    schrift::{GRUND, Schnitt},
    symbole::{Symbol, symbol},
    teile::{self, Auswahlkarte, Bild, Schalter, Schrift, Textfeld, Zahlenfeld},
};

/// Spalte für die Symbole vor dem Ablauf
const BILDER: f32 = 64.0;

/// Platz: im Innern der Karte.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let z = blatt.z;
    let Some(auswahl) = z.aktiv() else {
        return;
    };
    name(ui, &auswahl.name, blatt);
    ui.add_space(GRUPPE);

    let oben = ui.cursor().top();
    vorlage::zeichnen(ui, blatt);
    if ui.cursor().top() > oben {
        ui.add_space(GRUPPE);
    }

    ueberschrift(ui, "Aussuchen und Zuschneiden");
    ablauf(ui, auswahl.ablauf, blatt);
    ui.add_space(GRUPPE);
    zielmenge(ui, auswahl, blatt);
}

/// Jeder Buchstabe gilt sofort. Leer darf das Feld nur beim Tippen sein: Dann gilt der Name von
/// vorher, und beim Verlassen steht er wieder da.
fn name(ui: &mut Ui, gilt: &str, blatt: &mut Blatt<'_>) {
    verlauf_beginnen(ui.ctx(), "pname");
    let feld = teile::id("pname");
    let (getippt, vorher) = (feld.with("getippt"), feld.with("vorher"));
    // Nur wer tippt, sieht seinen Zwischenstand
    let tippt = ui.memory(|m| m.has_focus(feld));
    let lesen = |merker| ui.data(|d| d.get_temp::<String>(merker));
    let stand = tippt.then(|| (lesen(getippt), lesen(vorher)));
    let (mut text, davor) = match stand {
        Some((Some(text), Some(davor))) => (text, davor),
        _ => (gilt.to_owned(), gilt.to_owned()),
    };
    let eingabe = Textfeld::neu("pname", "Name der Auswahl", &mut text).hoechstens(NAME_LAENGE);
    let antwort = ui.add(eingabe);
    if antwort.changed() {
        let neu = auswahl_name(&text).unwrap_or_else(|| davor.clone());
        blatt.befehl(Befehl::NameSetzen(neu));
    }
    // Außerhalb fragen: Beides greift auf denselben Speicher zu
    let tippt = antwort.has_focus();
    if !tippt && text != gilt {
        // Gerade verlassen: Das nächste Bild zeigt, was gilt
        ui.ctx().request_repaint();
    }
    ui.data_mut(|d| {
        if tippt {
            d.insert_temp(getippt, text);
            d.insert_temp(vorher, davor);
        } else {
            d.remove::<String>(getippt);
            d.remove::<String>(vorher);
        }
    });
}

/// Verwirft, was in einer anderen Auswahl getippt wurde.
pub(super) fn vergessen(ctx: &Context) {
    feld_vergessen(ctx, "pname");
    feld_vergessen(ctx, "pzahl:wert");
}

fn ablauf(ui: &mut Ui, jetzt: Ablauf, blatt: &mut Blatt<'_>) {
    for (ablauf, teil, text, erklaerung) in [
        (
            Ablauf::Zusammen,
            "plauf:zusammen",
            "In einem Durchgang",
            "Du entscheidest Foto für Foto und schneidest gleich zu.",
        ),
        (
            Ablauf::Nacheinander,
            "plauf:nacheinander",
            "Nacheinander",
            "Erst suchst du alle aus. Danach schneidest du nur die behaltenen zu.",
        ),
    ] {
        if ablauf == Ablauf::Nacheinander {
            ui.add_space(LUECKE);
        }
        let an = ablauf == jetzt;
        let karte = Auswahlkarte::neu(teil, text)
            .erklaerung(erklaerung)
            .bildplatz(BILDER)
            .an(an);
        let antwort = ui.add(karte);
        symbole(ui, &antwort, ablauf, an);
        if antwort.clicked() && !an {
            blatt.befehl(Befehl::AblaufSetzen(ablauf));
        }
    }
}

/// Herz und Zuschnitt vor dem Namen, bei „Nacheinander“ mit einem Pfeil dazwischen.
/// Eine Auswahlkarte zeichnet nur ein Bild, deshalb liegen sie darüber und gehen beim Drücken mit.
fn symbole(ui: &Ui, antwort: &Response, ablauf: Ablauf, an: bool) {
    let farben = Aussehen::von(ui.ctx()).farben;
    let farbe = if an { farben.aufaw } else { farben.text };
    let lage = antwort.rect;
    auf_karte(ui, antwort, |ui| {
        let maler = ui.painter();
        let mitte = pos2(lage.left() + 12.0 + BILDER / 2.0, lage.center().y);
        let weit = if ablauf == Ablauf::Zusammen {
            13.0
        } else {
            let pfeil = farbe.gamma_multiply(0.7);
            symbol(maler, mitte, 12.0, Symbol::Pfeil, false, 0.0, pfeil);
            melden(ui.ctx(), || {
                Merkmal::neu("symbol", Rect::from_center_size(mitte, vec2(12.0, 22.0)))
            });
            21.0
        };
        let um = vec2(weit, 0.0);
        Bild::Voll(Symbol::Herz).zeichnen(ui, maler, mitte - um, 22.0, farbe);
        Bild::Symbol(Symbol::Zuschnitt).zeichnen(ui, maler, mitte + um, 22.0, farbe);
    });
}

fn zielmenge(ui: &mut Ui, auswahl: &Auswahl, blatt: &mut Blatt<'_>) {
    let mut an = auswahl.ziel.is_some();
    if ui
        .add(Schalter::neu("pziel", "Zielmenge", &mut an))
        .changed()
    {
        blatt.befehl(Befehl::ZielmengeAn(an));
    }
    klapp(ui, "ziel", auswahl.ziel.is_some(), |ui| {
        let farben = Aussehen::von(ui.ctx()).farben;
        let (_, zeile) = ui.allocate_space(vec2(ui.available_width(), 40.0));
        let feld = zeile.with_min_x(zeile.right() - 156.0);
        let schrift = Schrift::neu(GRUND, Schnitt::Normal, farben.leise);
        let text = zeile.with_max_x(feld.left() - 10.0);
        schrift.schreiben(
            ui,
            ui.painter(),
            text,
            Align::Min,
            "So viele Bilder will ich",
        );
        verlauf_beginnen(ui.ctx(), "pzahl:wert");
        let mut menge = auswahl.ziel.unwrap_or(auswahl.ziel_zuletzt);
        let mut rechts = ui.new_child(UiBuilder::new().max_rect(feld));
        let zahl = Zahlenfeld::neu("pzahl", "Anzahl eintippen", &mut menge, 1..=9999);
        if rechts.add(zahl).changed() {
            blatt.befehl(Befehl::ZielmengeSetzen(menge));
        }
    });
}
