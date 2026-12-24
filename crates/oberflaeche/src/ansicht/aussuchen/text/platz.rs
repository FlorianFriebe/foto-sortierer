//! Spalte „Platz“ und das Verschieben auf dem Foto (C33).

use egui::{
    Color32, Context, CursorIcon, Id, Pos2, Rect, Response, Role, Sense, Shape, Stroke, Ui, Vec2,
    WidgetInfo,
    emath::Rot2,
    epaint::{RectShape, StrokeKind::Outside},
    pos2, vec2,
};
use kern::{
    auswahl::{FotoId, TextStil, Umbruch},
    befehl::Befehl,
    zustand::Zustand,
};

use super::{LUECKE, REIHE, TITEL, gesetzt, stil, textplatz, ueberschrift};
use crate::{
    Aussehen,
    ansicht::Blatt,
    bewegung::{Uebergang, bewegt},
    farben::{rund, schatten},
    kennung::{Merkmal, melden},
    teile::{Stand, fokusring, gefaerbt, id, taster_mit},
};

// ---- Die neun Plätze ----

const PLAETZE: [(&str, [f32; 2], &str); 9] = [
    ("tp:0/0", [0.0, 0.0], "Oben links"),
    ("tp:0.5/0", [0.5, 0.0], "Oben mittig"),
    ("tp:1/0", [1.0, 0.0], "Oben rechts"),
    ("tp:0/0.5", [0.0, 0.5], "Mitte links"),
    ("tp:0.5/0.5", [0.5, 0.5], "Mitte mittig"),
    ("tp:1/0.5", [1.0, 0.5], "Mitte rechts"),
    ("tp:0/1", [0.0, 1.0], "Unten links"),
    ("tp:0.5/1", [0.5, 1.0], "Unten mittig"),
    ("tp:1/1", [1.0, 1.0], "Unten rechts"),
];

/// Platz: die fünfte Spalte.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let Some(jetzt) = textplatz(blatt.z) else {
        return;
    };
    ueberschrift(ui, "Platz");
    let farben = Aussehen::von(ui.ctx()).farben;
    let spalte = ui.max_rect();
    let feld = Rect::from_min_size(
        spalte.min + vec2(0.0, TITEL + LUECKE),
        vec2(spalte.width(), 3.0 * REIHE + 2.0 * LUECKE),
    );
    ui.painter().rect_filled(feld, rund(12.0), farben.flaeche);
    melden(ui.ctx(), || {
        Merkmal::neu("tpg", feld).grund(farben.flaeche).ecken(12.0)
    });
    let innen = feld.shrink(3.0);
    let groesse = innen.size() / 3.0;
    for (i, (teil, platz, name)) in PLAETZE.into_iter().enumerate() {
        let stelle = vec2((i % 3) as f32, (i / 3) as f32) * groesse;
        let lage = Rect::from_min_size(innen.min + stelle, groesse);
        if einer(ui, teil, lage, name, jetzt == platz) {
            blatt.befehl(Befehl::TextplatzSetzen(platz));
        }
    }
}

/// Einer der neun Plätze. `true`, wenn er angeklickt wurde.
fn einer(ui: &Ui, teil: &str, lage: Rect, name: &str, an: bool) -> bool {
    let farben = Aussehen::von(ui.ctx()).farben;
    let info = WidgetInfo::selected(Role::Button, ui.is_enabled(), an, name);
    let antwort = taster_mit(ui, id(teil), teil, lage, Sense::click(), info);
    let stand = Stand::von(ui.ctx(), &antwort);
    let grund = stand.ueberfahren.then_some(farben.druck);
    let maler = ui.painter();
    let jetzt = gefaerbt(ui.ctx(), antwort.id, grund.unwrap_or(Color32::TRANSPARENT));
    maler.rect_filled(lage, rund(9.0), jetzt);
    let (groesse, farbe) = if an {
        (vec2(20.0, 8.0), farben.akz)
    } else {
        (vec2(6.0, 6.0), farben.leise)
    };
    let marke = |groesse| Rect::from_center_size(lage.center(), groesse);
    let waechst = |was, ziel| {
        let id = antwort.id.with(was);
        bewegt(ui.ctx(), id, ziel, Uebergang::Umschalten)
    };
    let gezeigt = vec2(waechst("breite", groesse.x), waechst("hoehe", groesse.y));
    let gefaerbt = gefaerbt(ui.ctx(), antwort.id.with("marke"), farbe);
    maler.rect_filled(marke(gezeigt), rund(3.0), gefaerbt);
    melden(ui.ctx(), || Merkmal {
        grund,
        ..Merkmal::neu(teil, lage).ecken(9.0)
    });
    melden(ui.ctx(), || {
        Merkmal::neu("form", marke(groesse)).grund(farbe).ecken(3.0)
    });
    if stand.tastatur {
        fokusring(ui, lage, 9.0, 0.0);
    }
    let geklickt = antwort.clicked();
    antwort.on_hover_text(format!("{name}. Oder zieh den Text direkt auf dem Foto."));
    geklickt
}

