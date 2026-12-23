//! Ausschnitt auf dem Foto (C28): heller Teil, dunkler Rest, Rahmen und vier Griffecken.
//!
//! Ziehen und Zoomen macht die Karte. Hier steht, wo die Ecken liegen, wie es aussieht und was
//! die Pfeiltasten bewirken.

use egui::{
    Color32, Context, CursorIcon, Id, Key, Mesh, Pos2, Rect, Role, Sense, Shape, Stroke,
    StrokeKind, Ui, Vec2, WidgetInfo,
    emath::{GuiRounding, Rot2},
    epaint::{PathStroke, RectShape},
    vec2,
};
use kern::{
    auswahl::FotoId,
    befehl::Befehl,
    zustand::{Ansicht, Werkzeug, Zustand},
};

use super::karte::{self, Gezeichnet};
use crate::{
    Aussehen,
    ansicht::Blatt,
    bewegung::{Bewegbar, Kurve, Takt, Uebergang, bewegt},
    kennung::{Merkmal, kennung, melden},
    tasten::{Aktion, Kuerzel},
    teile::fertig,
};

/// So weit ragt die Grifffläche über den Ausschnitt hinaus und in ihn hinein, zusammen 44.
const AUSSEN: f32 = 14.0;
const INNEN: f32 = 30.0;
/// Länge der Winkel samt ihrer Stärke, 22 davon ragen heraus
const WINKEL: f32 = 26.0;
const STAERKE: f32 = 4.0;
/// 62 % Schwarz neben dem Ausschnitt
const DUNKEL: f32 = 158.0;
/// Schritt mit einer Pfeiltaste, in Punkten auf dem Foto
const SCHRITT: f32 = 20.0;
/// So lange blenden dunkler Rest und Rahmen ein und aus, danach die Ecken (Millisekunden).
const BLENDEN: [f32; 2] = [350.0, 200.0];

const ECKEN: [(&str, &str); 4] = [
    ("ecke-nw", "Ecke links oben"),
    ("ecke-no", "Ecke rechts oben"),
    ("ecke-so", "Ecke rechts unten"),
    ("ecke-sw", "Ecke links unten"),
];

/// Was zwischen zwei Bildern bleibt.
#[derive(Clone, Debug)]
struct Merk {
    foto: FotoId,
    auf: bool,
    beginn: f64,
    /// Deckkraft von Rand und Ecken, als es zuletzt auf- oder zuging
    von: [f32; 2],
    /// Der Finger, der den Zuschnitt mit Doppeltippen geöffnet hat, hält ihn noch.
    gegriffen: bool,
}

impl Merk {
    fn deckkraft(&self, jetzt: f64, takt: &Takt) -> [f32; 2] {
        let ziel = if self.auf { 1.0 } else { 0.0 };
        [0, 1].map(|i| {
            let dauer = takt.sekunden(BLENDEN[i]);
            let t = if jetzt >= self.beginn + dauer {
                1.0
            } else {
                ((jetzt - self.beginn) / dauer) as f32
            };
            f32::zwischen(self.von[i], ziel, Kurve::Sanft.wert(t))
        })
    }
}

/// Platz: das Foto auf der Bühne. Zeichnet auch noch kurz nach dem Schließen.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let ctx = ui.ctx().clone();
    let z = blatt.z;
    let platz = Id::unique("aussuchen::zuschnitt_flaeche");
    let Some(foto) = z.aktuell() else {
        return;
    };
    // „Vorher“ zeigt das ganze Foto, da gibt es nichts zu greifen
    let auf = z.werkzeug == Some(Werkzeug::Zuschnitt) && !z.original;
    let takt = Aussehen::von(&ctx).takt;
    let (jetzt, gedrueckt, finger) = ctx.input(|i| {
        let finger = i.multi_touch().is_some();
        (i.time, i.pointer.any_down(), finger)
    });
    let bisher: Option<Merk> = ctx.data(|d| d.get_temp(platz));
    let mut merk = match bisher {
        Some(m) if m.foto == *foto => m,
        // Ein anderes Foto beginnt ohne Ausschnitt und bekommt ihn, sobald es vorn liegt
        _ => Merk {
            foto: foto.clone(),
            auf: false,
            beginn: f64::NEG_INFINITY,
            von: [0.0; 2],
            gegriffen: false,
        },
    };
    if merk.auf != auf {
        merk.von = merk.deckkraft(jetzt, &takt);
        merk.beginn = jetzt;
        merk.auf = auf;
        merk.gegriffen = auf && gedrueckt && !finger;
    }
    merk.gegriffen &= gedrueckt;
    let [rand, ecken] = merk.deckkraft(jetzt, &takt);
    let gegriffen = merk.gegriffen;
    ctx.data_mut(|d| d.insert_temp(platz, merk));

    let staerke = if gegriffen { 1.0 } else { 0.0 };
    let id = platz.with("gegriffen");
    let staerke = bewegt(&ctx, id, staerke, Uebergang::Druecken).clamp(0.0, 1.0);
    let Some(g) = karte::gezeichnet(&ctx).filter(|_| auf || rand > 0.0) else {
        return;
    };
    let fertig = if auf { 1.0 } else { 0.0 };
    if rand != fertig || ecken != fertig {
        ctx.request_repaint();
    }
    malen(ui, &g, rand * g.deckkraft, ecken * g.deckkraft, staerke);
    if auf {
        melden(&ctx, || Merkmal::neu("crop", g.ausschnitt));
        benennen(ui, z, foto, &g);
        if !z.horizont && !gedrueckt {
            zeiger(ui, &g);
        }
    }
}

