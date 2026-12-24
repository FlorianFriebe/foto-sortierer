//! Kleine bewegte Szenen neben den Handgriffen, Maße und Abläufe wie `.sz` im Prototyp.

use std::f32::consts::PI;

use egui::{Color32, Context, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};
use egui::{pos2, vec2};

use crate::{
    bewegung::Kurve,
    farben::{Farben, mischen, rund},
    kennung::{Merkmal, melden},
};

pub(super) const GROESSE: Vec2 = vec2(132.0, 84.0);
pub(super) const ECKEN: f32 = 11.0;
/// So lange dauert ein Durchgang (Sekunden).
pub(super) const DAUER: f64 = 2.8;

/// Was eine Szene zeigt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Szene {
    Rechts,
    Links,
    Zoom,
    Doppel,
    Streifen,
    Griff,
    Linie,
    Text,
    Halten,
    Vorher,
    Zurueck,
}

/// Lage und Deckkraft eines Teils zu einem Zeitpunkt.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Lage {
    weg: Vec2,
    mass: Vec2,
    /// in Grad
    dreh: f32,
    deckt: f32,
}

const RUHE: Lage = Lage {
    weg: Vec2::ZERO,
    mass: Vec2::splat(1.0),
    dreh: 0.0,
    deckt: 1.0,
};

const fn weg(x: f32, y: f32) -> Lage {
    Lage {
        weg: vec2(x, y),
        ..RUHE
    }
}

const fn mass(mal: f32) -> Lage {
    Lage {
        mass: Vec2::splat(mal),
        ..RUHE
    }
}

const fn dreh(grad: f32) -> Lage {
    Lage { dreh: grad, ..RUHE }
}

impl Lage {
    const fn deckt(self, deckt: f32) -> Self {
        Self { deckt, ..self }
    }

    fn zwischen(von: Self, nach: Self, t: f32) -> Self {
        Self {
            weg: von.weg + (nach.weg - von.weg) * t,
            mass: von.mass + (nach.mass - von.mass) * t,
            dreh: von.dreh + (nach.dreh - von.dreh) * t,
            deckt: von.deckt + (nach.deckt - von.deckt) * t,
        }
    }

    fn punkt(self, anker: Pos2, p: Pos2) -> Pos2 {
        let r = (p - anker) * self.mass;
        let (sin, cos) = (self.dreh * PI / 180.0).sin_cos();
        anker + vec2(r.x * cos - r.y * sin, r.x * sin + r.y * cos) + self.weg
    }

    /// Ohne Drehung
    fn rect(self, anker: Pos2, r: Rect) -> Rect {
        let ohne = Self { dreh: 0.0, ..self };
        Rect::from_min_max(ohne.punkt(anker, r.min), ohne.punkt(anker, r.max))
    }
}

/// Wo etwas nach diesem Teil des Durchgangs ist, wie `@keyframes`.
fn ablauf(t: f32, stellen: &[(f32, Lage)]) -> Lage {
    for paar in stellen.windows(2) {
        let [(t0, von), (t1, nach)] = [paar[0], paar[1]];
        if t <= t1 {
            let anteil = Kurve::Glatt.wert((t - t0) / (t1 - t0));
            return Lage::zwischen(von, nach, anteil);
        }
    }
    stellen.last().map_or(RUHE, |(_, lage)| *lage)
}

/// Nach der Seite hinaus und neu herein
fn hinaus(t: f32, um: f32) -> Lage {
    let fort = weg(um, 0.0).deckt(0.0);
    let neu = RUHE.deckt(0.0);
    ablauf(
        t,
        &[
            (0.0, RUHE),
            (0.15, RUHE),
            (0.6, fort),
            (0.8, fort),
            (0.81, neu),
            (1.0, RUHE),
        ],
    )
}

