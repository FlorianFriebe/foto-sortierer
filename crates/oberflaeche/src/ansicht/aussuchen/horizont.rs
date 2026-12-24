//! Horizont auf dem Foto zeichnen (C30): eine Linie ziehen, danach liegt sie waagerecht.
//!
//! Den Winkel rechnet `kern::zuschnitt`, gedreht wird mit [`Befehl::HorizontGezogen`].

use egui::{
    Align, Color32, Context, CursorIcon, Id, PointerButton, Pos2, Rect, Role, Sense, Stroke, Ui,
    WidgetInfo, pos2, vec2,
};
use kern::{
    auswahl::FotoId,
    befehl::Befehl,
    zuschnitt::{neigung, winkel},
};

use super::Flaechen;
use crate::{
    Aussehen,
    ansicht::Blatt,
    kennung::{Merkmal, kennung, melden},
    schrift::{NEBEN, Schnitt},
    teile::{Schrift, fertig},
};

/// Strich und Lücke der Linie
const STRICH: [f32; 2] = [7.0, 5.0];
/// So lange blendet die Linie nach dem Loslassen aus (Millisekunden).
const AUSBLENDEN: f32 = 260.0;
/// Schwarz um jeden Strich, so dicht wie in der Vorlage. egui zeichnet Weiches anders als ein Browser.
const SCHATTEN: u8 = 110;
/// Rand der Punkte. Er bleibt bei jedem Akzent grün, denn er liegt auf dem Foto.
const PUNKTRAND: Color32 = Color32::from_rgb(0x18, 0x74, 0x4a);
/// 80 % Schwarz hinter dem Winkel
const SCHILD: Color32 = Color32::from_black_alpha(204);

/// Die Linie, die gerade gezogen wird oder noch ausblendet.
#[derive(Clone, Debug)]
struct Linie {
    foto: FotoId,
    von: Pos2,
    bis: Pos2,
    /// Seit wann sie losgelassen ist
    los: Option<f64>,
}

/// Platz: das Foto auf der Bühne.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let ctx = ui.ctx().clone();
    let z = blatt.z;
    let platz = Id::unique("aussuchen::horizont");
    let mut linie: Option<Linie> = ctx.data(|d| d.get_temp(platz));
    linie.take_if(|l| Some(&l.foto) != z.aktuell());

    let jetzt = ctx.input(|i| i.time);
    // Im unbearbeiteten Foto läge die Linie anders als im fertigen Bild
    let gezogen = if z.horizont && !z.original && z.einstellungen_offen.is_none() {
        ziehen(ui, z.aktuell(), &mut linie)
    } else {
        Zug::Abgebrochen
    };
    if let Some(l) = linie.as_mut().filter(|l| l.los.is_none())
        && gezogen != Zug::Laeuft
    {
        l.los = Some(jetzt);
        if gezogen == Zug::Fertig
            && let Some(grad) = neigung(l.von.into(), l.bis.into())
        {
            blatt.befehl(Befehl::HorizontGezogen(grad));
        }
    }

    let dauer = Aussehen::von(&ctx).takt.sekunden(AUSBLENDEN);
    let deckkraft = |l: &Linie| match l.los {
        Some(los) if jetzt >= los + dauer => 0.0,
        Some(los) => 1.0 - ((jetzt - los) / dauer) as f32,
        None => 1.0,
    };
    linie.take_if(|l| deckkraft(l) <= 0.0);
    if let Some(l) = &linie {
        if l.los.is_some() {
            ctx.request_repaint();
        }
        let fenster = ctx.content_rect();
        let leiste = Flaechen::neu(z, fenster).leiste;
        let frei = fenster.with_max_y(leiste.top()).shrink(4.0);
        malen(ui, l, deckkraft(l), frei);
    }
    ctx.data_mut(|d| match linie {
        Some(linie) => {
            d.insert_temp(platz, linie);
        }
        None => d.remove::<Linie>(platz),
    });
}

/// Was der Zeiger mit der Linie macht.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Zug {
    Laeuft,
    Fertig,
    Abgebrochen,
}