fn malen(ui: &Ui, g: &Gezeichnet, rand: f32, ecken: f32, gegriffen: f32) {
    let maler = ui.painter();
    let dunkel = Color32::from_black_alpha((DUNKEL * rand).round() as u8);
    let mut netz = rundherum(g.lage, g.ecken, g.ausschnitt, dunkel);
    netz.rotate(Rot2::from_angle(g.drehung.to_radians()), g.lage.center());
    maler.add(netz);

    let weiss = |anteil: f32| Color32::from_white_alpha((255.0 * anteil).round() as u8);
    // Ein Schatten nach innen: Er liegt ganz im Ausschnitt
    let breite = f32::zwischen(1.5, 3.0, gegriffen);
    let farbe = weiss(f32::zwischen(0.8, 1.0, gegriffen) * rand);
    let rahmen = RectShape::stroke(
        g.ausschnitt,
        0.0,
        Stroke::new(breite, farbe),
        StrokeKind::Inside,
    );
    maler.add(g.rechteck(rahmen));
    // Auf ganzen Pixeln sind die Winkel scharf
    let glatt = g.ausschnitt.round_to_pixels(ui.ctx().pixels_per_point());
    for ecke in 0..4 {
        let linie = winkel(glatt, ecke).map(|p| g.ort(p));
        let strich = PathStroke::new(STAERKE, weiss(ecken));
        maler.add(Shape::line(linie.to_vec(), strich));
    }
}

/// Alles in der Form, was nicht in `hell` liegt.
fn rundherum(form: Rect, ecken: f32, hell: Rect, farbe: Color32) -> Mesh {
    let mut netz = Mesh::default();
    let hell = hell.intersect(form);
    if !form.is_positive() || !hell.is_positive() {
        return netz;
    }
    let r = ecken.clamp(0.0, form.size().min_elem() / 2.0);
    let innen = form.shrink(r);
    let mitten = [
        innen.right_bottom(),
        innen.left_bottom(),
        innen.left_top(),
        innen.right_top(),
    ];
    let mut umriss = Vec::new();
    for (i, mitte) in mitten.into_iter().enumerate() {
        for j in 0..=8 {
            let winkel = (i as f32 + j as f32 / 8.0) * std::f32::consts::FRAC_PI_2;
            umriss.push(mitte + Vec2::angled(winkel) * r);
        }
    }
    // Jedes Stück des Umrisses bekommt ein Viereck bis zum nächsten Punkt des hellen Teils. Dafür
    // darf kein Stück an einer seiner Kanten vorbeilaufen, deshalb wird es dort geteilt.
    for (i, &a) in umriss.iter().enumerate() {
        let b = umriss[(i + 1) % umriss.len()];
        let mut stellen = vec![0.0, 1.0];
        for (achse, grenze) in [
            (0, hell.min.x),
            (0, hell.max.x),
            (1, hell.min.y),
            (1, hell.max.y),
        ] {
            let t = (grenze - a[achse]) / (b[achse] - a[achse]);
            if t > 0.0 && t < 1.0 {
                stellen.push(t);
            }
        }
        stellen.sort_by(f32::total_cmp);
        for paar in stellen.windows(2) {
            let (p, q) = (a + (b - a) * paar[0], a + (b - a) * paar[1]);
            let (zu_p, zu_q) = (hell.clamp(p), hell.clamp(q));
            if zu_p == p && zu_q == q {
                continue;
            }
            let erster = netz.vertices.len() as u32;
            for ort in [p, q, zu_q, zu_p] {
                netz.colored_vertex(ort, farbe);
            }
            netz.add_triangle(erster, erster + 1, erster + 2);
            netz.add_triangle(erster, erster + 2, erster + 3);
        }
    }
    netz
}