/// Hin, kurz warten, zurück
fn hin(t: f32, (ab, an): (f32, f32), ziel: Lage) -> Lage {
    ablauf(
        t,
        &[
            (0.0, RUHE),
            (0.15, RUHE),
            (ab, ziel),
            (an, ziel),
            (1.0, RUHE),
        ],
    )
}

/// Was zu einem Zeitpunkt wo liegt. Fehlt ein Teil, kommt es in der Szene nicht vor.
struct Bild {
    foto: Lage,
    /// Ausschnitt, Linie, Schrift oder die kleinen Bilder
    rahmen: Lage,
    finger: Lage,
}

impl Szene {
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Rechts => "sz s-rechts",
            Self::Links => "sz s-links",
            Self::Zoom => "sz s-zoom",
            Self::Doppel => "sz s-doppel",
            Self::Streifen => "sz s-streifen",
            Self::Griff => "sz s-griff",
            Self::Linie => "sz s-linie",
            Self::Text => "sz s-text",
            Self::Halten => "sz s-halten",
            Self::Vorher => "sz s-vn",
            Self::Zurueck => "sz s-zurueck",
        }
    }

    /// Dieser Augenblick erklärt den Handgriff auch ohne Bewegung.
    const fn standbild(self) -> f32 {
        match self {
            Self::Linie => 0.47,
            Self::Griff | Self::Halten | Self::Text => 0.5,
            Self::Zurueck => 0.71,
            // wie in der Vorlage
            _ => 0.352,
        }
    }

    const fn finger(self) -> usize {
        match self {
            Self::Vorher | Self::Zurueck => 0,
            Self::Rechts | Self::Links | Self::Zoom | Self::Streifen => 2,
            _ => 1,
        }
    }

    fn bild(self, t: f32) -> Bild {
        let fest = |foto, rahmen, finger| Bild {
            foto,
            rahmen,
            finger,
        };
        let klein = mass(0.7);
        match self {
            Self::Rechts | Self::Links => {
                let lage = hinaus(t, if self == Self::Rechts { 62.0 } else { -62.0 });
                fest(lage, RUHE, lage)
            }
            Self::Zurueck => fest(hinaus(1.0 - t, 62.0), RUHE, RUHE),
            Self::Zoom => {
                let wann = (0.55, 0.75);
                fest(
                    RUHE,
                    hin(t, wann, mass(0.62)),
                    hin(t, wann, weg(0.0, -26.0)),
                )
            }
            Self::Doppel => {
                let dort = weg(16.0, 7.0);
                let rahmen = [
                    (0.0, RUHE.deckt(0.0)),
                    (0.22, RUHE.deckt(0.0)),
                    (0.3, RUHE),
                    (0.65, dort),
                    (0.85, dort),
                    (1.0, dort.deckt(0.0)),
                ];
                let gehalten = Lage {
                    mass: klein.mass,
                    ..dort
                };
                let finger = [
                    (0.0, RUHE),
                    (0.05, klein),
                    (0.09, RUHE),
                    (0.13, klein),
                    (0.3, klein),
                    (0.65, gehalten),
                    (0.85, gehalten),
                    (1.0, RUHE),
                ];
                fest(RUHE, ablauf(t, &rahmen), ablauf(t, &finger))
            }
            Self::Streifen => {
                let lage = hin(t, (0.6, 0.8), weg(-34.0, 0.0));
                fest(RUHE, lage, lage)
            }
            Self::Griff => {
                let hoeher = Lage {
                    mass: vec2(1.0, 1.6),
                    ..RUHE
                };
                let wann = (0.55, 0.75);
                fest(RUHE, hin(t, wann, hoeher), hin(t, wann, weg(0.0, -14.0)))
            }
            Self::Linie => {
                let schief = dreh(9.0);
                let anfang = Lage {
                    mass: vec2(0.0, 1.0),
                    ..schief
                };
                let dort = weg(64.0, 10.0);
                let linie = [
                    (0.0, anfang),
                    (0.1, anfang),
                    (0.5, schief),
                    (0.64, RUHE.deckt(0.0)),
                    (1.0, RUHE.deckt(0.0)),
                ];
                let finger = [
                    (0.0, RUHE),
                    (0.1, RUHE),
                    (0.5, dort),
                    (0.62, dort.deckt(0.0)),
                    (1.0, dort.deckt(0.0)),
                ];
                let foto = [(0.0, schief), (0.55, schief), (0.72, RUHE), (1.0, RUHE)];
                fest(ablauf(t, &foto), ablauf(t, &linie), ablauf(t, &finger))
            }
            Self::Text => {
                let lage = hin(t, (0.55, 0.8), weg(24.0, -28.0));
                fest(RUHE, lage, lage)
            }
            Self::Halten => {
                let gross = mass(1.35);
                let foto = [
                    (0.0, klein),
                    (0.2, klein),
                    (0.35, gross),
                    (0.65, gross),
                    (0.8, klein),
                    (1.0, klein),
                ];
                let finger = [
                    (0.0, RUHE),
                    (0.15, RUHE),
                    (0.2, klein),
                    (0.7, klein),
                    (0.8, RUHE),
                    (1.0, RUHE),
                ];
                fest(ablauf(t, &foto), RUHE, ablauf(t, &finger))
            }
            Self::Vorher => fest(RUHE, RUHE, RUHE),
        }
    }
}