fn ziehen(ui: &Ui, foto: Option<&FotoId>, linie: &mut Option<Linie>) -> Zug {
    let ctx = ui.ctx();
    let name = "Linie entlang des Horizonts ziehen. Ohne Maus geht es mit „Begradigen“";
    let id = Id::unique("horizontlinie");
    let antwort = ui.interact(ui.max_rect(), id, Sense::DRAG);
    antwort.widget_info(|| WidgetInfo::labeled(Role::Group, true, name));
    kennung(ctx, &antwort, "horizontlinie", name);
    if antwort.hovered() || antwort.dragged() {
        ctx.set_cursor_icon(CursorIcon::Crosshair);
    }

    let zeiger = antwort.interact_pointer_pos();
    if antwort.drag_started_by(PointerButton::Primary)
        && let Some((foto, bis)) = foto.zip(zeiger)
    {
        *linie = Some(Linie {
            foto: foto.clone(),
            von: anfang(ctx).unwrap_or(bis),
            bis,
            los: None,
        });
    }
    if let Some((linie, bis)) = linie.as_mut().filter(|l| l.los.is_none()).zip(zeiger) {
        linie.bis = bis;
    }
    match () {
        // Ein zweiter Finger will zoomen
        () if ctx.multi_touch().is_some() => Zug::Abgebrochen,
        // Esc beendet den Zug auch, aber ohne loszulassen
        () if antwort.drag_stopped() && ctx.input(|i| i.pointer.primary_released()) => Zug::Fertig,
        () if antwort.dragged() => Zug::Laeuft,
        () => Zug::Abgebrochen,
    }
}

/// Wo der Zeiger gedrückt wurde. Bei schnellen Zügen ist er im selben Bild schon weiter.
fn anfang(ctx: &Context) -> Option<Pos2> {
    ctx.input(|i| i.pointer.press_origin())
}

/// `frei` ist der Teil des Fensters, in dem nichts über dem Winkel liegt.
fn malen(ui: &Ui, linie: &Linie, deckkraft: f32, frei: Rect) {
    let maler = ui.painter();
    let blass = |farbe: Color32| farbe.gamma_multiply(deckkraft);
    // Weicher Schatten um jeden Strich, damit er auch auf hellem Himmel zu sehen ist
    let weg = linie.bis - linie.von;
    let mut ab = 0.0;
    while ab < weg.length() {
        let lang = STRICH[0].min(weg.length() - ab);
        let mitte = linie.von + weg.normalized() * (ab + lang / 2.0);
        let strich = Rect::from_center_size(mitte, vec2(lang, 2.5));
        let grad = weg.angle().to_degrees();
        let dunkel = blass(Color32::from_black_alpha(SCHATTEN));
        fertig::schatten(maler, strich, 0.0, grad, (0.0, 4.0, 1.5), dunkel);
        fertig::flaeche(maler, strich, 0.0, grad, blass(Color32::WHITE));
        ab += STRICH[0] + STRICH[1];
    }
    for punkt in [linie.von, linie.bis] {
        // egui legt den Rand außen an, in der Vorlage liegt er mittig auf 5
        let rand = Stroke::new(3.0, blass(PUNKTRAND));
        maler.circle(punkt, 3.5, blass(Color32::WHITE), rand);
    }
    let ctx = ui.ctx();
    melden(ctx, || Merkmal::neu("symbol", ctx.content_rect()));

    let grad = winkel(linie.von.into(), linie.bis.into()).abs();
    let text = format!("{grad:.1}°").replace('.', ",");
    let schrift = |farbe| Schrift::neu(NEBEN, Schnitt::Halbfett, farbe);
    let groesse = vec2(schrift(Color32::WHITE).breite(ui, &text) + 18.0, 24.8);
    let oben = pos2(linie.bis.x - groesse.x / 2.0, linie.bis.y - 34.0);
    let ecke = oben.clamp(frei.min, (frei.max - groesse).max(frei.min));
    let schild = Rect::from_min_size(ecke, groesse);
    maler.rect_filled(schild, 8.0, blass(SCHILD));
    let satz = schrift(blass(Color32::WHITE)).zeile(ui, &text, groesse.x);
    let frei = groesse - satz.size();
    let an = schild.min + vec2(frei.x * Align::Center.to_factor(), frei.y / 2.0);
    schrift(blass(Color32::WHITE)).malen(ui, maler, an, satz);
    melden(ctx, || {
        let merkmal = Merkmal::neu("SPAN", schild).grund(SCHILD).ecken(8.0);
        schrift(Color32::WHITE).nennen(merkmal, &text)
    });
}