/// Mittellinie eines Winkels, außen mit 5 gerundet. Er liegt innen an der Ecke an.
fn winkel(ausschnitt: Rect, ecke: usize) -> [Pos2; 7] {
    let (an, nach) = richtung(ausschnitt, ecke);
    let halb = STAERKE / 2.0;
    // Ein sehr kleiner Ausschnitt hat kürzere Winkel, sonst liefen sie ineinander
    let lang = ausschnitt.size() / 2.0;
    let (quer, hoch) = (WINKEL.min(lang.x), WINKEL.min(lang.y));
    let bogen = |grad: f32| {
        let weg = Vec2::angled(grad.to_radians()) * (5.0 - halb);
        (5.0 + weg.x, 5.0 + weg.y)
    };
    [
        (halb, hoch),
        bogen(180.0),
        bogen(202.5),
        bogen(225.0),
        bogen(247.5),
        bogen(270.0),
        (quer, halb),
    ]
    .map(|(x, y)| an + vec2(x, y) * nach)
}

/// Eine Ecke und wohin es von dort in den Ausschnitt geht.
fn richtung(r: Rect, ecke: usize) -> (Pos2, Vec2) {
    match ecke {
        0 => (r.left_top(), vec2(1.0, 1.0)),
        1 => (r.right_top(), vec2(-1.0, 1.0)),
        2 => (r.right_bottom(), vec2(-1.0, -1.0)),
        _ => (r.left_bottom(), vec2(1.0, -1.0)),
    }
}

/// Grifffläche einer Ecke. In einem sehr kleinen Ausschnitt reicht sie weniger weit hinein, damit
/// in der Mitte Platz zum Verschieben bleibt.
fn griffflaeche(ausschnitt: Rect, ecke: usize) -> Rect {
    let (an, nach) = richtung(ausschnitt, ecke);
    let innen = (ausschnitt.size() / 3.0).min(Vec2::splat(INNEN));
    Rect::from_two_pos(an - Vec2::splat(AUSSEN) * nach, an + innen * nach)
}

/// Welche Griffecke hier liegt: links oben, rechts oben, rechts unten, links unten.
fn ecke_bei(ausschnitt: Rect, ort: Pos2) -> Option<usize> {
    (0..4).find(|ecke| griffflaeche(ausschnitt, *ecke).contains(ort))
}

/// Ob an dieser Stelle eine Griffecke des Ausschnitts liegt. Ziehen und Zoomen macht die Karte.
pub fn griff(ausschnitt: Rect, ort: Pos2) -> bool {
    ecke_bei(ausschnitt, ort).is_some()
}

/// Über einer Ecke zeigt die Maus, dass sich dort die Größe ändern lässt.
fn zeiger(ui: &Ui, g: &Gezeichnet) {
    let ctx = ui.ctx();
    let Some(ort) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let frei = ctx
        .layer_id_at(ort)
        .is_none_or(|oben| oben == ui.layer_id());
    if !frei || !g.lage.contains(ort) {
        return;
    }
    if let Some(ecke) = ecke_bei(g.ausschnitt, ort) {
        ctx.set_cursor_icon(if ecke % 2 == 0 {
            CursorIcon::ResizeNwSe
        } else {
            CursorIcon::ResizeNeSw
        });
    }
}

/// Namen für Vorleseprogramme.
fn benennen(ui: &Ui, z: &Zustand, foto: &FotoId, g: &Gezeichnet) {
    let ctx = ui.ctx();
    let zoom = z.aktiv().map_or(1.0, |a| z.bearbeitung(a, foto).zoom);
    let zoom = format!("{zoom:.1}").replace('.', ",");
    let nennen = |teil: &str, lage: Rect, name: &str| {
        let antwort = ui.interact(lage, Id::unique("ausschnitt").with(teil), Sense::hover());
        antwort.widget_info(|| WidgetInfo::labeled(Role::Group, true, name));
        kennung(ctx, &antwort, teil, name);
    };
    let name = format!(
        "Ausschnitt, {zoom}-fach vergrößert. Verschieben mit ↑, ↓, Umschalt+← und Umschalt+→"
    );
    nennen("ausschnitt", g.ausschnitt, &name);
    for (ecke, (teil, name)) in ECKEN.into_iter().enumerate() {
        nennen(teil, griffflaeche(g.ausschnitt, ecke), name);
    }
}

