//! Bauteile, die nur etwas zeigen: Fortschritt, Ring, Fotos.

use std::f32::consts::{FRAC_PI_2, TAU};

use egui::{
    Color32, Id, Rect, Response, Role, Sense, Shape, Stroke, Ui, Vec2, Widget, WidgetInfo,
    emath::Rot2,
    epaint::{CircleShape, Mesh, PathShape, RectShape, Vertex},
    load::SizedTexture,
    pos2, vec2,
};

use crate::{
    Aussehen,
    bewegung::{Uebergang, bewegt},
    farben::rund,
    kennung::{Merkmal, melden},
};

/// Balken, der sich füllt.
#[derive(Clone, Copy, Debug)]
pub struct Fortschritt<'a> {
    name: &'a str,
    anteil: f32,
    gross: bool,
}

impl<'a> Fortschritt<'a> {
    /// `name` sagt Vorleseprogrammen, worum es geht. `anteil` von 0 bis 1.
    pub fn neu(name: &'a str, anteil: f32) -> Self {
        Self {
            name,
            anteil: anteil.clamp(0.0, 1.0),
            gross: false,
        }
    }

    pub fn gross(mut self) -> Self {
        self.gross = true;
        self
    }
}

fn fortschritt_nennen(antwort: &Response, name: &str, anteil: f32) {
    antwort.widget_info(|| {
        let mut info = WidgetInfo::labeled(Role::ProgressIndicator, true, name);
        info.value = Some(f64::from((anteil * 100.0).round()));
        info
    });
}

impl Widget for Fortschritt<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let farben = Aussehen::von(ui.ctx()).farben;
        let (teil, hoehe) = if self.gross {
            ("strich gr", 12.0)
        } else {
            ("strich", 6.0)
        };
        let groesse = vec2(ui.available_width(), hoehe);
        let (lage, antwort) = ui.allocate_exact_size(groesse, Sense::hover());
        fortschritt_nennen(&antwort, self.name, self.anteil);
        let ecken = hoehe / 2.0;
        let anteil = bewegt(
            ui.ctx(),
            Id::unique(("fortschritt", self.name)),
            self.anteil,
            Uebergang::FotoLage,
        );
        let voll = |anteil: f32| {
            Rect::from_min_size(lage.min, vec2(lage.width() * anteil.clamp(0.0, 1.0), hoehe))
        };
        let maler = ui.painter();
        maler.rect_filled(lage, rund(ecken), farben.druck);
        maler.rect_filled(voll(anteil), rund(ecken), farben.akz);
        melden(ui.ctx(), || {
            Merkmal::neu(teil, lage).grund(farben.druck).ecken(ecken)
        });
        if self.anteil > 0.0 {
            melden(ui.ctx(), || {
                Merkmal::neu("form", voll(self.anteil))
                    .grund(farben.akz)
                    .ecken(ecken)
            });
        }
        antwort
    }
}

/// Ring am Zähler, der sich mit der Zielmenge füllt.
#[derive(Clone, Copy, Debug)]
pub struct Ring<'a> {
    name: &'a str,
    anteil: f32,
}

impl<'a> Ring<'a> {
    pub fn neu(name: &'a str, anteil: f32) -> Self {
        Self {
            name,
            anteil: anteil.clamp(0.0, 1.0),
        }
    }
}

impl Widget for Ring<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let farben = Aussehen::von(ui.ctx()).farben;
        let (lage, antwort) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
        fortschritt_nennen(&antwort, self.name, self.anteil);
        let anteil = bewegt(
            ui.ctx(),
            Id::unique(("ring", self.name)),
            self.anteil,
            Uebergang::FotoLage,
        )
        .clamp(0.0, 1.0);
        // Im Prototyp Radius 15 und Strich 5 in einem Feld von 36
        let (radius, strich) = (10.0, 5.0 / 1.5);
        let mitte = lage.center();
        let maler = ui.painter();
        let bahn = Stroke::new(strich, farben.druck);
        maler.add(CircleShape::stroke(mitte, radius, bahn));
        let punkt = |anteil: f32| mitte + Vec2::angled(anteil * TAU - FRAC_PI_2) * radius;
        if anteil > 0.0 {
            let stellen = (anteil * 64.0).ceil().max(2.0) as usize;
            let bogen = (0..=stellen)
                .map(|i| punkt(anteil * i as f32 / stellen as f32))
                .collect();
            maler.add(PathShape::line(bogen, Stroke::new(strich, farben.akz)));
            for ende in [0.0, anteil] {
                maler.circle_filled(punkt(ende), strich / 2.0, farben.akz);
            }
        }
        melden(ui.ctx(), || Merkmal::neu("ring", lage));
        antwort
    }
}

