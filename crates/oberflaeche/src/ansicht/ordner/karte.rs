//! Karte mit vier Reitern (B22): Auswahl, Rahmen, Ablage, Qualität.
//!
//! Die Reiter stehen fest, der Inhalt darunter rollt, wenn der Platz nicht reicht.

use egui::{
    Align, Color32, Context, Frame, Id, Margin, Rect, Response, Role, ScrollArea, Sense, Ui,
    UiBuilder, WidgetInfo, pos2, text_edit::TextEditState, vec2,
};
use kern::auswahl::AuswahlId;

use super::{ablage, auswahl, qualitaet, rahmen};
use crate::{
    Aussehen,
    ansicht::Blatt,
    bewegung::{Bewegung, Uebergang, bewegt},
    farben::{Farben, Platzhalter, Tiefe, flaeche, rund, schatten},
    kennung::{Merkmal, melden},
    schrift::{GRUND, KLEIN, Schnitt},
    symbole::Symbol,
    teile::{self, Bild, Schrift, Stand, fokusring, taster_mit, vergroessert},
};

/// Welcher Reiter offen ist. Das weiß nur die Oberfläche.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reiter {
    #[default]
    Auswahl,
    Rahmen,
    Ablage,
    Qualitaet,
}

const REITER: [(Reiter, &str, &str, Symbol); 4] = [
    (Reiter::Auswahl, "gtab:auswahl", "Auswahl", Symbol::Ziel),
    (Reiter::Rahmen, "gtab:bild", "Rahmen", Symbol::Rahmen),
    (Reiter::Ablage, "gtab:ablage", "Ablage", Symbol::OrdnerOffen),
    (
        Reiter::Qualitaet,
        "gtab:quali",
        "Qualität",
        Symbol::Qualitaet,
    ),
];

const ECKEN: f32 = 22.0;
/// Zwischen dem Rand der Karte und den Reitern
const RAND: f32 = 16.0;
/// Höhe der Reiter samt ihrem Rand
const LEISTE: f32 = 56.0;
const LEISTENRAND: f32 = 3.0;
/// Rückt den Inhalt gegenüber den Reitern ein. Darin liegen auch die Ringe der Tastatur.
const EINZUG: f32 = 4.0;
/// Zwischen den Gruppen eines Reiters, auch über der ersten
pub(super) const GRUPPE: f32 = 20.0;
/// Zwischen den Teilen einer Gruppe
pub(super) const LUECKE: f32 = 8.0;
/// So weit kommt der Inhalt je Reiter von der Seite
const WEG: f32 = 26.0;

/// Der Wechsel von einem Reiter zum nächsten.
#[derive(Clone, Copy)]
struct Wechsel {
    /// Höhe der Karte, als er begann
    von: f32,
    /// Lage des neuen Inhalts, als er begann
    seite: f32,
    weg: Bewegung<f32>,
}

#[derive(Clone, Default)]
struct Gemerkt {
    reiter: Reiter,
    /// zuletzt gezeigte Höhe
    hoehe: f32,
    wechsel: Option<Wechsel>,
    /// Der Reiter ist zum ersten Mal zu sehen und beginnt oben
    frisch: bool,
    /// Zu dieser Auswahl gehört, was in den Feldern getippt ist
    auswahl: Option<AuswahlId>,
}

fn platz() -> Id {
    Id::unique("ordner::reiter")
}

/// Öffnet den Reiter „Ablage“ und wählt dort den Knopf für den Zielordner.
pub(crate) fn zum_zielordner(ctx: &Context) {
    ctx.data_mut(|d| {
        let stand = d.get_temp_mut_or_default::<Gemerkt>(platz());
        stand.frisch = stand.reiter != Reiter::Ablage;
        stand.reiter = Reiter::Ablage;
        stand.wechsel = None;
    });
    danach_waehlen(ctx, "zort");
}

/// Steht dort gerade, was mit dem Zielordner los ist?
pub(crate) fn zeigt_ablage(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<Gemerkt>(platz()))
        .is_some_and(|stand| stand.reiter == Reiter::Ablage)
}

fn vorgemerkt() -> Id {
    Id::unique("ordner::karte::fokus")
}

/// Wählt ein Bauteil im nächsten Bild. Sofort ginge es schief: Der Klick gälte für das neue als
/// Klick daneben, und Enter drückte es gleich mit.
pub(super) fn danach_waehlen(ctx: &Context, teil: &str) {
    let wunsch = (ctx.cumulative_pass_nr(), teil.to_owned());
    ctx.data_mut(|d| d.insert_temp(vorgemerkt(), wunsch));
    ctx.request_repaint();
}