// ---- Auf dem Foto ----

/// So nah an Rand oder Mitte rastet der Text ein, in Punkten.
const FANG: f32 = 9.0;
/// Ist weniger Platz frei, lässt sich der Text in dieser Richtung nicht verschieben.
const BEWEGLICH: f32 = 4.0;
const GRIFF: Vec2 = vec2(20.0, 44.0);

/// Das Bild, das vorn liegt, so wie es gerade gezeichnet ist.
#[derive(Clone, Copy)]
struct Vorn {
    /// in welchem Bild des Fensters
    bild: u64,
    lage: Rect,
    /// Grad um die Mitte
    drehung: f32,
}

impl Vorn {
    /// Wohin ein Punkt kommt, wenn das Foto beim Wischen schräg liegt.
    fn ort(&self, punkt: Pos2) -> Pos2 {
        let mitte = self.lage.center();
        mitte + Rot2::from_angle(self.drehung.to_radians()) * (punkt - mitte)
    }

    fn rechteck(&self, lage: Rect, ecken: f32, farbe: Color32) -> RectShape {
        let lage = Rect::from_center_size(self.ort(lage.center()), lage.size());
        RectShape::filled(lage, rund(ecken), farbe).with_angle(self.drehung.to_radians())
    }

    fn feld(&self, [x, y, breite, hoehe]: [f32; 4]) -> Rect {
        let groesse = self.lage.size();
        Rect::from_min_size(
            self.lage.min + vec2(x, y) * groesse,
            vec2(breite, hoehe) * groesse,
        )
    }
}

fn vorn() -> Id {
    Id::unique("text::vorn")
}

/// Die Karte sagt, wo das Bild mit dem Text liegt.
pub(crate) fn vorn_merken(ctx: &Context, lage: Rect, drehung: f32) {
    let bild = ctx.cumulative_pass_nr();
    let gezeichnet = Vorn {
        bild,
        lage,
        drehung,
    };
    ctx.data_mut(|d| d.insert_temp(vorn(), gezeichnet));
}

/// Was die Maus oder ein Finger gerade zieht.
#[derive(Clone, PartialEq)]
struct Zug {
    foto: FotoId,
    beginn: Pos2,
    /// Platz, als es losging
    platz: [f32; 2],
    was: Was,
}

#[derive(Clone, Copy, PartialEq)]
enum Was {
    /// Der ganze Text. So viele Punkte ist er kleiner als das Bild.
    Text { frei: Vec2 },
    /// Eine Seite der Textbox. Beide als Anteil an der Breite des Bildes.
    Seite { rechts: bool, kante: f32, fest: f32 },
}