/// Pfeiltasten verschieben den offenen Ausschnitt. ← und → allein entscheiden, deshalb braucht es
/// dort Umschalt. Selbst vergebene Tasten gehen vor.
pub(crate) fn schritt(ctx: &Context, z: &Zustand, kuerzel: Kuerzel) -> Option<Befehl> {
    let um = match (kuerzel.taste, kuerzel.umschalt) {
        (Key::ArrowUp, _) => vec2(0.0, -SCHRITT),
        (Key::ArrowDown, _) => vec2(0.0, SCHRITT),
        (Key::ArrowLeft, true) => vec2(-SCHRITT, 0.0),
        (Key::ArrowRight, true) => vec2(SCHRITT, 0.0),
        _ => return None,
    };
    if kuerzel.strg
        || z.ansicht != Ansicht::Aussuchen
        || z.werkzeug != Some(Werkzeug::Zuschnitt)
        || z.vergleich.is_some()
        || z.einstellungen_offen.is_some()
        || Aktion::zu(kuerzel, &z.einstellungen).is_some()
    {
        return None;
    }
    let foto = z.aktuell()?;
    let groesse = karte::lage(ctx)?.foto.size();
    let zuschnitt = fertig::zuschnitt_von(z, foto, None)?;
    let mitte = z.bearbeitung(z.aktiv()?, foto).mitte;
    let um = [um.x / groesse.x, um.y / groesse.y];
    let neu = zuschnitt.schritt(mitte, um);
    (neu != mitte).then_some(Befehl::MitteSetzen(neu))
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    fn flaeche(netz: &Mesh) -> f32 {
        netz.indices
            .chunks(3)
            .map(|d| {
                let [a, b, c] = [d[0], d[1], d[2]].map(|i| netz.vertices[i as usize].pos);
                let (u, v) = (b - a, c - a);
                (u.x * v.y - u.y * v.x).abs() / 2.0
            })
            .sum()
    }

    #[test]
    fn dunkel_ist_genau_was_neben_dem_ausschnitt_liegt() {
        let form = Rect::from_min_size(pos2(10.0, 20.0), vec2(600.0, 400.0));
        for hell in [
            Rect::from_min_size(pos2(100.0, 90.0), vec2(200.0, 100.0)),
            Rect::from_min_size(pos2(10.0, 90.0), vec2(600.0, 250.0)),
            Rect::from_min_size(pos2(200.0, 20.0), vec2(150.0, 400.0)),
            Rect::from_min_size(pos2(10.0, 20.0), vec2(80.0, 50.0)),
            form,
        ] {
            let netz = rundherum(form, 0.0, hell, Color32::BLACK);
            let soll = form.area() - hell.area();
            assert!((flaeche(&netz) - soll).abs() < 1.0, "{hell:?}");
            // Kein Punkt liegt im hellen Teil, und runde Ecken nehmen etwas weg
            let rund = rundherum(form, 4.0, hell, Color32::BLACK);
            for netz in [&netz, &rund] {
                for v in &netz.vertices {
                    assert!(form.expand(0.01).contains(v.pos));
                    assert!(!hell.shrink(0.01).contains(v.pos), "{hell:?}: {:?}", v.pos);
                }
            }
            assert!(flaeche(&rund) <= flaeche(&netz) + 0.01);
        }
    }

    #[test]
    fn griffecken_sind_44_gross_und_lassen_die_mitte_frei() {
        let r = Rect::from_min_size(pos2(100.0, 100.0), vec2(400.0, 250.0));
        for ecke in 0..4 {
            let flaeche = griffflaeche(r, ecke);
            assert_eq!(flaeche.size(), Vec2::splat(44.0));
            let (an, nach) = richtung(r, ecke);
            for (weg, soll) in [(-13.0, true), (0.0, true), (29.0, true), (-15.0, false)] {
                assert_eq!(griff(r, an + nach * weg), soll, "Ecke {ecke}, {weg}");
            }
            assert!(!griff(r, an + nach * 31.0));
        }
        // Achtfach vergrößert im kleinsten Fenster
        let klein = Rect::from_min_size(pos2(100.0, 100.0), vec2(54.0, 30.0));
        assert!(!griff(klein, klein.center()));
        assert!(griff(klein, klein.right_bottom()));
    }
}
