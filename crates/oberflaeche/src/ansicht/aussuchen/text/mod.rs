//! Leiste für den Text (C32): fünf feste Spalten.

pub mod farbe;
pub mod hintergrund;
pub mod inhalt;
pub mod platz;
pub mod schrift;
pub mod stile;
pub mod textbox;

use bild::text::{Angaben, Satz};
use egui::{
    Align, Color32, Context, EventFilter, Id, Key, Modifiers, Rect, Response, ScrollArea, Ui,
    UiBuilder, Vec2, pos2, vec2,
};
use kern::{
    auswahl::{Farbe, FotoId, OrdnerWahl, TextStil},
    befehl::Befehl,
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

/// Liste in einem Aufklappfeld, die höchstens so hoch wird. Ein schmaler Balken zeigt, dass
/// darunter noch etwas kommt.
fn rollliste<R>(ui: &mut Ui, hoehe: f32, inhalt: impl FnOnce(&mut Ui) -> R) -> R {
    let rollen = |ui: &mut Ui| {
        let balken = &mut ui.spacing_mut().scroll;
        balken.floating_width = 4.0;
        balken.dormant_handle_opacity = 0.35;
        let liste = ScrollArea::vertical().max_height(hoehe);
        liste.show(ui, inhalt).inner
    };
    ui.scope(rollen).inner
}

/// Rollt eine [`rollliste`] zu der Zeile, auf der die Tastatur neu steht.
fn mitrollen(ui: &Ui, zeilen: &[Response]) {
    let merker = Id::unique("mitrollen");
    let bild = ui.ctx().cumulative_pass_nr();
    let vorher: Option<(u64, Id)> = ui.data(|d| d.get_temp(merker));
    let vorher = vorher.filter(|(zuletzt, _)| zuletzt + 1 >= bild);
    let Some(zeile) = zeilen.iter().find(|z| z.has_focus()) else {
        return;
    };
    if vorher.is_none_or(|(_, id)| id != zeile.id) {
        zeile.scroll_to_me(None);
    }
    ui.data_mut(|d| d.insert_temp(merker, (bild, zeile.id)));
}

/// Was die Pfeiltasten in einer [`Gruppe`] tun.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pfeile {
    /// das macht das Bauteil selbst
    Eigene,
    /// von Zeile zu Zeile
    Hoch,
    /// die Reihe entlang
    Quer,
}

/// Teile eines Aufklappfelds, die mit Tab zusammen nur einen Halt haben.
struct Gruppe {
    teile: Vec<Response>,
    /// Hier landet Tab.
    einstieg: usize,
    pfeile: Pfeile,
}

impl Gruppe {
    fn einzeln(teil: Response) -> Self {
        Self {
            teile: vec![teil],
            einstieg: 0,
            pfeile: Pfeile::Eigene,
        }
    }
}

/// Tasten in einem Aufklappfeld: Tab geht im Kreis von Gruppe zu Gruppe, die Pfeile wandern darin.
/// Beim Öffnen liegt die Tastatur auf der ersten.
fn wandern(ui: &Ui, gruppen: &[Gruppe]) {
    // Beim Zugehen nimmt das Feld nichts mehr an
    if !ui.is_enabled() {
        return;
    }
    let gruppen: Vec<&Gruppe> = gruppen.iter().filter(|g| !g.teile.is_empty()).collect();
    let waehlen = |teil: Option<&Response>| {
        if let Some(teil) = teil {
            teil.request_focus();
            ui.ctx().request_repaint();
        }
    };
    let hier = gruppen.iter().enumerate().find_map(|(g, gruppe)| {
        let stelle = gruppe.teile.iter().position(Response::has_focus)?;
        Some((g, *gruppe, stelle))
    });
    let Some((g, gruppe, stelle)) = hier else {
        return waehlen(gruppen.first().and_then(|g| g.teile.get(g.einstieg)));
    };
    let eigene = EventFilter {
        tab: true,
        horizontal_arrows: true,
        vertical_arrows: true,
        ..Default::default()
    };
    ui.memory_mut(|m| m.set_focus_lock_filter(gruppe.teile[stelle].id, eigene));
    let druecke = |m, taste| ui.input_mut(|e| e.consume_key(m, taste));
    // Umschalt+Tab zuerst: Ohne Zusatztaste gefragt, zählte es auch als Tab
    for (zusatz, weiter) in [(Modifiers::SHIFT, gruppen.len() - 1), (Modifiers::NONE, 1)] {
        if druecke(zusatz, Key::Tab) {
            let ziel = gruppen[(g + weiter) % gruppen.len()];
            return waehlen(ziel.teile.get(ziel.einstieg));
        }
    }
    let (vor, zurueck) = match gruppe.pfeile {
        Pfeile::Eigene => return,
        Pfeile::Hoch => (Key::ArrowDown, Key::ArrowUp),
        Pfeile::Quer => (Key::ArrowRight, Key::ArrowLeft),
    };
    let letzte = gruppe.teile.len() - 1;
    for (taste, ziel) in [
        (vor, (stelle + 1).min(letzte)),
        (zurueck, stelle.saturating_sub(1)),
        (Key::Home, 0),
        (Key::End, letzte),
    ] {
        if druecke(Modifiers::NONE, taste) && ziel != stelle {
            return waehlen(gruppe.teile.get(ziel));
        }
    }
}

/// Farbauswahl zu einem Knopf. Sie liegt am Rand des Fensters und weicht dem Text auf dem Foto aus.
/// `spalte` ist die Fläche der Spalte, in der der Knopf steht.
fn farbwahl(
    ui: &Ui,
    blatt: &mut Blatt<'_>,
    knopf: &Response,
    spalte: Rect,
    titel: &str,
    farbe: Farbe,
) -> Option<Farbe> {
    let rechts = textplatz(blatt.z)?[0] > 0.6;
    let neu = Aufklappfeld::neu(knopf)
        .breite(276.0)
        .innen(16.0)
        .abstand(12.0)
        .am_rand(rechts, spalte.top() - OBEN - RAND)
        .zeige(ui, |ui| farbe::waehlen(ui, blatt, titel, farbe))
        .flatten();
    // Was am Ende eingestellt ist, steht beim nächsten Mal unter „Zuletzt“
    let merker = knopf.id.with("farbe");
    let vorher: Option<(Farbe, Farbe)> = ui.data(|d| d.get_temp(merker));
    if Aufklappfeld::ist_offen(knopf) {
        let beginn = vorher.map_or(farbe, |(beginn, _)| beginn);
        ui.data_mut(|d| d.insert_temp(merker, (beginn, neu.unwrap_or(farbe))));
    } else if let Some((beginn, zuletzt)) = vorher {
        ui.data_mut(|d| d.remove::<(Farbe, Farbe)>(merker));
        if zuletzt != beginn {
            blatt.befehl(Befehl::FarbeMerken(zuletzt));
        }
    }
    neu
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
