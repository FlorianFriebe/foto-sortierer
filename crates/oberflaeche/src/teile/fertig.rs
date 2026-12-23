//! Ein fertiges Bild, wie es gespeichert würde: gedreht, zugeschnitten, mit Rand und Text.
//!
//! Überall gleich gezeichnet, auf der Karte, im Flug und klein. Die Grafikkarte schneidet und
//! dreht, deshalb kostet eine neue Lage nichts.

use egui::{
    Color32, CornerRadius, Painter, Pos2, Rect, TextureId, Vec2,
    emath::Rot2,
    epaint::{Mesh, Vertex},
    load::SizedTexture,
    pos2, vec2,
};
use kern::{
    auswahl::{FotoId, Rand},
    zuschnitt::{self, Zuschnitt},
    zustand::Zustand,
};

use crate::{
    bewegung::Bewegbar,
    bilder::{Bilder, Fassung},
    farben::schattenform,
};

const EINS: Rect = Rect {
    min: Pos2::ZERO,
    max: Pos2 { x: 1.0, y: 1.0 },
};

/// Welcher Teil eines Fotos zu sehen ist, auch gedreht. Orte im aufrechten Foto von 0 bis 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sicht {
    /// was links oben liegt
    ecke: Pos2,
    /// von dort zur rechten und zur unteren Kante
    rechts: Vec2,
    unten: Vec2,
}

impl Sicht {
    pub const GANZ: Self = Self {
        ecke: Pos2::ZERO,
        rechts: Vec2::RIGHT,
        unten: Vec2::DOWN,
    };

    pub fn von(z: &Zuschnitt) -> Self {
        let [links_oben, rechts_oben, _, links_unten] = z.ecken().map(Pos2::from);
        Self {
            ecke: links_oben,
            rechts: rechts_oben - links_oben,
            unten: links_unten - links_oben,
        }
    }

    /// Ort im Foto zu einer Stelle in der Sicht, beide von 0 bis 1.
    fn punkt(&self, an: Pos2) -> Pos2 {
        self.ecke + self.rechts * an.x + self.unten * an.y
    }

    /// Nur einen Teil davon, `lage` von 0 bis 1.
    pub fn teil(&self, lage: Rect) -> Self {
        Self {
            ecke: self.punkt(lage.min),
            rechts: self.rechts * lage.width(),
            unten: self.unten * lage.height(),
        }
    }

    /// Breite durch Höhe, wenn das Foto selbst so groß ist.
    fn verhaeltnis(&self, foto: Vec2) -> f32 {
        (self.rechts * foto).length() / (self.unten * foto).length().max(1e-6)
    }
}

impl From<Rect> for Sicht {
    fn from(lage: Rect) -> Self {
        Self::GANZ.teil(lage)
    }
}

impl Bewegbar for Sicht {
    fn zwischen(von: Self, nach: Self, t: f32) -> Self {
        Self {
            ecke: Pos2::zwischen(von.ecke, nach.ecke, t),
            rechts: Vec2::zwischen(von.rechts, nach.rechts, t),
            unten: Vec2::zwischen(von.unten, nach.unten, t),
        }
    }
}

/// Was bei „Ganz“ neben dem Foto zu sehen ist.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Rundum {
    Nichts,
    Farbe(Color32),
    Bild(TextureId),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FertigesBild {
    foto: SizedTexture,
    pub sicht: Sicht,
    /// wo das Foto im Bild liegt, von 0 bis 1
    pub feld: Rect,
    rundum: Rundum,
    text: Option<TextureId>,
}

impl FertigesBild {
    /// Nur ein Ausschnitt eines Fotos, ohne Rand und Text.
    pub fn neu(foto: SizedTexture, sicht: impl Into<Sicht>) -> Self {
        Self {
            foto,
            sicht: sicht.into(),
            feld: EINS,
            rundum: Rundum::Nichts,
            text: None,
        }
    }