/// Text ziehen und an den Seiten breiter oder schmaler machen. Nach dem Foto zu zeichnen.
pub fn ziehen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let ctx = ui.ctx().clone();
    let z = blatt.z;
    let vorn = ctx.data(|d| d.get_temp::<Vorn>(vorn()));
    let Some(vorn) = vorn.filter(|v| v.bild == ctx.cumulative_pass_nr()) else {
        return;
    };
    let verhaeltnis = vorn.lage.aspect_ratio();
    let bekannt = z.aktuell().zip(stil(z)).zip(textplatz(z));
    let Some(((foto, stil), platz)) = bekannt else {
        return;
    };
    let Some(satz) = gesetzt(z, foto, verhaeltnis, stil, platz) else {
        return;
    };
    let kasten = vorn.feld(satz.kasten);
    let [links, _, breite, _] = satz.kasten;
    let frei = vorn.lage.size() - kasten.size();

    let name = "Text auf dem Foto, mit den Pfeiltasten verschieben";
    let info = WidgetInfo::labeled(Role::GraphicsObject, true, name);
    let text = fassen(ui, "text-ziehen", kasten, Sense::click_and_drag(), info);
    let ecken = [
        (false, pos2(kasten.left() - 2.0, kasten.center().y)),
        (
            true,
            pos2(kasten.right() + 2.0 - GRIFF.x, kasten.center().y),
        ),
    ];
    let seiten = ecken.map(|(rechts, ecke)| {
        let lage = Rect::from_min_size(ecke - vec2(0.0, GRIFF.y / 2.0), GRIFF);
        let (teil, name) = if rechts {
            ("text-rechts", "Rechte Seite der Textbox ziehen")
        } else {
            ("text-links", "Linke Seite der Textbox ziehen")
        };
        let info = WidgetInfo::labeled(Role::Splitter, true, name);
        let antwort = fassen(ui, teil, lage, Sense::CLICK | Sense::DRAG, info);
        (rechts, lage, antwort)
    });

    let mut gegriffen = None;
    // Beim Loslassen zählt noch, wie weit der Zeiger zuletzt kam
    let gezogen_wird = |a: &Response| a.is_pointer_button_down_on() || a.drag_stopped();
    if gezogen_wird(&text) {
        gegriffen = Some(Was::Text { frei });
    }
    for (rechts, _, antwort) in &seiten {
        if gezogen_wird(antwort) {
            let (l, r) = (links, links + breite);
            let (kante, fest) = if *rechts { (r, l) } else { (l, r) };
            gegriffen = Some(Was::Seite {
                rechts: *rechts,
                kante,
                fest,
            });
        }
    }
    let zug = zug(&ctx, gegriffen, foto, platz);
    let mut linien = [None; 2];
    if let Some((zug, weg)) = &zug
        && *weg != Vec2::ZERO
        && zug.foto == *foto
    {
        match zug.was {
            Was::Text { frei } => {
                let (x, y) = (
                    eingerastet(zug.platz[0], frei.x, weg.x),
                    eingerastet(zug.platz[1], frei.y, weg.y),
                );
                linien = [x.1, y.1];
                platz_setzen(blatt, platz, [x.0, y.0]);
            }
            Was::Seite {
                rechts,
                kante,
                fest,
            } => {
                let kante = kante + weg.x / vorn.lage.width();
                let neu = gezogen(z, foto, verhaeltnis, (rechts, kante, fest), stil, platz);
                if let Some((neuer_stil, neuer_platz)) = neu {
                    if neuer_stil != *stil {
                        blatt.befehl(Befehl::StilSetzen(neuer_stil));
                    }
                    platz_setzen(blatt, platz, neuer_platz);
                }
            }
        }
    }
    tasten(ui, blatt, &text, platz, frei);

    // ---- Zeichnen ----
    let ueber = text.hovered() || seiten.iter().any(|(.., a)| a.hovered());
    if text.hovered() {
        ctx.set_cursor_icon(CursorIcon::Move);
    }
    if seiten.iter().any(|(.., a)| a.hovered()) {
        ctx.set_cursor_icon(CursorIcon::ResizeHorizontal);
    }
    fanglinien(ui, &vorn, linien);
    if ueber || zug.is_some() {
        gestrichelt(ui, &vorn, kasten.shrink(4.0));
    }
    if Stand::von(&ctx, &text).tastatur {
        fokusring(ui, kasten.shrink(4.0), 8.0, 0.0);
    }
    for (_, lage, _) in &seiten {
        let strich = Rect::from_min_size(lage.min + vec2(7.0, 6.0), vec2(6.0, 32.0));
        let maler = ui.painter();
        let dunkel = Color32::from_black_alpha;
        let hier = Rect::from_center_size(vorn.ort(strich.center()), strich.size());
        schatten(maler, hier, 3.0, [0.0, 1.0], 4.0, 0.0, dunkel(0x66));
        let mut form = vorn.rechteck(strich, 3.0, Color32::WHITE);
        (form.stroke, form.stroke_kind) = (Stroke::new(1.0, dunkel(0x77)), Outside);
        maler.add(form);
    }
}

