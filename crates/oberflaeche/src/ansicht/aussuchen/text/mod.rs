//! Leiste für den Text (C32): fünf feste Spalten.

pub mod farbe;
pub mod hintergrund;
pub mod inhalt;
pub mod platz;
pub mod schrift;
pub mod stile;
pub mod textbox;

use bild::text::{Angaben, Satz};
use egui::{Align, Color32, Context, Rect, Response, Ui, UiBuilder, Vec2, pos2, vec2};
use kern::{
    auswahl::{Farbe, FotoId, OrdnerWahl, TextStil},
    rahmen::form,
    zustand::Zustand,
};

use crate::{
    Aussehen,
    ansicht::{Blatt, an},
    aufklapp::Aufklappfeld,
    kennung::{Merkmal, melden},
    schrift::{KLEIN, Schnitt},
    teile::{GESPERRT, Schrift},
};

/// Linke Kante und Breite jeder Spalte im Werkzeugfeld
const SPALTEN: [(f32, f32); 5] = [
    (14.0, 236.0),
    (266.0, 152.0),
    (434.0, 160.0),
    (610.0, 152.0),
    (778.0, 96.0),
];
const OBEN: f32 = 12.0;
/// Vom Rand der Leiste bis zum Werkzeugfeld
const RAND: f32 = 8.0;
/// Zwischen zwei Reihen einer Spalte
const LUECKE: f32 = 8.0;
/// Höhe der Überschrift und jeder Reihe darunter
const TITEL: f32 = 18.0;
const REIHE: f32 = 36.0;
/// Deckkraft dessen, was gerade nicht gilt
const BLASS: f32 = 0.32;

/// Platz: im Werkzeugfeld der unteren Leiste, 888 × 176.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let feld = ui.max_rect();
    let spalten = [
        inhalt::zeichnen,
        schrift::zeichnen,
        hintergrund::zeichnen,
        textbox::zeichnen,
        platz::zeichnen,
    ];
    for ((links, breite), spalte) in SPALTEN.into_iter().zip(spalten) {
        let ecke = feld.min + vec2(links, OBEN);
        let lage = Rect::from_min_max(ecke, pos2(ecke.x + breite, feld.bottom() - OBEN));
        an(ui, lage, blatt, spalte);
    }
}

/// Der Ordner, zu dem ein Foto in der offenen Auswahl gehört.
fn ordner<'a>(z: &'a Zustand, foto: &FotoId) -> Option<&'a OrdnerWahl> {
    let pfad = z.ordner_von(foto)?;
    z.aktiv()?.ordner.iter().find(|o| o.pfad == pfad)
}

/// Der Stil, der für das Foto gilt, das gerade dran ist. Ein eigener des Ordners geht vor.
/// `Befehl::StilSetzen` ändert denselben.
fn stil(z: &Zustand) -> Option<&TextStil> {
    let eigener = ordner(z, z.aktuell()?).and_then(|o| o.stil.as_ref());
    Some(eigener.unwrap_or(&z.aktiv()?.text.stil))
}

/// Wo der Text auf dem Foto steht, das gerade dran ist. Ein eigener Platz geht vor.
fn textplatz(z: &Zustand) -> Option<[f32; 2]> {
    let (auswahl, foto) = z.aktiv().zip(z.aktuell())?;
    let eigener = z.bearbeitung(auswahl, foto).textplatz;
    Some(eigener.unwrap_or(auswahl.text.platz))
}

/// Name über einer Spalte.
fn ueberschrift(ui: &Ui, text: &str) {
    let farben = Aussehen::von(ui.ctx()).farben;
    let oben = ui.max_rect();
    let lage = oben.with_max_y(oben.top() + TITEL);
    let schrift = Schrift::neu(KLEIN, Schnitt::Halbfett, farben.leise);
    schrift.schreiben(ui, ui.painter(), lage, Align::Min, text);
}

/// Eine der drei Reihen unter der Überschrift, von 0 an gezählt.
fn reihe(spalte: Rect, nummer: u8) -> Rect {
    let oben = spalte.top() + TITEL + LUECKE + f32::from(nummer) * (REIHE + LUECKE);
    Rect::from_min_size(pos2(spalte.left(), oben), vec2(spalte.width(), REIHE))
}