    /// Das Bild, das aus diesem Foto in der offenen Auswahl würde. `None`, solange nichts davon
    /// geladen ist.
    pub fn von(z: &Zustand, bilder: &Bilder, foto: &FotoId) -> Option<Self> {
        Self::mit(z, bilder, foto, bilder.bestes(foto)?)
    }

    /// Wie [`Self::von`], immer aus dem Vorschaubild. Für alles, was klein bleibt.
    pub fn klein(z: &Zustand, bilder: &Bilder, foto: &FotoId) -> Option<Self> {
        Self::mit(z, bilder, foto, bilder.holen(foto, Fassung::Klein)?)
    }

    fn mit(z: &Zustand, bilder: &Bilder, foto: &FotoId, textur: SizedTexture) -> Option<Self> {
        let zuschnitt = zuschnitt_von(z, foto, Some(textur.size))?;
        let mut bild = Self::neu(textur, Sicht::von(&zuschnitt));
        if zuschnitt.ganz {
            let [x, y, b, h] = zuschnitt.foto_im_bild();
            bild.feld = Rect::from_min_size(pos2(x, y), vec2(b, h));
            let rand = z.aktiv().map(|a| z.bearbeitung(a, foto).rand);
            bild.rundum = match rand {
                Some(Rand::Schwarz) => Rundum::Farbe(Color32::BLACK),
                Some(Rand::Weiss) => Rundum::Farbe(Color32::WHITE),
                _ => match bilder.holen(foto, Fassung::Rand) {
                    Some(rand) => Rundum::Bild(rand.id),
                    None => Rundum::Farbe(Color32::from_gray(60)),
                },
            };
        }
        bild.text = bilder.holen(foto, Fassung::Text).map(|t| t.id);
        Some(bild)
    }

    pub fn ohne_text(mut self) -> Self {
        self.text = None;
        self
    }

    /// Dasselbe Bild mit anderen Farben, etwa für das Foto dahinter.
    pub fn textur(mut self, foto: SizedTexture) -> Self {
        self.foto = foto;
        self
    }

    /// Schneidet mittig so zu, dass nichts verzerrt wird, wenn das Feld eine andere Form hat.
    pub fn fuellend(mut self, feld: Vec2) -> Self {
        if self.feld != EINS {
            return self;
        }
        let hat = self.sicht.verhaeltnis(self.foto.size);
        let soll = feld.x / feld.y.max(1e-6);
        let anteil = vec2((soll / hat).min(1.0), (hat / soll).min(1.0));
        self.sicht = self
            .sicht
            .teil(Rect::from_center_size(EINS.center(), anteil));
        self
    }

    /// `drehung` in Grad um die Mitte, `farbe` ist Weiß oder durchscheinendes Weiß.
    pub fn malen(&self, maler: &Painter, lage: Rect, ecken: f32, drehung: f32, farbe: Color32) {
        if !lage.is_positive() {
            return;
        }
        let form = Form {
            lage,
            ecken: ecken.clamp(0.5, lage.size().min_elem() / 2.0),
            drehung: Rot2::from_angle(drehung.to_radians()),
        };
        match self.rundum {
            Rundum::Nichts => {}
            Rundum::Farbe(f) => {
                let f = f.gamma_multiply(farbe.a() as f32 / 255.0);
                maler.add(form.netz(TextureId::default(), |_| egui::epaint::WHITE_UV, f));
            }
            Rundum::Bild(rand) => {
                maler.add(form.netz(rand, |an| an, farbe));
            }
        }
        if self.feld == EINS {
            maler.add(form.netz(self.foto.id, |an| self.sicht.punkt(an), farbe));
        } else {
            maler.add(form.netz_in(self.foto.id, self.feld, &self.sicht, farbe));
        }
        if let Some(text) = self.text {
            maler.add(form.netz(text, |an| an, farbe));
        }
    }
}