fn vorgemerktes_waehlen(ctx: &Context) {
    let wunsch: Option<(u64, String)> = ctx.data(|d| d.get_temp(vorgemerkt()));
    if let Some((bild, teil)) = wunsch
        && bild != ctx.cumulative_pass_nr()
    {
        ctx.data_mut(|d| d.remove::<(u64, String)>(vorgemerkt()));
        ctx.memory_mut(|m| m.request_focus(teile::id(&teil)));
    }
}

/// Platz: rechts, 392 breit. So hoch wie der Inhalt, höchstens `ui.max_rect()`.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let ctx = ui.ctx().clone();
    let Aussehen { farben, takt, .. } = Aussehen::von(&ctx);
    let jetzt = ctx.input(|i| i.time);
    let ganz = ui.max_rect();
    let mut stand: Gemerkt = ctx.data(|d| d.get_temp(platz())).unwrap_or_default();
    vorgemerktes_waehlen(&ctx);
    let auswahl = blatt.z.aktiv().map(|a| &a.id);
    if stand.auswahl.as_ref() != auswahl {
        auswahl::vergessen(&ctx);
        rahmen::vergessen(&ctx);
        ablage::vergessen(&ctx);
        if blatt.z.entwurf.is_some() {
            // Eine neue Auswahl beginnt wieder beim ersten Reiter
            stand = Gemerkt::default();
        }
        stand.auswahl = auswahl.cloned();
    }

    // Wie hoch die Karte wird, steht erst nach dem Inhalt fest
    let hinten = Platzhalter::neu(ui.painter());
    let leiste = Rect::from_min_size(
        ganz.min + vec2(RAND, RAND),
        vec2(ganz.width() - 2.0 * RAND, LEISTE),
    );
    let neu = reiterleiste(ui, leiste, stand.reiter, &farben);
    if neu.is_some() && ctx.text_edit_focused() {
        // Der alte Inhalt kommt noch einmal dran. So erfährt ein Feld, dass es verlassen ist,
        // und übernimmt oder verwirft, was darin getippt wurde.
        ctx.memory_mut(|m| {
            if let Some(feld) = m.focused() {
                m.surrender_focus(feld);
            }
        });
    }
    stand.wechsel = stand.wechsel.filter(|w| w.weg.laeuft(jetzt));
    let da = stand.wechsel.map_or(1.0, |w| w.weg.wert(jetzt));

    // Rechts reicht der Platz bis fast an den Rand, dort liegt der Rollbalken
    let mut fenster = Rect::from_min_max(
        leiste.left_bottom(),
        pos2(ganz.right() - EINZUG, ganz.bottom() - RAND),
    );
    fenster.max.y = fenster.max.y.max(fenster.min.y);
    let mut sichtbar = fenster;
    let mut lage = fenster;
    if let Some(wechsel) = stand.wechsel {
        sichtbar.max.y = (ganz.top() + stand.hoehe - RAND).clamp(fenster.min.y, fenster.max.y);
        lage = lage.translate(vec2(wechsel.seite * (1.0 - da), 0.0));
        ctx.request_repaint();
    }
    let mut innen = ui.new_child(UiBuilder::new().max_rect(lage).id_salt("inhalt"));
    innen.set_clip_rect(ui.clip_rect().intersect(sichtbar));
    innen.set_opacity(da.clamp(0.0, 1.0));
    // Der Inhalt endet glatt, ohne den Verlauf von egui
    innen.spacing_mut().scroll.fade.strength = 0.0;
    let mut rollen = ScrollArea::vertical()
        .id_salt(("reiter", stand.reiter as u8))
        .auto_shrink([false, true])
        .max_height(fenster.height());
    if std::mem::take(&mut stand.frisch) {
        rollen = rollen.vertical_scroll_offset(0.0);
    }
    let gerollt = rollen.show(&mut innen, |ui| {
        let rand = Margin {
            left: EINZUG as i8,
            right: 0,
            top: GRUPPE as i8,
            bottom: EINZUG as i8,
        };
        Frame::NONE.inner_margin(rand).show(ui, |ui| {
            ui.set_width(leiste.width() - 2.0 * EINZUG);
            ui.spacing_mut().item_spacing = vec2(LUECKE, 0.0);
            match stand.reiter {
                Reiter::Auswahl => auswahl::zeichnen(ui, blatt),
                Reiter::Rahmen => rahmen::zeichnen(ui, blatt),
                Reiter::Ablage => ablage::zeichnen(ui, blatt),
                Reiter::Qualitaet => qualitaet::zeichnen(ui, blatt),
            }
        });
    });

    let ziel = RAND + LEISTE + gerollt.content_size.y + RAND;
    let ziel = ziel.min(ganz.height());
    stand.hoehe = stand
        .wechsel
        .map_or(ziel, |w| w.von + (ziel - w.von) * da)
        .min(ganz.height());
    let karte = ganz.with_max_y(ganz.top() + stand.hoehe);
    let grund = farben.flaeche;
    hinten.flaeche(ui.painter(), karte, ECKEN, grund, Tiefe::Schwebend, &farben);
    melden(&ctx, || {
        Merkmal::neu("karteR", karte).grund(grund).ecken(ECKEN)
    });
    ui.advance_cursor_after_rect(karte);
    if let Some(neu) = neu {
        let um = neu as i8 - stand.reiter as i8;
        let mut weg = Bewegung::bei(0.0);
        weg.nach(1.0, jetzt, Uebergang::AufklappenAuf, &takt);
        stand.wechsel = Some(Wechsel {
            von: stand.hoehe,
            seite: f32::from(um) * WEG,
            weg,
        });
        stand.reiter = neu;
        stand.frisch = true;
        ctx.request_repaint();
    }
    ctx.data_mut(|d| d.insert_temp(platz(), stand));
}