/// Eine Stelle zum Greifen auf dem Foto. Auch ein Klick gehört ihr, sonst bekäme ihn die Karte.
fn fassen(ui: &Ui, teil: &str, lage: Rect, sinn: Sense, info: WidgetInfo) -> Response {
    taster_mit(ui, id(teil), teil, lage, sinn, info)
}

/// Merkt sich, wo es losging, und gibt dazu den Weg seitdem.
fn zug(
    ctx: &Context,
    gegriffen: Option<Was>,
    foto: &FotoId,
    platz: [f32; 2],
) -> Option<(Zug, Vec2)> {
    let merker = Id::unique("text::zug");
    let Some(was) = gegriffen else {
        ctx.data_mut(|d| d.remove::<Zug>(merker));
        return None;
    };
    let zeiger = ctx.input(|i| i.pointer.interact_pos())?;
    let zug = ctx.data_mut(|d| {
        let neu = || Zug {
            foto: foto.clone(),
            beginn: zeiger,
            platz,
            was,
        };
        d.get_temp_mut_or_insert_with(merker, neu).clone()
    });
    let weg = zeiger - zug.beginn;
    Some((zug, weg))
}

fn platz_setzen(blatt: &mut Blatt<'_>, bisher: [f32; 2], neu: [f32; 2]) {
    if neu != bisher {
        blatt.befehl(Befehl::TextplatzSetzen(neu));
    }
}

/// Neuer Anteil in einer Richtung und, wenn er eingerastet ist, wo die Linie steht.
fn eingerastet(anfang: f32, frei: f32, weg: f32) -> (f32, Option<f32>) {
    if frei < BEWEGLICH {
        return (anfang, None);
    }
    let neu = (anfang + weg / frei).clamp(0.0, 1.0);
    let nah = [0.0, 0.5, 1.0]
        .into_iter()
        .find(|stelle| (neu - stelle).abs() * frei < FANG);
    (nah.unwrap_or(neu), nah)
}

/// Stil und Platz, wenn eine Seite der Textbox bis `kante` gezogen ist und `fest` stehen bleibt.
fn gezogen(
    z: &Zustand,
    foto: &FotoId,
    verhaeltnis: f32,
    (rechts, kante, fest): (bool, f32, f32),
    stil: &TextStil,
    platz: [f32; 2],
) -> Option<(TextStil, [f32; 2])> {
    let (weit, raum) = if rechts {
        (kante - fest, 1.0 - fest)
    } else {
        (fest - kante, fest)
    };
    let mut neu = stil.clone();
    if neu.umbruch == Umbruch::NurBeiEnter {
        // Dort zählt keine Breite
        neu.umbruch = Umbruch::AnWoertern;
    }
    // Weiter als bis zum Rand geht es nicht, sonst müsste die andere Seite weichen
    let hoechstens = (raum * 100.0 + 0.001).floor().max(15.0);
    neu.breite = (weit * 100.0).round().clamp(15.0, hoechstens) as u8;
    let breite = gesetzt(z, foto, verhaeltnis, &neu, platz)?.kasten[2];
    let (frei, links) = (1.0 - breite, if rechts { fest } else { fest - breite });
    let x = if frei > 1e-4 {
        (links / frei).clamp(0.0, 1.0)
    } else {
        platz[0]
    };
    Some((neu, [x, platz[1]]))
}