/// Zeichnet an eine feste Stelle. Was gerade nicht gilt, steht blass da und ist gesperrt, damit
/// sich in der Leiste nie etwas verschiebt.
fn hier<R>(ui: &mut Ui, lage: Rect, gilt: bool, inhalt: impl FnOnce(&mut Ui) -> R) -> R {
    let mut kind = ui.new_child(UiBuilder::new().max_rect(lage));
    if !gilt {
        kind.multiply_opacity(BLASS / GESPERRT);
        kind.disable();
    }
    inhalt(&mut kind)
}

/// Farbauswahl zu einem Knopf. Sie liegt am Rand des Fensters und weicht dem Text auf dem Foto aus.
/// `spalte` ist die Fläche der Spalte, in der der Knopf steht.
fn farbwahl(
    ui: &Ui,
    blatt: &mut Blatt<'_>,
    knopf: &Response,
    spalte: Rect,
    farbe: Farbe,
) -> Option<Farbe> {
    let rechts = textplatz(blatt.z)?[0] > 0.6;
    Aufklappfeld::neu(knopf)
        .breite(276.0)
        .innen(16.0)
        .abstand(12.0)
        .am_rand(rechts, spalte.top() - OBEN - RAND)
        .zeige(ui, |ui| farbe::waehlen(ui, blatt, farbe))
        .flatten()
}

/// Form des fertigen Bildes, wie in der Datei gerundet.
fn bildform(z: &Zustand, foto: &FotoId) -> Option<f32> {
    let (auswahl, info) = z.aktiv().zip(z.foto(foto))?;
    // Solange die Größe nicht bekannt ist, gilt überall 3:2
    let groesse = match info.breite {
        0 => (6000, 4000),
        breite => (breite, info.hoehe),
    };
    let bearbeitung = z.bearbeitung(auswahl, foto);
    let voll = auswahl.volle_aufloesung;
    Some(form(groesse, &bearbeitung, &auswahl.rahmen, voll))
}

/// Wortlaut und Satz des Textes auf einem Foto. `None`, wenn nichts darauf steht.
pub fn auf_dem_foto(z: &Zustand, foto: &FotoId) -> Option<(String, Satz)> {
    let (auswahl, info) = z.aktiv().zip(z.foto(foto))?;
    let ordner = ordner(z, foto);
    let bearbeitung = z.bearbeitung(auswahl, foto);
    let angaben = Angaben {
        datum: Some(info.zeit.date()),
        ort: ordner.map_or("", |o| &o.ort),
        notiz: &bearbeitung.notiz,
    };
    let (einst, eigener) = (&auswahl.text, ordner.and_then(|o| o.stil.as_ref()));
    let wortlaut = bild::text::inhalt(einst, eigener.unwrap_or(&einst.stil), &angaben)?;
    let platz = bearbeitung.textplatz;
    let satz = bild::text::fuer_foto(einst, eigener, platz, &angaben, bildform(z, foto)?)?;
    Some((wortlaut, satz))
}

/// Der Text auf einem Foto, wenn dieser Stil und dieser Platz gälten.
fn gesetzt(z: &Zustand, foto: &FotoId, stil: &TextStil, platz: [f32; 2]) -> Option<Satz> {
    let (auswahl, info) = z.aktiv().zip(z.foto(foto))?;
    let bearbeitung = z.bearbeitung(auswahl, foto);
    let angaben = Angaben {
        datum: Some(info.zeit.date()),
        ort: ordner(z, foto).map_or("", |o| &o.ort),
        notiz: &bearbeitung.notiz,
    };
    let form = bildform(z, foto)?;
    bild::text::fuer_foto(&auswahl.text, Some(stil), Some(platz), &angaben, form)
}

/// Meldet den Text auf einem Foto für den Vergleich mit der Vorlage. `lage` ist das gezeichnete
/// Bild, `groesse` seine Größe, wenn es vorn liegt.
pub(super) fn aufdruck_melden(
    ctx: &Context,
    z: &Zustand,
    foto: &FotoId,
    lage: Rect,
    groesse: Vec2,
) {
    melden(ctx, || {
        let Some((wortlaut, satz)) = auf_dem_foto(z, foto) else {
            return Merkmal::neu("aufdruck", lage);
        };
        let [x, y, breite, hoehe] = satz.textfeld();
        let ecke = lage.min + vec2(x, y) * lage.size();
        let feld = Rect::from_min_size(ecke, vec2(breite, hoehe) * lage.size());
        let punkte = satz.groesse / 100.0 * groesse.min_elem();
        let [r, g, b] = satz.farbe();
        let farbe = Color32::from_rgb(r, g, b);
        Merkmal::neu("text", feld).text(&wortlaut, punkte, Schnitt::Halbfett, farbe)
    });
}
