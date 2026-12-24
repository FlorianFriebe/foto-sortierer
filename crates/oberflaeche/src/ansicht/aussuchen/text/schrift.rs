//! Spalte „Schrift“ (C34).

use egui::{Rect, Response, Role, Sense, Ui, WidgetInfo, pos2, vec2};
use kern::{
    auswahl::{Farbe, Schriftart},
    befehl::Befehl,
};

use super::{
    farbe::Farbpunkt, farbwahl, hier, mitrollen, reihe, rollliste, stil, stile, ueberschrift,
};
use crate::{
    Aussehen,
    ansicht::Blatt,
    aufklapp::Aufklappfeld,
    farben::rund,
    kennung::{Merkmal, melden},
    schrift::{KLEIN, Schnitt},
    symbole::Symbol,
    teile::{
        Auswahlliste, Bild, Einheit, Eintrag, Regler, Reglerart, Schalter, Schrift, Stand,
        fokusring, id, liste::zeile, menue::zeilentasten, taster_mit,
    },
};

const ARTEN: [(Schriftart, Eintrag<'static>); 4] = [
    eintrag(Schriftart::Klar, "tart:Klar", "Klar"),
    eintrag(Schriftart::Elegant, "tart:Elegant", "Elegant"),
    eintrag(Schriftart::Handschrift, "tart:Handschrift", "Handschrift"),
    eintrag(Schriftart::Schmal, "tart:Schmal", "Schmal"),
];
/// Vier Zeilen. „Großbuchstaben“ folgt darunter.
const LISTE: f32 = 4.0 * 44.0 + 3.0 * 2.0;

const FARBEN: [(Farbe, &str, &str); 3] = [
    ([0xff, 0xff, 0xff], "tf:#ffffff", "Weiß"),
    ([0xff, 0xe3, 0xa3], "tf:#ffe3a3", "Warm"),
    ([0x14, 0x14, 0x14], "tf:#141414", "Schwarz"),
];
/// Durchmesser der Farbpunkte
const PUNKT: f32 = 30.0;

const fn eintrag(
    art: Schriftart,
    teil: &'static str,
    text: &'static str,
) -> (Schriftart, Eintrag<'static>) {
    let eintrag = Eintrag {
        teil,
        text,
        erklaerung: None,
    };
    (art, eintrag)
}

/// Platz: die zweite Spalte.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let Some(gilt) = stil(blatt.z) else {
        return;
    };
    let mut neu = gilt.clone();
    let spalte = ui.max_rect();
    ueberschrift(ui, "Schrift");
    let knopf = stilknopf(ui, spalte);
    Aufklappfeld::neu(&knopf)
        .breite(230.0)
        .innen(8.0)
        .abstand(16.0)
        .zeige(ui, |ui| stile::zeichnen(ui, blatt));

    let eintraege = ARTEN.map(|(_, eintrag)| eintrag);
    let jetzt = ARTEN.iter().position(|(art, _)| *art == gilt.schriftart);
    let jetzt = jetzt.unwrap_or(0);
    let feld = hier(ui, reihe(spalte, 0), true, |ui| {
        Auswahlliste::neu("pop:schriftart", "Schriftart", &eintraege, jetzt)
            .offen_dunkler()
            .in_art(gilt.schriftart)
            .feld(ui)
    });
    let gewaehlt = Aufklappfeld::neu(&feld)
        .breite(210.0)
        .innen(8.0)
        .abstand(2.0)
        .zeige(ui, |ui| liste(ui, jetzt, &mut neu.grossbuchstaben));
    if let Some(nr) = gewaehlt.flatten() {
        neu.schriftart = ARTEN[nr].0;
    }

    hier(ui, reihe(spalte, 1), true, |ui| {
        let mut zahl = f32::from(neu.groesse);
        let regler = Regler::neu("tg", "Größe", &mut zahl, 50.0..=300.0)
            .schritt(5.0)
            .einheit(Einheit::Prozent)
            .ausgang(100.0)
            .art(Reglerart::Schmal);
        if ui.add(regler).changed() {
            neu.groesse = zahl as u16;
        }
    });

    let unten = reihe(spalte, 2);
    let punkt = |nummer: usize| {
        let mitte = pos2(
            unten.left() + PUNKT / 2.0 + nummer as f32 * (PUNKT + 6.0),
            unten.center().y,
        );
        Rect::from_center_size(mitte, vec2(PUNKT, PUNKT))
    };
    for (i, (farbe, teil, name)) in FARBEN.into_iter().enumerate() {
        let knopf = Farbpunkt {
            teil,
            name,
            farbe: Some(farbe),
            an: farbe == gilt.farbe,
        };
        if knopf
            .zeichnen(ui, id(teil), punkt(i))
            .on_hover_text(name)
            .clicked()
        {
            neu.farbe = farbe;
        }
    }
    let eigene = FARBEN.iter().all(|(farbe, ..)| *farbe != gilt.farbe);
    let knopf = Farbpunkt {
        teil: "pop:farbe_tf",
        name: "Eigene Farbe wählen",
        farbe: eigene.then_some(gilt.farbe),
        an: eigene,
    };
    let antwort = knopf
        .zeichnen(ui, id("pop:farbe_tf"), punkt(FARBEN.len()))
        .on_hover_text("Eigene Farbe");
    if let Some(farbe) = farbwahl(ui, blatt, &antwort, spalte, "Schriftfarbe", gilt.farbe) {
        neu.farbe = farbe;
    }
    if neu != *gilt {
        blatt.befehl(Befehl::StilSetzen(neu));
    }
}