/// Mit der Tastatur gewählt, verschieben ihn die Pfeile um einen Punkt, mit Umschalt um zehn.
fn tasten(ui: &Ui, blatt: &mut Blatt<'_>, text: &Response, platz: [f32; 2], frei: Vec2) {
    use egui::Key::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp};
    if !text.has_focus() {
        return;
    }
    let weg = ui.input_mut(|i| {
        let weit = if i.modifiers.shift { 10.0 } else { 1.0 };
        let mut zahl = |taste| i.count_and_consume_key(Default::default(), taste) as f32;
        let quer = zahl(ArrowRight) - zahl(ArrowLeft);
        weit * vec2(quer, zahl(ArrowDown) - zahl(ArrowUp))
    });
    if weg == Vec2::ZERO {
        return;
    }
    let neu = |anfang: f32, frei: f32, weg: f32| {
        if frei < BEWEGLICH {
            anfang
        } else {
            (anfang + weg / frei).clamp(0.0, 1.0)
        }
    };
    let [x, y] = platz;
    platz_setzen(blatt, platz, [neu(x, frei.x, weg.x), neu(y, frei.y, weg.y)]);
}

/// Grüne Linien, wo der Text eingerastet ist.
fn fanglinien(ui: &Ui, vorn: &Vorn, [x, y]: [Option<f32>; 2]) {
    let farbe = if Aussehen::von(ui.ctx()).farben.dunkel {
        Color32::from_rgb(0x5e, 0xd1, 0x97)
    } else {
        Color32::from_rgb(0x1f, 0xa5, 0x66)
    };
    let (lage, breit) = (vorn.lage, 1.5);
    let ab = |anteil: f32, laenge: f32| (anteil * laenge).min(laenge - breit);
    let senkrecht = x.map(|x| {
        let ecke = lage.min + vec2(ab(x, lage.width()), 0.0);
        Rect::from_min_size(ecke, vec2(breit, lage.height()))
    });
    let waagerecht = y.map(|y| {
        let ecke = lage.min + vec2(0.0, ab(y, lage.height()));
        Rect::from_min_size(ecke, vec2(lage.width(), breit))
    });
    for (teil, linie) in [("fl x", senkrecht), ("fl y", waagerecht)] {
        if let Some(linie) = linie {
            ui.painter().rect_filled(linie, 0.0, farbe);
            melden(ui.ctx(), || Merkmal::neu(teil, linie).grund(farbe));
        }
    }
}

/// Gestrichelter Rahmen um die Textbox, auf hellen und dunklen Fotos zu sehen.
fn gestrichelt(ui: &Ui, vorn: &Vorn, lage: Rect) {
    let ecken = 8.0_f32.min(lage.size().min_elem() / 2.0).max(0.0);
    let innen = lage.shrink(ecken);
    let mitten = [
        innen.right_top(),
        innen.right_bottom(),
        innen.left_bottom(),
        innen.left_top(),
    ];
    let mut linie: Vec<Pos2> = Vec::new();
    for (i, mitte) in mitten.into_iter().enumerate() {
        for schritt in 0..=6 {
            let viertel = i as f32 - 1.0 + schritt as f32 / 6.0;
            let winkel = viertel * std::f32::consts::FRAC_PI_2;
            linie.push(vorn.ort(mitte + Vec2::angled(winkel) * ecken));
        }
    }
    linie.push(linie[0]);
    for (breit, farbe) in [
        (3.0, Color32::from_black_alpha(0x55)),
        (1.5, Color32::from_white_alpha(0xcc)),
    ] {
        let strich = Stroke::new(breit, farbe);
        ui.painter()
            .extend(Shape::dashed_line(&linie, strich, 4.5, 3.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rastet_unter_neun_punkten_ein() {
        assert_eq!(eingerastet(0.0, 200.0, 8.9), (0.0, Some(0.0)));
        assert_eq!(eingerastet(0.0, 200.0, 10.0), (0.05, None));
        assert_eq!(eingerastet(0.0, 200.0, 92.0), (0.5, Some(0.5)));
        assert_eq!(eingerastet(0.5, 200.0, 95.0), (1.0, Some(1.0)));
        assert_eq!(eingerastet(0.5, 200.0, 900.0), (1.0, Some(1.0)));
        // Füllt er das Bild fast aus, gibt es nichts zu verschieben
        assert_eq!(eingerastet(0.3, 3.0, 90.0), (0.3, None));
    }
}