/// Zeichnet die Szene. `zeit` sind Sekunden seit ihrem Anfang, `None` zeigt das Standbild.
/// Liegt sie nicht im Blick, meldet sie nur, wo sie wäre.
pub(super) fn zeichnen(
    maler: &Painter,
    szene: Szene,
    ort: Pos2,
    zeit: Option<f64>,
    farben: &Farben,
) {
    let ctx = maler.ctx();
    let lage = Rect::from_min_size(ort, GROESSE);
    melden(ctx, || {
        Merkmal::neu(szene.name(), lage)
            .grund(farben.druck)
            .ecken(ECKEN)
    });
    let sicht = maler.clip_rect();
    let teile = Teile {
        ctx,
        maler: maler.with_clip_rect(sicht.intersect(lage)),
        ort: ort.to_vec2(),
        farben,
    };
    if sicht.intersects(lage) {
        maler.rect_filled(lage, rund(ECKEN), farben.druck);
    }
    let t = zeit.map_or(szene.standbild(), |z| (z / DAUER).fract() as f32);
    teile.szene(szene, t, zeit.is_none());
    if sicht.intersects(lage) {
        // Der Rahmen in der Farbe dahinter rundet auch, was in der Szene bis zum Rand reicht
        let ecke = Stroke::new(5.0, farben.hoch);
        maler.rect_stroke(lage, rund(ECKEN), ecke, StrokeKind::Outside);
    }
}

struct Teile<'a> {
    ctx: &'a Context,
    maler: Painter,
    ort: Vec2,
    farben: &'a Farben,
}

/// Wo das kleine Foto ohne Bewegung liegt
const FOTO: Rect = Rect {
    min: pos2(31.0, 18.0),
    max: pos2(101.0, 66.0),
};
/// Durchmesser eines Fingers
const FINGER: f32 = 13.0;
/// So blass ist im Standbild, wo etwas herkommt.
const SPUR: f32 = 0.3;

