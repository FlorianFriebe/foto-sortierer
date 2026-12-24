//! Einstellungen über der Ansicht (A51): links die sechs Bereiche, rechts der Inhalt des offenen.

pub mod aussehen;
pub mod bedienung;
pub mod neue;
pub mod tasten;
pub mod ueber;
pub(super) mod zeilen;

use egui::{
    Align, Area, Color32, CornerRadius, Id, Order, Rect, Role, ScrollArea, Sense, Ui, UiBuilder,
    WidgetInfo, pos2, vec2,
};
use kern::{befehl::Befehl, zustand::Bereich};

use super::{Blatt, hilfe};
use crate::{
    Aussehen,
    bewegung::{Bewegbar, Uebergang, bewegt},
    farben::{Farben, Tiefe, flaeche, rund, schatten},
    kennung::{Merkmal, melden},
    schrift::{GRUND, Schnitt},
    symbole::Symbol,
    teile::{self, Art, Bild, Knopf, Schrift, Stand, fokusring, gefaerbt, gerundet, taster_mit},
};

const BEREICHE: [(Bereich, &str, &str, Symbol); 6] = [
    (
        Bereich::Aussehen,
        "ek:aussehen",
        "Aussehen",
        Symbol::Palette,
    ),
    (
        Bereich::Bedienung,
        "ek:bedien",
        "Bedienung",
        Symbol::Bedienung,
    ),
    (Bereich::SoGehts, "ek:hilfe", "So geht’s", Symbol::Hilfe),
    (Bereich::Tasten, "ek:tasten", "Tasten", Symbol::Tasten),
    (
        Bereich::NeueAuswahlen,
        "ek:neue",
        "Neue Auswahlen",
        Symbol::OrdnerPlus,
    ),
    (
        Bereich::Ueber,
        "ek:ueber",
        "Über das Programm",
        Symbol::Info,
    ),
];

/// Größe der Karte, wenn das Fenster reicht, und Abstand zum Fensterrand
const KARTE: egui::Vec2 = vec2(900.0, 560.0);
const RAND: f32 = 16.0;
const ECKEN: f32 = 26.0;
const NAVIGATION: f32 = 232.0;
const OBEN: f32 = 24.0;
/// Innenrand rechts und links vom Inhalt
const SEITE: f32 = 28.0;
/// Platz für den Rollbalken
const BALKEN: f32 = 10.0;

/// Zeichnet nichts, solange die Einstellungen zu sind.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let ctx = ui.ctx().clone();
    let id = Id::unique("einstellungen");
    let offen = blatt.z.einstellungen_offen;
    let (ziel, weg) = match offen {
        Some(_) => (1.0, Uebergang::AnsichtWechseln),
        None => (0.0, Uebergang::AufklappenZu),
    };
    let auf: f32 = bewegt(&ctx, id.with("auf"), ziel, weg);
    // Beim Schließen verblasst, was zuletzt zu sehen war
    let zuletzt = id.with("bereich");
    if let Some(bereich) = offen {
        ctx.data_mut(|d| d.insert_temp(zuletzt, bereich));
    }
    let Some(bereich) = offen.or_else(|| ctx.data(|d| d.get_temp(zuletzt))) else {
        return;
    };
    if auf <= 0.0 {
        return;
    }
    let ganz = ctx.content_rect();
    let antwort = Area::new(id)
        .order(Order::Middle)
        .fixed_pos(ganz.min)
        .constrain(false)
        .interactable(offen.is_some())
        .fade_in(false)
        .show(&ctx, |ui| {
            if offen.is_none() {
                ui.disable();
                ui.set_opacity(auf);
            }
            ui.set_clip_rect(ganz);
            blende(ui, ganz, if offen.is_some() { auf } else { 1.0 }, blatt);
            let platz = (ganz.size() - vec2(2.0 * RAND, 2.0 * RAND)).min(KARTE);
            let lage = Rect::from_center_size(ganz.center(), platz);
            if offen.is_some() && auf < 1.0 {
                // Die Karte wächst aus dem Zahnrad
                let knopf = ctx.read_response(teile::id("einst"));
                let von = knopf.map_or(lage.shrink2(lage.size() * 0.3), |k| k.rect);
                ui.set_clip_rect(Rect::zwischen(von, lage.expand(40.0), auf));
            }
            karte(ui, lage, bereich, blatt);
        });
    if offen.is_some() {
        // Dahinter reagiert nichts, auch nicht auf Tab
        ctx.memory_mut(|m| m.set_modal_layer(antwort.response.layer_id));
    }
}