/// Ausschnitt, der für ein Foto in der offenen Auswahl gilt. `ersatz` ist die Größe eines Bildes
/// davon, solange die des Fotos noch nicht bekannt ist.
pub fn zuschnitt_von(z: &Zustand, foto: &FotoId, ersatz: Option<Vec2>) -> Option<Zuschnitt> {
    let auswahl = z.aktiv()?;
    let info = z.foto(foto)?;
    let groesse = match (info.breite, ersatz) {
        (0, Some(e)) => (e.x as u32, e.y as u32),
        (0, None) => (3, 2),
        _ => (info.breite, info.hoehe),
    };
    let bearbeitung = z.bearbeitung(auswahl, foto);
    Some(zuschnitt::lage(groesse, &bearbeitung, &auswahl.rahmen))
}

/// Rechteck mit runden Ecken, um seine Mitte gedreht. `RectShape` dreht nur den Umriss, nicht das
/// Bild darin.
struct Form {
    lage: Rect,
    ecken: f32,
    drehung: Rot2,
}

/// Punkte je Ecke
const JE_ECKE: usize = 8;
/// weicher Rand
const WEICH: f32 = 0.5;

impl Form {
    fn ort(&self, vom_mittelpunkt: Vec2) -> Pos2 {
        self.lage.center() + self.drehung * vom_mittelpunkt
    }