/// Gibt den Reiter zurück, der gerade neu gewählt wurde.
fn reiterleiste(ui: &Ui, lage: Rect, offen: Reiter, farben: &Farben) -> Option<Reiter> {
    let ctx = ui.ctx();
    let maler = ui.painter();
    flaeche(maler, lage, 12.0, farben.hoch, Tiefe::Vertieft, farben);
    melden(ctx, || {
        Merkmal::neu("tabs2", lage).grund(farben.hoch).ecken(12.0)
    });
    let innen = lage.shrink(LEISTENRAND);
    let breite = innen.width() / REITER.len() as f32;
    let feld = |nr: f32| {
        let links = innen.left() + nr * breite;
        Rect::from_min_size(pos2(links, innen.top()), vec2(breite, innen.height()))
    };
    let ziel = f32::from(offen as u8);
    let gleitend = feld(bewegt(ctx, teile::id("gtab"), ziel, Uebergang::Umschalten));
    let dunkel = Color32::from_black_alpha(0x30);
    schatten(maler, gleitend, 9.0, [0.0, 1.0], 3.0, 0.0, dunkel);
    maler.rect_filled(gleitend, rund(9.0), farben.wahl);
    melden(ctx, || {
        Merkmal::neu("m", feld(ziel)).grund(farben.wahl).ecken(9.0)
    });

    let mut neu = None;
    for (reiter, teil, text, symbol) in REITER {
        let lage = feld(f32::from(reiter as u8));
        let hier = reiter == offen;
        let info = WidgetInfo::selected(Role::Tab, ui.is_enabled(), hier, text);
        let antwort = taster_mit(ui, teile::id(teil), teil, lage, Sense::click(), info);
        melden(ctx, || Merkmal::neu(teil, lage));
        let (bild, schnitt, farbe) = if hier {
            (Bild::Voll(symbol), Schnitt::Halbfett, farben.text)
        } else {
            (Bild::Symbol(symbol), Schnitt::Mittel, farben.leise)
        };
        let oben = lage.top() + 5.8;
        let mitte = pos2(lage.center().x, oben + 10.0);
        bild.zeichnen(ui, maler, mitte, 20.0, farbe);
        let zeile = Rect::from_min_size(pos2(lage.left(), oben + 21.0), vec2(breite, 17.4));
        let schrift = Schrift::neu(KLEIN, schnitt, farbe);
        schrift.schreiben(ui, maler, zeile, Align::Center, text);
        if Stand::von(ctx, &antwort).tastatur {
            fokusring(ui, lage, 9.0, 2.0);
        }
        if antwort.clicked() && !hier {
            neu = Some(reiter);
        }
    }
    neu
}

/// Vor jedem Feld: Strg+Z nimmt nur zurück, was seit dem Betreten getippt wurde. Bis zum nächsten
/// Mal kann sich der Wert anders geändert haben, dann käme ein alter wieder.
pub(super) fn verlauf_beginnen(ctx: &Context, teil: &str) {
    let feld = teile::id(teil);
    if ctx.memory(|m| m.has_focus(feld)) {
        return;
    }
    if let Some(mut stand) = TextEditState::load(ctx, feld) {
        stand.clear_undoer();
        stand.store(ctx, feld);
    }
}