/// Dunkelt alles dahinter ab. Ein Klick darauf schließt.
fn blende(ui: &mut Ui, ganz: Rect, auf: f32, blatt: &mut Blatt<'_>) {
    let farben = Aussehen::von(ui.ctx()).farben;
    let deckt = if farben.dunkel { 0x80 } else { 0x3d };
    let voll = Color32::from_black_alpha(deckt);
    ui.painter()
        .rect_filled(ganz, 0.0, voll.gamma_multiply(auf));
    melden(ui.ctx(), || Merkmal::neu("sheet", ganz).grund(voll));
    let klick = ui.interact(ganz, Id::unique("einstellungen::blende"), Sense::click());
    if klick.clicked() {
        blatt.befehl(Befehl::Schliessen);
    }
}

fn karte(ui: &mut Ui, lage: Rect, bereich: Bereich, blatt: &mut Blatt<'_>) {
    let farben = Aussehen::von(ui.ctx()).farben;
    let maler = ui.painter().clone();
    let dunkel = Color32::from_black_alpha(0xaa);
    schatten(&maler, lage, ECKEN, [0.0, 30.0], 80.0, -20.0, dunkel);
    flaeche(&maler, lage, ECKEN, farben.flaeche, Tiefe::Kante, &farben);
    melden(ui.ctx(), || {
        Merkmal::neu("sh", lage).grund(farben.flaeche).ecken(ECKEN)
    });
    // Klicks auf die Karte gehen nicht zur Blende durch
    ui.interact(lage, Id::unique("einstellungen::karte"), Sense::click());

    navigation(ui, lage, bereich, &farben, blatt);

    let links = lage.left() + NAVIGATION + SEITE;
    let rechts = lage.right() - SEITE;
    let zeile = Rect::from_min_max(
        pos2(links, lage.top() + OBEN),
        pos2(rechts, lage.top() + OBEN + 40.0),
    );
    let titel = BEREICHE.iter().find(|b| b.0 == bereich).map_or("", |b| b.2);
    let schrift = Schrift::neu(20.0, Schnitt::Halbfett, farben.text).gesperrt(-0.01);
    schrift.schreiben(ui, &maler, zeile, Align::Min, titel);
    let mut kopf = ui.new_child(
        UiBuilder::new()
            .max_rect(zeile)
            .layout(egui::Layout::right_to_left(Align::Center)),
    );
    let fertig = Knopf::neu("sheetzu", "Fertig").art(Art::Haupt).taste("Esc");
    if kopf.add(fertig).clicked() {
        blatt.befehl(Befehl::Schliessen);
    }

    let feld = Rect::from_min_max(pos2(links, zeile.bottom()), pos2(rechts, lage.bottom()));
    let mut feld_ui = ui.new_child(UiBuilder::new().max_rect(feld).id_salt(bereich as u8));
    ScrollArea::vertical()
        .id_salt(("einstellungen", bereich as u8))
        .auto_shrink(false)
        .show(&mut feld_ui, |ui| {
            ui.set_max_width(feld.width() - BALKEN);
            ui.add_space(16.0);
            let inhalt = match bereich {
                Bereich::Aussehen => aussehen::zeichnen,
                Bereich::Bedienung => bedienung::zeichnen,
                Bereich::SoGehts => hilfe::zeichnen,
                Bereich::Tasten => tasten::zeichnen,
                Bereich::NeueAuswahlen => neue::zeichnen,
                Bereich::Ueber => ueber::zeichnen,
            };
            inhalt(ui, blatt);
            ui.add_space(28.0);
        });
}