/// Ausschnitt eines Fotos, der ein Feld ohne Verzerrung füllt.
fn fuellend(foto: Vec2, feld: Vec2) -> Rect {
    let faktor = (feld.x / foto.x).max(feld.y / foto.y);
    Rect::from_center_size(pos2(0.5, 0.5), feld / (foto * faktor))
}

/// Foto mit runden Ecken, um seine Mitte gedreht. `RectShape` dreht nur den Umriss, nicht das Bild.
pub(crate) fn gedrehtes_foto(
    foto: &SizedTexture,
    uv: Rect,
    lage: Rect,
    ecken: f32,
    drehung: Rot2,
) -> Mesh {
    const JE_ECKE: usize = 8;
    /// weicher Rand
    const WEICH: f32 = 0.5;
    let mut netz = Mesh::with_texture(foto.id);
    let halb = lage.size() / 2.0 - Vec2::splat(ecken);
    let mut punkt = |ort: Vec2, farbe: Color32| {
        netz.vertices.push(Vertex {
            pos: lage.center() + drehung * ort,
            uv: uv.min + (ort / lage.size() + Vec2::splat(0.5)) * uv.size(),
            color: farbe,
        });
    };
    punkt(Vec2::ZERO, Color32::WHITE);
    for (ecke, seite) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)]
        .into_iter()
        .enumerate()
    {
        for i in 0..=JE_ECKE {
            let richtung = Vec2::angled((ecke as f32 + i as f32 / JE_ECKE as f32) * FRAC_PI_2);
            let mitte = halb * Vec2::from(seite);
            punkt(mitte + richtung * (ecken - WEICH), Color32::WHITE);
            punkt(mitte + richtung * (ecken + WEICH), Color32::TRANSPARENT);
        }
    }
    let anzahl = 4 * (JE_ECKE as u32 + 1);
    for i in 0..anzahl {
        let (innen, aussen) = (1 + 2 * i, 2 + 2 * i);
        let danach = 1 + 2 * ((i + 1) % anzahl);
        netz.add_triangle(0, innen, danach);
        netz.add_triangle(innen, aussen, danach);
        netz.add_triangle(aussen, danach + 1, danach);
    }
    netz
}

/// Bis zu drei Fotos übereinander, wie Karten in der Hand.
#[derive(Clone, Copy, Debug)]
pub struct Faecher<'a> {
    teil: &'a str,
    fotos: &'a [SizedTexture],
    breite: f32,
    ruhe: Faltung,
    offen: Faltung,
    ueberfahren: bool,
}

/// Wie weit der Fächer offen ist, je Foto von der Mitte aus gezählt.
#[derive(Clone, Copy, Debug)]
struct Faltung {
    winkel: f32,
    seitlich: f32,
    hoch: f32,
}

impl<'a> Faecher<'a> {
    /// `ueberfahren` gilt für die Karte, auf der er liegt. `breite` ist die eines Fotos.
    pub fn neu(teil: &'a str, fotos: &'a [SizedTexture], breite: f32, ueberfahren: bool) -> Self {
        Self {
            teil,
            fotos,
            breite,
            ruhe: Faltung {
                winkel: 4.0,
                seitlich: 0.05,
                hoch: 0.0,
            },
            offen: Faltung {
                winkel: 11.0,
                seitlich: 0.2,
                hoch: 0.03,
            },
            ueberfahren,
        }
    }

    /// Schon in Ruhe weit offen, für die große Karte „Neue Auswahl“.
    pub fn weit(mut self) -> Self {
        self.ruhe = Faltung {
            winkel: 10.0,
            seitlich: 0.2,
            hoch: 0.0,
        };
        self
    }
}