    /// Umriss, `mehr` weiter außen.
    fn umriss(&self, mehr: f32) -> impl Iterator<Item = Vec2> + '_ {
        let halb = self.lage.size() / 2.0 - Vec2::splat(self.ecken);
        let seiten = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
        seiten.into_iter().enumerate().flat_map(move |(ecke, s)| {
            (0..=JE_ECKE).map(move |i| {
                let winkel = (ecke as f32 + i as f32 / JE_ECKE as f32) * std::f32::consts::FRAC_PI_2;
                halb * Vec2::from(s) + Vec2::angled(winkel) * (self.ecken + mehr)
            })
        })
    }

    /// `bild` sagt zu einer Stelle in der Form von 0 bis 1, was dort zu sehen ist.
    fn netz(&self, textur: TextureId, bild: impl Fn(Pos2) -> Pos2, farbe: Color32) -> Mesh {
        let mut netz = Mesh::with_texture(textur);
        let mut punkt = |ort: Vec2, color| {
            netz.vertices.push(Vertex {
                pos: self.ort(ort),
                uv: bild((ort / self.lage.size() + Vec2::splat(0.5)).to_pos2()),
                color,
            });
        };
        punkt(Vec2::ZERO, farbe);
        for (innen, aussen) in self.umriss(-WEICH).zip(self.umriss(WEICH)) {
            punkt(innen, farbe);
            punkt(aussen, Color32::TRANSPARENT);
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

    /// Nur der Teil der Form, der in `feld` liegt.
    fn netz_in(&self, textur: TextureId, feld: Rect, sicht: &Sicht, farbe: Color32) -> Mesh {
        let groesse = self.lage.size();
        let mut punkte: Vec<Pos2> = self
            .umriss(0.0)
            .map(|p| (p / groesse + Vec2::splat(0.5)).to_pos2())
            .collect();
        for (achse, grenze, richtung) in [
            (0, feld.min.x, 1.0),
            (0, feld.max.x, -1.0),
            (1, feld.min.y, 1.0),
            (1, feld.max.y, -1.0),
        ] {
            let innen = |p: Pos2| (p[achse] - grenze) * richtung;
            let bisher = std::mem::take(&mut punkte);
            for (i, &p) in bisher.iter().enumerate() {
                let vorher = bisher[(i + bisher.len() - 1) % bisher.len()];
                let (a, b) = (innen(vorher), innen(p));
                if (a < 0.0) != (b < 0.0) {
                    punkte.push(vorher + (p - vorher) * (a / (a - b)));
                }
                if b >= 0.0 {
                    punkte.push(p);
                }
            }
        }
        let mut netz = Mesh::with_texture(textur);
        for p in &punkte {
            netz.vertices.push(Vertex {
                pos: self.ort((p.to_vec2() - Vec2::splat(0.5)) * groesse),
                uv: sicht.punkt(((*p - feld.min) / feld.size()).to_pos2()),
                color: farbe,
            });
        }
        for i in 2..punkte.len() as u32 {
            netz.add_triangle(0, i - 1, i);
        }
        netz
    }
}

/// Schatten unter einem gedrehten Bild. Er dreht sich mit, wie im Browser.
pub fn schatten(
    maler: &Painter,
    lage: Rect,
    ecken: f32,
    drehung: f32,
    (versatz, weich, groesser): (f32, f32, f32),
    farbe: Color32,
) {
    let winkel = drehung.to_radians();
    let weg = Rot2::from_angle(winkel) * vec2(0.0, versatz);
    let formen = schattenform(lage, ecken, weg.into(), weich, groesser, farbe);
    for form in formen.into_iter().flatten() {
        maler.add(form.with_angle(winkel));
    }
}

/// Einstellung „Ecken der Fotos“.
pub fn ecken(z: &Zustand) -> f32 {
    use kern::einstellungen::Ecken;
    match z.einstellungen.aussehen.ecken {
        Ecken::Gerade => 0.0,
        Ecken::Leicht => 14.0,
        Ecken::Rund => 28.0,
    }
}

/// Runde Ecken als Wert für Formen von egui.
pub fn runde_ecken(z: &Zustand) -> CornerRadius {
    crate::farben::rund(ecken(z))
}

#[cfg(test)]
mod tests {
    use super::*;
    use kern::auswahl::{Bearbeitung, Lage, Rahmen};

    fn nah(a: Pos2, b: Pos2) -> bool {
        a.distance(b) < 1e-4
    }

    #[test]
    fn sicht_folgt_drehung_und_ausschnitt() {
        let rahmen = Rahmen::default();
        let quer = zuschnitt::lage((3000, 2000), &Bearbeitung::default(), &rahmen);
        let sicht = Sicht::von(&quer);
        assert!((sicht.verhaeltnis(vec2(300.0, 200.0)) - quer.verhaeltnis).abs() < 1e-3);
        let gedreht = Bearbeitung {
            drehung: 1,
            lage: Lage::Ganz,
            ..Bearbeitung::default()
        };
        let sicht = Sicht::von(&zuschnitt::lage((3000, 2000), &gedreht, &rahmen));
        // nach rechts gedreht liegt links oben, was vorher links unten lag
        assert!(nah(sicht.punkt(Pos2::ZERO), pos2(0.0, 1.0)));
        assert!(nah(sicht.punkt(pos2(1.0, 0.0)), pos2(0.0, 0.0)));
    }

    #[test]
    fn foto_wird_unterwegs_nicht_verzerrt() {
        let foto = SizedTexture::new(TextureId::default(), [300.0, 200.0]);
        for feld in [vec2(300.0, 200.0), vec2(100.0, 100.0), vec2(40.0, 400.0)] {
            let bild = FertigesBild::neu(foto, Sicht::GANZ).fuellend(feld);
            assert!((bild.sicht.verhaeltnis(foto.size) - feld.x / feld.y).abs() < 1e-3);
            assert!(bild.sicht.rechts.x <= 1.0001 && bild.sicht.unten.y <= 1.0001);
        }
    }

    #[test]
    fn foto_mit_rand_bleibt_in_seinem_feld() {
        let form = Form {
            lage: Rect::from_min_size(pos2(10.0, 20.0), vec2(200.0, 100.0)),
            ecken: 14.0,
            drehung: Rot2::IDENTITY,
        };
        let feld = Rect::from_min_max(pos2(0.25, 0.0), pos2(0.75, 1.0));
        let netz = form.netz_in(TextureId::default(), feld, &Sicht::GANZ, Color32::WHITE);
        let kasten = netz.calc_bounds();
        assert!(nah(kasten.min, pos2(60.0, 20.0)) && nah(kasten.max, pos2(160.0, 120.0)));
        for v in &netz.vertices {
            assert!(EINS.expand(1e-4).contains(v.uv), "{:?}", v.uv);
        }
    }
}