/// Leert den Speicher eines Felds samt Strg+Z, weil es ab jetzt etwas anderes bearbeitet.
pub(super) fn feld_vergessen(ctx: &Context, teil: &str) {
    let feld = teile::id(teil);
    ctx.memory_mut(|m| m.surrender_focus(feld));
    ctx.data_mut(|d| d.remove::<String>(feld.with("getippt")));
    TextEditState::default().store(ctx, feld);
}

/// Name einer Gruppe, darunter folgt ihr Inhalt.
pub(super) fn ueberschrift(ui: &mut Ui, text: &str) {
    let farben = Aussehen::von(ui.ctx()).farben;
    let (_, lage) = ui.allocate_space(vec2(ui.available_width(), 20.3));
    let schrift = Schrift::neu(GRUND, Schnitt::Mittel, farben.text);
    schrift.schreiben(ui, ui.painter(), lage, Align::Min, text);
    ui.add_space(LUECKE);
}

/// Liegt etwas ganz unterhalb des Fensters, muss es niemand zeichnen.
pub(super) fn unter_dem_fenster(ui: &Ui, lage: Rect) -> bool {
    lage.top() > ui.ctx().content_rect().bottom()
}

/// Leiser Satz über mehrere Zeilen, auf Wunsch mit einem Zeichen davor.
pub(super) fn satz(ui: &mut Ui, zeichen: Option<(Symbol, Color32)>, text: &str) {
    const ZEICHEN: f32 = 20.0;
    let farben = Aussehen::von(ui.ctx()).farben;
    let breite = ui.available_width();
    let links = zeichen.map_or(0.0, |_| ZEICHEN + 8.0);
    let schrift = Schrift::neu(GRUND, Schnitt::Normal, farben.leise);
    let zeilen = schrift.zeilen(ui, text, breite - links, usize::MAX);
    let (_, lage) = ui.allocate_space(vec2(breite, zeilen.size().y));
    if unter_dem_fenster(ui, lage) {
        return;
    }
    let maler = ui.painter();
    if let Some((symbol, farbe)) = zeichen {
        let mitte = lage.left_top() + vec2(ZEICHEN / 2.0, ZEICHEN / 2.0);
        Bild::Voll(symbol).zeichnen(ui, maler, mitte, ZEICHEN, farbe);
    }
    schrift.setzen(ui, maler, lage.left_top() + vec2(links, 0.0), zeilen, text);
}

/// Zeichnet etwas auf eine Auswahlkarte. Beim Drücken geht es mit.
pub(super) fn auf_karte(ui: &Ui, karte: &Response, inhalt: impl FnOnce(&Ui)) {
    let gedrueckt = Stand::von(ui.ctx(), karte).gedrueckt;
    let faktor = bewegt(
        ui.ctx(),
        karte.id.with("groesse"),
        if gedrueckt { 0.97 } else { 1.0 },
        Uebergang::Druecken,
    );
    vergroessert(ui, karte.rect.center(), faktor, inhalt);
}

/// Letzter Teil einer Gruppe, der nach unten auf- und wieder zugeht.
/// Zurück kommt seine Fläche, sobald er ganz offen ist.
pub(super) fn klapp(
    ui: &mut Ui,
    teil: &str,
    offen: bool,
    inhalt: impl FnOnce(&mut Ui),
) -> Option<Rect> {
    // Der Abstand bleibt auch, wenn er zu ist
    ui.add_space(LUECKE);
    let ctx = ui.ctx().clone();
    let id = Id::unique(("ordner::klapp", teil));
    let ziel = if offen { 1.0 } else { 0.0 };
    let auf: f32 = bewegt(&ctx, id.with("auf"), ziel, Uebergang::WerkzeugOeffnen);
    if !offen && auf <= 0.0 {
        return None;
    }
    let merker = id.with("hoehe");
    let zuletzt: f32 = ctx.data(|d| d.get_temp(merker)).unwrap_or(0.0);
    let breite = ui.available_width();
    let lage = Rect::from_min_size(ui.cursor().min, vec2(breite, zuletzt));
    let mut innen = ui.new_child(UiBuilder::new().max_rect(lage).id_salt(teil));
    if auf < 1.0 {
        let zu_sehen = lage.with_max_y(lage.top() + zuletzt * auf);
        innen.set_clip_rect(ui.clip_rect().intersect(zu_sehen));
        if !offen {
            innen.disable();
        }
        innen.set_opacity(auf);
    }
    inhalt(&mut innen);
    let hoehe = innen.min_rect().height();
    ctx.data_mut(|d| d.insert_temp(merker, hoehe));
    let (_, belegt) = ui.allocate_space(vec2(breite, hoehe * auf));
    (offen && auf >= 1.0).then_some(belegt)
}