impl Widget for Faecher<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let farben = Aussehen::von(ui.ctx()).farben;
        let groesse = vec2(self.breite, self.breite / 1.5);
        let (lage, antwort) = ui.allocate_exact_size(groesse, Sense::hover());
        let ziel = if self.ueberfahren { 1.0 } else { 0.0 };
        let auf = bewegt(
            ui.ctx(),
            Id::unique(("faecher", self.teil)),
            ziel,
            Uebergang::FotoLage,
        );
        let zwischen = |a: f32, b: f32| a + (b - a) * auf;
        let winkel = zwischen(self.ruhe.winkel, self.offen.winkel).to_radians();
        let seitlich = zwischen(self.ruhe.seitlich, self.offen.seitlich) * groesse.x;
        let hoch = zwischen(self.ruhe.hoch, self.offen.hoch) * groesse.y;
        let ecken = if self.breite < 100.0 { 7.0 } else { 10.0 };
        let maler = ui.painter();
        for (i, foto) in self.fotos.iter().enumerate() {
            let stelle = i as f32 - (self.fotos.len() as f32 - 1.0) / 2.0;
            let drehung = Rot2::from_angle(stelle * winkel);
            let blatt = lage.translate(drehung * vec2(stelle * seitlich, -hoch));
            let form = |lage: Rect, ecken: f32, farbe: Color32| {
                RectShape::filled(lage, rund(ecken), farbe).with_angle(stelle * winkel)
            };
            let schatten = blatt.translate(drehung * vec2(0.0, 4.0));
            let dunkel = Color32::from_black_alpha(0x40);
            maler.add(form(schatten, ecken, dunkel).with_blur_width(12.0));
            maler.add(form(blatt.expand(2.0), ecken + 2.0, farben.flaeche));
            let uv = fuellend(foto.size, groesse);
            maler.add(gedrehtes_foto(foto, uv, blatt, ecken, drehung));
            melden(ui.ctx(), || {
                let kasten = Rect::from_center_size(egui::Pos2::ZERO, groesse);
                let kasten = kasten.rotate_bb(drehung);
                Merkmal::neu("foto", kasten.translate(blatt.center().to_vec2())).ecken(ecken)
            });
        }
        antwort
    }
}

/// Fertiges Bild klein, überall gleich gezeichnet: zugeschnitten, mit runden Ecken.
#[derive(Clone, Copy, Debug)]
pub struct KleinesBild<'a> {
    name: &'a str,
    foto: SizedTexture,
    ausschnitt: Rect,
    ecken: f32,
    sinn: Sense,
}

impl<'a> KleinesBild<'a> {
    pub fn neu(name: &'a str, foto: SizedTexture) -> Self {
        Self {
            name,
            foto,
            ausschnitt: Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            ecken: 14.0,
            sinn: Sense::hover(),
        }
    }

    /// Sichtbarer Teil des Fotos, von 0 bis 1.
    pub fn ausschnitt(mut self, ausschnitt: Rect) -> Self {
        self.ausschnitt = ausschnitt;
        self
    }

    /// Einstellung „Ecken der Fotos“: 0, 14 oder 28.
    pub fn ecken(mut self, ecken: f32) -> Self {
        self.ecken = ecken;
        self
    }

    pub fn sinn(mut self, sinn: Sense) -> Self {
        self.sinn = sinn;
        self
    }
}

impl Widget for KleinesBild<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let sichtbar = self.foto.size * self.ausschnitt.size();
        let breite = ui.available_width();
        let groesse = vec2(breite, breite * sichtbar.y / sichtbar.x);
        let (lage, antwort) = ui.allocate_exact_size(groesse, self.sinn);
        antwort.widget_info(|| WidgetInfo::labeled(Role::Image, ui.is_enabled(), self.name));
        let form = RectShape::filled(lage, rund(self.ecken), Color32::WHITE)
            .with_texture(self.foto.id, self.ausschnitt);
        ui.painter().add(Shape::Rect(form));
        melden(ui.ctx(), || {
            let ganz = groesse / self.ausschnitt.size();
            let ecke = lage.min - self.ausschnitt.min.to_vec2() * ganz;
            Merkmal::neu("foto", Rect::from_min_size(ecke, ganz))
        });
        antwort
    }
}