fn navigation(ui: &mut Ui, karte: Rect, offen: Bereich, farben: &Farben, blatt: &mut Blatt<'_>) {
    let lage = karte.with_max_x(karte.left() + NAVIGATION);
    let ecken = CornerRadius {
        nw: ECKEN as u8,
        sw: ECKEN as u8,
        ..CornerRadius::ZERO
    };
    let maler = ui.painter().clone();
    maler.rect_filled(lage, ecken, farben.hoch);
    melden(ui.ctx(), || Merkmal::neu("en", lage).grund(farben.hoch));

    let innen = lage.shrink2(vec2(14.0, OBEN));
    let schrift = Schrift::neu(22.0, Schnitt::Halbfett, farben.text).gesperrt(-0.015);
    let titel = Rect::from_min_size(innen.min, vec2(innen.width(), 26.4));
    let satz = schrift.zeile(ui, "Einstellungen", titel.width() - 12.0);
    let ecke = titel.min + vec2(12.0, (titel.height() - satz.size().y) / 2.0);
    schrift.malen(ui, &maler, ecke, satz);
    let kasten = titel.with_max_y(titel.bottom() + 14.0);
    melden(ui.ctx(), || {
        schrift.nennen(Merkmal::neu("text", kasten), "Einstellungen")
    });

    let mut oben = kasten.bottom() + 6.0;
    for (bereich, teil, text, symbol) in BEREICHE {
        let lage = Rect::from_min_size(pos2(innen.left(), oben), vec2(innen.width(), 44.0));
        oben += 50.0;
        let hier = bereich == offen;
        let info = WidgetInfo::selected(Role::Tab, ui.is_enabled(), hier, text);
        let id = teile::id(teil);
        let antwort = taster_mit(ui, id, teil, lage, Sense::click(), info);
        let stand = Stand::von(ui.ctx(), &antwort);
        let grund = match (stand.ueberfahren, hier) {
            (true, _) => Some(farben.druck),
            (false, true) => Some(farben.aw),
            (false, false) => None,
        };
        let ecken = gerundet(ui.ctx(), id, if hier { 22.0 } else { 13.0 });
        let fuellung = gefaerbt(ui.ctx(), id, grund.unwrap_or(farben.hoch));
        maler.rect_filled(lage, rund(ecken), fuellung);
        let (farbe, schnitt, bild) = if hier {
            (farben.aufaw, Schnitt::Halbfett, Bild::Voll(symbol))
        } else {
            (farben.text, Schnitt::Mittel, Bild::Symbol(symbol))
        };
        let schrift = Schrift::neu(GRUND, schnitt, farbe);
        melden(ui.ctx(), || {
            let merkmal = Merkmal::neu(teil, lage).ecken(ecken);
            let merkmal = match grund {
                Some(_) => merkmal.grund(fuellung),
                None => merkmal,
            };
            schrift.nennen(merkmal, text)
        });
        let ort = pos2(lage.left() + 22.0, lage.center().y);
        bild.zeichnen(ui, &maler, ort, 20.0, farbe);
        let satz = schrift.zeile(ui, text, lage.right() - 12.0 - (ort.x + 21.0));
        let ecke = pos2(ort.x + 21.0, ort.y - satz.size().y / 2.0);
        schrift.malen(ui, &maler, ecke, satz);
        if stand.tastatur {
            fokusring(ui, lage, ecken, 2.0);
        }
        if antwort.clicked() && !hier {
            blatt.befehl(Befehl::EinstellungenOeffnen(bereich));
        }
    }
}
