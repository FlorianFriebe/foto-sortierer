//! Vollansicht (C35): nur das Foto. Was die Leisten könnten, geht weiter mit Gesten und Tasten.
//!
//! Hier liegen der kleine Knopf, der kurz erscheint, wenn sich die Maus bewegt, der Mauszeiger,
//! der über dem Foto verschwindet, und der Weg der Vorschauleiste hinaus und herein. Kopfzeile
//! und untere Leiste gleiten selbst weg, das Foto wächst in [`super::Flaechen`].

use egui::{
    Color32, CursorIcon, Id, Rect, Role, Sense, Ui, Vec2, WidgetInfo,
    emath::TSTransform,
    layers::{PaintList, ShapeIdx},
    pos2, vec2,
};
use kern::{befehl::Befehl, zustand::Werkzeug};

use super::{karte, vorschau};
use crate::{
    Aussehen,
    ansicht::{Blatt, an},
    bewegung::{Bewegung, Uebergang, bewegt},
    farben::rund,
    kennung::{self, Merkmal, melden},
    symbole::Symbol,
    tasten::Aktion,
    teile::{Bild, Stand, fokusring, taster_mit},
};

const GROESSE: f32 = 34.0;
/// Abstand des Knopfs oben und rechts
const RAND: f32 = 18.0;
const SYMBOL: f32 = 17.0;
const ECKEN: f32 = 10.0;
const DECKKRAFT: f32 = 0.8;
/// So lange nach der letzten Bewegung bleiben Knopf und Mauszeiger zu sehen (Sekunden).
const RUHE: f64 = 1.6;
/// Ab so viel Wischen weicht der Knopf dem Foto.
const GEWISCHT: f32 = 0.03;
/// So weit rutscht die Vorschauleiste, während sie verblasst.
const HINUNTER: f32 = 16.0;

#[derive(Clone, Copy)]
struct Merk {
    /// Bild, in dem die Vollansicht zuletzt offen war
    bild: u64,
    /// bis dahin gilt die Maus als bewegt
    regt_bis: f64,
    deckkraft: Bewegung<f32>,
}

fn gemerkt() -> Id {
    Id::unique("aussuchen::voll")
}

/// Platz: das ganze Fenster.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let ctx = ui.ctx().clone();
    let jetzt = ctx.input(|i| i.time);
    let bild = ctx.cumulative_pass_nr();
    let alt = ctx.data(|d| d.get_temp::<Merk>(gemerkt()));
    let mut merk = alt.filter(|m| m.bild + 1 >= bild).unwrap_or(Merk {
        bild,
        regt_bis: f64::NEG_INFINITY,
        deckkraft: Bewegung::bei(0.0),
    });
    merk.bild = bild;
    if ctx.input(|i| i.pointer.delta() != Vec2::ZERO) {
        merk.regt_bis = jetzt + RUHE;
    }
    let regt = jetzt < merk.regt_bis;
    if regt {
        ctx.request_repaint_after_secs((merk.regt_bis - jetzt) as f32);
    } else {
        zeiger_verbergen(ui, blatt);
    }
    merk.knopf(ui, blatt, regt, jetzt);
    ctx.data_mut(|d| d.insert_temp(gemerkt(), merk));
}

/// Über dem Foto stört der Zeiger. Beim Zuschneiden und auf dem Text zeigt er, was sich greifen lässt.
fn zeiger_verbergen(ui: &Ui, blatt: &Blatt<'_>) {
    let z = blatt.z;
    let nur_foto = match ui.output(|o| o.cursor_icon) {
        CursorIcon::Grab | CursorIcon::Grabbing => true,
        CursorIcon::Move => z.original && z.werkzeug == Some(Werkzeug::Zuschnitt),
        _ => false,
    };
    if nur_foto {
        ui.ctx().set_cursor_icon(CursorIcon::None);
    }
}