/// Die Schriften, jede in ihrer eigenen, und der Schalter darunter.
fn liste(ui: &mut Ui, jetzt: usize, grossbuchstaben: &mut bool) -> Option<usize> {
    rollliste(ui, LISTE, |ui| {
        let zeile = |(i, (art, eintrag)): (usize, &(Schriftart, Eintrag<'_>))| {
            zeile(ui, eintrag, i == jetzt, *art)
        };
        let mut zeilen: Vec<Response> = ARTEN.iter().enumerate().map(zeile).collect();
        let geklickt = zeilen.iter().position(Response::clicked);
        let innen = egui::Frame::NONE.inner_margin(egui::Margin::symmetric(12, 0));
        let schalter = Schalter::neu("tgross", "Großbuchstaben", grossbuchstaben).rollt();
        zeilen.push(innen.show(ui, |ui| ui.add(schalter)).inner);
        mitrollen(ui, &zeilen);
        zeilentasten(ui, &zeilen, jetzt);
        if geklickt.is_some() {
            ui.close();
        }
        geklickt
    })
}

/// Kleiner Knopf rechts neben der Überschrift.
fn stilknopf(ui: &Ui, spalte: Rect) -> Response {
    const ZEICHEN: f32 = 9.0;
    const INNEN: f32 = 6.0;
    let teil = "pop:stile";
    let farben = Aussehen::von(ui.ctx()).farben;
    let schrift = Schrift::neu(KLEIN, Schnitt::Halbfett, farben.akz);
    let satz = schrift.zeile(ui, "Stile", f32::INFINITY);
    let breite = INNEN + satz.size().x + 4.0 + ZEICHEN + INNEN;
    // Er ragt um seinen Innenabstand hinaus, damit das Zeichen am Rand steht
    let ecke = pos2(spalte.right() + INNEN - breite, spalte.top() - 2.0);
    let lage = Rect::from_min_size(ecke, vec2(breite, 22.0));
    let info = WidgetInfo::labeled(Role::Button, ui.is_enabled(), "Stile");
    let antwort = taster_mit(ui, id(teil), teil, lage, Sense::click(), info);
    let stand = Stand::von(ui.ctx(), &antwort);
    let dunkler = stand.ueberfahren || Aufklappfeld::ist_offen(&antwort);
    let maler = ui.painter();
    if dunkler {
        maler.rect_filled(lage, rund(7.0), farben.druck);
    }
    melden(ui.ctx(), || {
        let merkmal = Merkmal {
            grund: dunkler.then_some(farben.druck),
            ..Merkmal::neu(teil, lage).ecken(7.0)
        };
        schrift.nennen(merkmal, "Stile")
    });
    let text = pos2(lage.left() + INNEN, lage.center().y - satz.size().y / 2.0);
    schrift.malen(ui, maler, text, satz);
    let mitte = pos2(lage.right() - INNEN - ZEICHEN / 2.0, lage.center().y);
    Bild::Symbol(Symbol::Aufklappen).zeichnen(ui, maler, mitte, ZEICHEN, farben.akz);
    if stand.tastatur {
        fokusring(ui, lage, 7.0, 0.0);
    }
    antwort
}