impl Teile<'_> {
    fn szene(&self, szene: Szene, t: f32, steht: bool) {
        let mut bild = szene.bild(t);
        if steht {
            // Unterwegs verblasst es, im Standbild soll es zu sehen sein
            bild.foto.deckt = 1.0;
            bild.finger.deckt = 1.0;
            bild.rahmen.deckt = 1.0;
        }
        let hoch = match szene {
            Szene::Streifen => -40.0,
            Szene::Griff => -36.0,
            _ => 0.0,
        };
        let foto = FOTO.translate(vec2(0.0, hoch));
        let farbe = |c| match szene {
            Szene::Vorher if t < 0.475 => blass(c),
            Szene::Vorher => kraeftig(c),
            _ => c,
        };
        if steht {
            match szene {
                Szene::Rechts | Szene::Links => self.foto(foto, RUHE.deckt(SPUR), &farbe),
                Szene::Zurueck => self.foto(foto, weg(62.0, 0.0).deckt(SPUR), &farbe),
                _ => {}
            }
        }
        self.foto(foto, bild.foto, &farbe);
        if szene == Szene::Vorher && steht {
            // Links das Original, rechts die eigene Fassung
            let rechts = foto.with_min_x(foto.center().x);
            let maler = self
                .maler
                .with_clip_rect(self.hier(rechts).intersect(self.maler.clip_rect()));
            self.mit(maler).foto(foto, RUHE, &kraeftig);
            let strich = Rect::from_center_size(foto.center(), vec2(2.0, foto.height()));
            self.maler
                .rect_filled(self.hier(strich), 0.0, Color32::WHITE);
        }
        self.melden("bi", bild.foto.rect(foto.center(), foto), Some(6.0), None);
        self.rahmen(szene, bild.rahmen, steht);

        let ab = match szene {
            Szene::Doppel => pos2(50.0, 32.0),
            Szene::Streifen => pos2(52.0, 50.0),
            Szene::Griff => pos2(60.0, 42.0),
            Szene::Linie => pos2(28.0, 40.0),
            Szene::Halten => pos2(60.0, 38.0),
            _ => pos2(52.0, 52.0),
        };
        for nr in 0..szene.finger() {
            let ab = ab + vec2(16.0 * nr as f32, 0.0);
            let lage = Rect::from_min_size(ab, Vec2::splat(FINGER));
            let lage = bild.finger.rect(lage.center(), lage);
            let weiss = if self.farben.dunkel && szene != Szene::Griff {
                Color32::from_gray(0xf3)
            } else {
                Color32::WHITE
            };
            let radius = lage.width() / 2.0;
            let rand = 2.0 * bild.finger.mass.x;
            let ring = Color32::from_black_alpha(0x66).gamma_multiply(bild.finger.deckt);
            let mitte = self.hier(lage).center();
            let strich = Stroke::new(rand, ring);
            self.maler.circle_stroke(mitte, radius + rand / 2.0, strich);
            let voll = weiss.gamma_multiply(bild.finger.deckt);
            self.maler.circle_filled(mitte, radius, voll);
            let name = if nr == 0 { "fi1" } else { "fi2" };
            self.melden(name, lage, Some(7.0), Some(weiss));
        }
    }

    fn rahmen(&self, szene: Szene, lage: Lage, steht: bool) {
        let deckt = lage.deckt;
        let weiss = Color32::WHITE.gamma_multiply(deckt);
        let (r, ecken) = match szene {
            Szene::Zoom | Szene::Doppel => {
                let groesse = if szene == Szene::Zoom {
                    vec2(60.0, 38.0)
                } else {
                    vec2(44.0, 30.0)
                };
                let r = Rect::from_min_size(pos2(36.0, 23.0), groesse);
                let r = lage.rect(r.center(), r);
                let mal = lage.mass.x;
                let dunkel = Color32::from_black_alpha(0x55).gamma_multiply(deckt);
                let hier = self.hier(r);
                self.ringsum(hier, mal, dunkel);
                let maler = &self.maler;
                let rand = Stroke::new(2.0 * mal, weiss);
                maler.rect_stroke(hier, rund(3.0 * mal), rand, StrokeKind::Inside);
                (r, Some(3.0))
            }
            Szene::Streifen => {
                let r = Rect::from_min_size(pos2(-30.0, 46.0), vec2(200.0, 22.0));
                let r = r.translate(lage.weg);
                self.kleine_bilder(r, 28.0);
                (r, None)
            }
            Szene::Griff => {
                let r = Rect::from_min_size(pos2(10.0, 52.0), vec2(112.0, 24.0));
                let r = lage.rect(r.center_bottom(), r);
                self.kleine_bilder(r, 30.0);
                (r, None)
            }
            Szene::Linie => {
                let r = Rect::from_min_size(pos2(34.0, 45.0), vec2(64.0, 2.5));
                let anker = r.left_center();
                let enden =
                    [r.left_center(), r.right_center()].map(|p| lage.punkt(anker, p) + self.ort);
                let schwarz = Color32::from_black_alpha(0x80).gamma_multiply(deckt);
                self.maler.line_segment(enden, Stroke::new(4.5, schwarz));
                self.maler.line_segment(enden, Stroke::new(2.5, weiss));
                (lage.rect(anker, r), None)
            }
            Szene::Text => {
                let r = Rect::from_min_size(pos2(36.0, 54.0), vec2(32.0, 6.0));
                if steht {
                    let spur = Color32::WHITE.gamma_multiply(SPUR);
                    self.maler.rect_filled(self.hier(r), rund(3.0), spur);
                }
                let r = r.translate(lage.weg);
                self.maler.rect_filled(self.hier(r), rund(3.0), weiss);
                (r, Some(3.0))
            }
            _ => return,
        };
        self.melden("ra", r, ecken, None);
    }

    /// Dunkelt 40 Punkte rings um den Ausschnitt ab, wie `box-shadow: 0 0 0 40px`.
    fn ringsum(&self, r: Rect, mal: f32, farbe: Color32) {
        /// So rund macht ein Browser die äußere Kante, wenn die innere 3 hat.
        const AUSSEN: f32 = 11.4;
        let weich = 0.5 / self.ctx.pixels_per_point();
        let mut netz = Mesh::default();
        for ecke in 0..4 {
            let (sx, sy) = ([1.0, -1.0, -1.0, 1.0][ecke], [1.0, 1.0, -1.0, -1.0][ecke]);
            for i in 0..=6 {
                let winkel = (ecke as f32 + i as f32 / 6.0) * PI / 2.0;
                let punkt = |weiter: f32, rund: f32| {
                    let halb = r.size() / 2.0 + Vec2::splat(weiter - rund);
                    r.center() + vec2(sx * halb.x, sy * halb.y) + Vec2::angled(winkel) * rund
                };
                netz.colored_vertex(punkt(0.0, 3.0 * mal), farbe);
                netz.colored_vertex(punkt(40.0 * mal - weich, AUSSEN * mal), farbe);
                netz.colored_vertex(
                    punkt(40.0 * mal + weich, AUSSEN * mal),
                    Color32::TRANSPARENT,
                );
            }
        }
        let punkte = netz.vertices.len() as u32;
        for a in (0..punkte).step_by(3) {
            let b = (a + 3) % punkte;
            for j in 0..2 {
                netz.add_triangle(a + j, a + j + 1, b + j);
                netz.add_triangle(a + j + 1, b + j + 1, b + j);
            }
        }
        self.maler.add(Shape::mesh(netz));
    }

    /// Eine Reihe kleiner Bilder, so breit, mit 6 Punkten dazwischen
    fn kleine_bilder(&self, reihe: Rect, breite: f32) {
        let mut links = reihe.left();
        while links < reihe.right() {
            let rechts = (links + breite).min(reihe.right());
            let bild = Rect::from_x_y_ranges(links..=rechts, reihe.y_range());
            self.maler
                .rect_filled(self.hier(bild), 0.0, self.farben.leise);
            links += breite + 6.0;
        }
    }

    /// Himmel und Wiese mit runden Ecken. Zeichnet auch gedreht, mit weichem Rand.
    fn foto(&self, r: Rect, lage: Lage, farbe: &dyn Fn(Color32) -> Color32) {
        const RUND: f32 = 6.0;
        let rgb = Color32::from_rgb;
        let [oben, unten, wiese] = if self.farben.dunkel {
            [
                rgb(0x4a, 0x7f, 0x9e),
                rgb(0xb9, 0x9c, 0x6c),
                rgb(0x3c, 0x6a, 0x54),
            ]
        } else {
            [
                rgb(0x8f, 0xc0, 0xdc),
                rgb(0xf3, 0xdc, 0xb4),
                rgb(0x4b, 0x7a, 0x63),
            ]
        }
        .map(farbe);
        let grenze = r.height() * 0.585;
        // Höhen von oben nach unten, dazu wie weit die Ecke dort nach innen reicht
        let mut hoehen: Vec<(f32, f32)> = Vec::new();
        for i in 0..=8 {
            let (sin, cos) = (i as f32 / 8.0 * PI / 2.0).sin_cos();
            hoehen.push((RUND * (1.0 - cos), RUND * (1.0 - sin)));
        }
        let gespiegelt: Vec<_> = hoehen
            .iter()
            .rev()
            .map(|(y, x)| (r.height() - y, *x))
            .collect();
        hoehen.extend([(grenze, 0.0), (grenze, 0.0)]);
        hoehen.extend(gespiegelt);

        let weich = 0.5 / self.ctx.pixels_per_point() / lage.mass.x.max(0.1);
        let mut netz = Mesh::default();
        let mut zeile = |y: f32, ein: f32, c: Color32, deckt: f32| {
            for (x, d) in [
                (r.left() + ein - weich, 0.0),
                (r.left() + ein + weich, deckt),
                (r.right() - ein - weich, deckt),
                (r.right() - ein + weich, 0.0),
            ] {
                let p = lage.punkt(r.center(), pos2(x, r.top() + y)) + self.ort;
                netz.colored_vertex(p, c.gamma_multiply(d * lage.deckt));
            }
        };
        let himmel = |y: f32| mischen(oben, unten, y / r.height());
        zeile(-weich, RUND, himmel(0.0), 0.0);
        let mitte = hoehen.len() / 2;
        for (i, (y, ein)) in hoehen.iter().enumerate() {
            let c = if i < mitte { himmel(*y) } else { wiese };
            let y = y.clamp(weich, r.height() - weich);
            zeile(y, *ein, c, 1.0);
        }
        zeile(r.height() + weich, RUND, wiese, 0.0);
        let reihen = hoehen.len() as u32 + 2;
        for i in 0..reihen - 1 {
            for j in 0..3 {
                let a = i * 4 + j;
                netz.add_triangle(a, a + 1, a + 4);
                netz.add_triangle(a + 1, a + 5, a + 4);
            }
        }
        self.maler.add(Shape::mesh(netz));
    }

    fn mit(&self, maler: Painter) -> Teile<'_> {
        Teile { maler, ..*self }
    }

    fn hier(&self, r: Rect) -> Rect {
        r.translate(self.ort)
    }

    fn melden(&self, name: &str, r: Rect, ecken: Option<f32>, grund: Option<Color32>) {
        melden(self.ctx, || Merkmal {
            grund,
            ecken,
            ..Merkmal::neu(name, self.hier(r))
        });
    }
}

/// `filter: saturate(…) brightness(…)`
fn gefiltert(c: Color32, satt: f32, hell: f32) -> Color32 {
    let [r, g, b] = [c.r(), c.g(), c.b()].map(f32::from);
    let grau = 0.213 * r + 0.715 * g + 0.072 * b;
    let [r, g, b] = [r, g, b].map(|w| ((grau + (w - grau) * satt) * hell).clamp(0.0, 255.0) as u8);
    Color32::from_rgb(r, g, b)
}

fn blass(c: Color32) -> Color32 {
    gefiltert(c, 0.2, 0.8)
}

fn kraeftig(c: Color32) -> Color32 {
    gefiltert(c, 1.3, 1.08)
}