impl Merk {
    fn knopf(&mut self, ui: &Ui, blatt: &mut Blatt<'_>, regt: bool, jetzt: f64) {
        let ctx = ui.ctx();
        let id = gemerkt().with("knopf");
        let ecke = ui.max_rect().right_top() + vec2(-RAND, RAND);
        let lage = Rect::from_min_size(pos2(ecke.x - GROESSE, ecke.y), Vec2::splat(GROESSE));
        let name = match Aktion::Vollansicht.hinweis(&blatt.z.einstellungen) {
            Some(taste) => format!("Vollansicht ({taste})"),
            None => "Vollansicht".to_owned(),
        };
        let info = WidgetInfo::labeled(Role::Button, true, &name);

        // Ohne Maus holt ihn Tab hervor
        let gewaehlt = ctx
            .read_response(id)
            .is_some_and(|antwort| Stand::von(ctx, &antwort).tastatur);
        let da = gewaehlt || (regt && karte::gewischt(ctx).abs() <= GEWISCHT);
        let ziel = match () {
            () if gewaehlt => 1.0,
            () if da => DECKKRAFT,
            () => 0.0,
        };
        let takt = Aussehen::von(ctx).takt;
        self.deckkraft.nach(ziel, jetzt, Uebergang::Symbol, &takt);
        if self.deckkraft.laeuft(jetzt) {
            ctx.request_repaint();
        }
        if da {
            let antwort = taster_mit(ui, id, "voll", lage, Sense::click(), info);
            if antwort.on_hover_text(name).clicked() {
                blatt.befehl(Befehl::Vollansicht(false));
            }
        } else {
            // Unsichtbar nimmt er dem Foto keinen Griff weg
            let antwort = ui.interact(lage, id, Sense::FOCUSABLE);
            antwort.widget_info(|| info.clone());
        }

        let deckkraft = self.deckkraft.wert(jetzt);
        if deckkraft <= 0.0 {
            return;
        }
        let mut maler = ui.painter().clone();
        maler.multiply_opacity(deckkraft);
        let grund = Color32::from_black_alpha(0x66);
        maler.rect_filled(lage, rund(ECKEN), grund);
        let bild = Bild::Symbol(Symbol::VollansichtAus);
        bild.zeichnen(ui, &maler, lage.center(), SYMBOL, Color32::WHITE);
        melden(ctx, || Merkmal::neu("voll", lage).grund(grund).ecken(ECKEN));
        if gewaehlt {
            fokusring(ui, lage, ECKEN, 2.0);
        }
    }
}

/// Zeichnet die Vorschauleiste, auch noch auf ihrem Weg hinaus. Jedes Bild aufrufen, damit sie
/// nach einem Werkzeug nicht noch einmal hinausgleitet.
pub(super) fn vorschauleiste(ui: &mut Ui, platz: Rect, blatt: &mut Blatt<'_>) {
    let (z, ctx) = (blatt.z, ui.ctx().clone());
    let ziel = if z.vollansicht { 1.0 } else { 0.0 };
    let id = Id::unique("vorschau::weg");
    let weg: f32 = bewegt(&ctx, id, ziel, Uebergang::WerkzeugOeffnen);
    if weg >= 1.0 || z.werkzeug.is_some() {
        return;
    }
    let ebene = ui.layer_id();
    let ab = ctx.graphics(|g| g.get(ebene).map_or(ShapeIdx(0), PaintList::next_idx));
    let ab_kennung = kennung::stelle(&ctx);
    ui.scope(|ui| {
        ui.multiply_opacity(1.0 - weg);
        if z.vollansicht {
            ui.disable();
        }
        an(ui, platz, blatt, vorschau::zeichnen);
    });
    if weg > 0.0 {
        let form = TSTransform::from_translation(vec2(0.0, HINUNTER * weg));
        ctx.graphics_mut(|g| {
            let liste = g.entry(ebene);
            liste.transform_range(ab, liste.next_idx(), form);
        });
        kennung::verwandeln(&ctx, ab_kennung, form);
    }
}
