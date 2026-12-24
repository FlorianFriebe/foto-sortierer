//! Ein fertiges Bild, wie es gespeichert würde: gedreht, zugeschnitten, mit Rand und Text.
//!
//! Überall gleich gezeichnet, auf der Karte, im Flug und klein. Die Grafikkarte schneidet und
//! dreht, deshalb kostet eine neue Lage nichts.

use egui::{
    Color32, Painter, Pos2, Rect, TextureId, Vec2,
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

/// Welcher Teil eines Fotos zu sehen ist, auch gedreht. Gemessen in Höhen des aufrechten Fotos.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sicht {
    /// Breite des aufrechten Fotos
    foto: f32,
    mitte: Pos2,
    /// Richtung der oberen Kante im Foto
    winkel: f32,
    groesse: Vec2,
}

impl Sicht {
    /// Teil eines aufrechten Fotos, `teil` von 0 bis 1.
    pub fn neu(foto: Vec2, teil: Rect) -> Self {
        let foto = foto.x / foto.y.max(1e-6);
        let mass = vec2(foto, 1.0);
        Self {
            foto,
            mitte: (teil.center().to_vec2() * mass).to_pos2(),
            winkel: 0.0,
            groesse: teil.size() * mass,
        }
    }

    pub fn von(z: &Zuschnitt) -> Self {
        let foto = if z.drehung % 2 == 1 {
            1.0 / z.foto
        } else {
            z.foto
        };
        let mass = vec2(foto, 1.0);
        let [links_oben, rechts_oben, rechts_unten, _] = z
            .ecken()
            .map(|e| (Pos2::from(e).to_vec2() * mass).to_pos2());
        let (oben, rechts) = (rechts_oben - links_oben, rechts_unten - rechts_oben);
        Self {
            foto,
            mitte: links_oben + (rechts_unten - links_oben) / 2.0,
            winkel: oben.angle(),
            groesse: vec2(oben.length(), rechts.length()),
        }
    }

    /// Das ganze gedrehte Foto, wie es beim Zuschneiden liegt.
    pub fn ungeschnitten(zuschnitt: &Zuschnitt) -> Self {
        Self::von(&Zuschnitt {
            x: 0.0,
            y: 0.0,
            breite: 1.0,
            hoehe: 1.0,
            ..*zuschnitt
        })
    }

    /// Ort im aufrechten Foto zu einer Stelle in der Sicht, beide von 0 bis 1.
    fn punkt(&self, an: Pos2) -> Pos2 {
        let weg = (an - EINS.center()) * self.groesse;
        let ort = self.mitte + Rot2::from_angle(self.winkel) * weg;
        pos2(ort.x / self.foto, ort.y)
    }

    /// Wo das ganze Foto liegt, wenn diese Sicht `lage` füllt.
    pub fn foto_lage(&self, lage: Rect) -> Rect {
        let zurueck = Rot2::from_angle(-self.winkel);
        let ecken = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|(x, y)| {
            let weg = zurueck * (pos2(x * self.foto, y) - self.mitte);
            lage.center() + weg / self.groesse * lage.size()
        });
        Rect::from_points(&ecken)
    }

    /// Verkleinert, bis nichts mehr neben dem Foto liegt.
    fn im_foto(mut self) -> Self {
        let (sin, cos) = self.winkel.sin_cos();
        let (b, h) = (self.groesse.x / 2.0, self.groesse.y / 2.0);
        let halb = vec2(cos.abs() * b + sin.abs() * h, sin.abs() * b + cos.abs() * h);
        let platz = vec2(
            self.mitte.x.min(self.foto - self.mitte.x),
            self.mitte.y.min(1.0 - self.mitte.y),
        );
        let faktor = (platz / halb.max(Vec2::splat(1e-6))).min_elem();
        self.groesse *= faktor.clamp(0.01, 1.0);
        self
    }
}

impl Bewegbar for Sicht {
    fn zwischen(von: Self, nach: Self, t: f32) -> Self {
        // auf dem kürzeren Weg herum
        let weg = egui::emath::normalized_angle(nach.winkel - von.winkel);
        let sicht = Self {
            foto: f32::zwischen(von.foto, nach.foto, t),
            mitte: Pos2::zwischen(von.mitte, nach.mitte, t),
            winkel: von.winkel + weg * t,
            groesse: Vec2::zwischen(von.groesse, nach.groesse, t),
        };
        if weg.abs() > 1e-3 {
            sicht.im_foto()
        } else {
            sicht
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
    sicht: Sicht,
    /// wo das Foto im Bild liegt, von 0 bis 1
    feld: Rect,
    rundum: Rundum,
    text: Option<TextureId>,
}

impl FertigesBild {
    /// Nur ein Ausschnitt eines Fotos, ohne Rand und Text.
    pub fn neu(foto: SizedTexture, sicht: Sicht) -> Self {
        Self {
            foto,
            sicht,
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
        let klein = bilder.holen(foto, Fassung::Klein);
        let textur = bilder.holen(foto, Fassung::KleinBearbeitet).or(klein)?;
        Self::mit(z, bilder, foto, textur)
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

    /// Zeigt einen anderen Teil des Fotos an einer anderen Stelle im Bild, für Bewegungen.
    pub(crate) fn zeigen(self, sicht: Sicht, feld: Rect) -> Self {
        Self {
            sicht,
            feld,
            ..self
        }
    }

    /// Etwas näher heran, die Form bleibt. Für das Überfahren.
    pub(crate) fn naeher(mut self, faktor: f32) -> Self {
        if self.feld == EINS {
            self.sicht.groesse /= faktor.max(1.0);
        } else {
            let mitte = EINS.center();
            let rand = |p: Pos2| mitte + (p - mitte) * faktor;
            self.feld = Rect::from_min_max(rand(self.feld.min), rand(self.feld.max));
        }
        self
    }

    pub fn ohne_text(mut self) -> Self {
        self.text = None;
        self
    }

    pub(crate) fn hat_text(&self) -> bool {
        self.text.is_some()
    }

    /// Wo das ganze Foto liegt, auch was abgeschnitten ist, wenn das Bild `lage` füllt.
    pub fn foto_lage(&self, lage: Rect) -> Rect {
        let feld = Rect::from_min_size(
            lage.min + self.feld.min.to_vec2() * lage.size(),
            self.feld.size() * lage.size(),
        );
        self.sicht.foto_lage(feld)
    }

    /// Dasselbe Bild mit anderen Farben, etwa für das Foto dahinter.
    pub fn textur(mut self, foto: SizedTexture) -> Self {
        self.foto = foto;
        self
    }

    /// Schneidet mittig so zu, dass nichts verzerrt wird, wenn das Feld eine andere Form hat.
    pub fn fuellend(mut self, feld: Vec2) -> Self {
        if self.feld == EINS {
            let hat = self.sicht.groesse.x / self.sicht.groesse.y;
            let soll = feld.x / feld.y.max(1e-6);
            let anteil = vec2((soll / hat).min(1.0), (hat / soll).min(1.0));
            self.sicht.groesse = self.sicht.groesse * anteil;
        }
        self
    }

    /// `drehung` in Grad um die Mitte, `farbe` ist Weiß oder durchscheinendes Weiß.
    pub fn malen(&self, maler: &Painter, lage: Rect, ecken: f32, drehung: f32, farbe: Color32) {
        if !lage.is_positive() {
            return;
        }
        let form = Form::neu(lage, ecken, drehung);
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
    fn neu(lage: Rect, ecken: f32, drehung: f32) -> Self {
        Self {
            lage,
            ecken: ecken.max(WEICH).min(lage.size().min_elem() / 2.0),
            drehung: Rot2::from_angle(drehung.to_radians()),
        }
    }

    fn ort(&self, vom_mittelpunkt: Vec2) -> Pos2 {
        self.lage.center() + self.drehung * vom_mittelpunkt
    }

    /// Umriss, `mehr` weiter außen.
    fn umriss(&self, mehr: f32) -> impl Iterator<Item = Vec2> + '_ {
        let halb = self.lage.size() / 2.0 - Vec2::splat(self.ecken);
        let seiten = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
        seiten.into_iter().enumerate().flat_map(move |(ecke, s)| {
            (0..=JE_ECKE).map(move |i| {
                let winkel =
                    (ecke as f32 + i as f32 / JE_ECKE as f32) * std::f32::consts::FRAC_PI_2;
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

/// Rechteck mit runden Ecken in einer Farbe, wie [`FertigesBild::malen`].
pub fn flaeche(maler: &Painter, lage: Rect, ecken: f32, drehung: f32, farbe: Color32) {
    if lage.is_positive() {
        let form = Form::neu(lage, ecken, drehung);
        let weiss = |_| egui::epaint::WHITE_UV;
        maler.add(form.netz(TextureId::default(), weiss, farbe));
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

#[cfg(test)]
mod tests {
    use super::*;
    use kern::auswahl::{Bearbeitung, Lage, Rahmen};

    fn nah(a: Pos2, b: Pos2) -> bool {
        a.distance(b) < 1e-4
    }

    #[test]
    fn sicht_zeigt_dasselbe_wie_der_zuschnitt() {
        let rahmen = Rahmen::default();
        for (drehung, begradigen, zoom) in
            [(0, 0.0, 1.0), (1, 0.0, 2.0), (2, 9.0, 1.0), (3, -20.0, 3.0)]
        {
            let bearbeitung = Bearbeitung {
                drehung,
                begradigen,
                zoom,
                mitte: [0.2, 0.9],
                ..Bearbeitung::default()
            };
            let zuschnitt = zuschnitt::lage((3000, 2000), &bearbeitung, &rahmen);
            let sicht = Sicht::von(&zuschnitt);
            for an in [[0.0, 0.0], [1.0, 0.0], [0.3, 0.8]] {
                let soll = Pos2::from(zuschnitt.ins_foto(an));
                let ist = sicht.punkt(an.into());
                assert!(nah(ist, soll), "{bearbeitung:?}: {ist:?} statt {soll:?}");
            }
        }
    }

    #[test]
    fn beim_drehen_erscheint_nichts_neben_dem_foto() {
        let sicht = |drehung| {
            let b = Bearbeitung {
                drehung,
                lage: Lage::Ganz,
                ..Bearbeitung::default()
            };
            Sicht::von(&zuschnitt::lage((3000, 2000), &b, &Rahmen::default()))
        };
        for (von, nach) in [(0, 1), (3, 0), (1, 0), (0, 2)] {
            for i in 0..=10 {
                let hier = Sicht::zwischen(sicht(von), sicht(nach), i as f32 / 10.0);
                for ecke in [
                    pos2(0.0, 0.0),
                    pos2(1.0, 0.0),
                    pos2(1.0, 1.0),
                    pos2(0.0, 1.0),
                ] {
                    let p = hier.punkt(ecke);
                    assert!(
                        EINS.expand(1e-3).contains(p),
                        "{von} nach {nach}, {i}: {p:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn foto_wird_unterwegs_nicht_verzerrt() {
        let foto = SizedTexture::new(TextureId::default(), [300.0, 200.0]);
        for feld in [vec2(300.0, 200.0), vec2(100.0, 100.0), vec2(40.0, 400.0)] {
            let bild = FertigesBild::neu(foto, Sicht::neu(foto.size, EINS)).fuellend(feld);
            let hat = bild.sicht.groesse;
            assert!((hat.x / hat.y - feld.x / feld.y).abs() < 1e-3);
            assert!(hat.x <= 1.5001 && hat.y <= 1.0001);
        }
    }

    #[test]
    fn ganzes_foto_ragt_aus_dem_ausschnitt() {
        let lage = Rect::from_min_size(pos2(183.1, 76.0), vec2(913.8, 514.0));
        let z = zuschnitt::lage((3000, 2000), &Bearbeitung::default(), &Rahmen::default());
        let foto = Sicht::von(&z).foto_lage(lage);
        assert!((foto.width() - 913.8).abs() < 0.1 && (foto.height() - 609.2).abs() < 0.3);
        assert!((foto.min.y - 28.4).abs() < 0.2, "{foto:?}");
    }

    #[test]
    fn foto_mit_rand_bleibt_in_seinem_feld() {
        let form = Form {
            lage: Rect::from_min_size(pos2(10.0, 20.0), vec2(200.0, 100.0)),
            ecken: 14.0,
            drehung: Rot2::IDENTITY,
        };
        let feld = Rect::from_min_max(pos2(0.25, 0.0), pos2(0.75, 1.0));
        let ganz = Sicht::neu(vec2(3.0, 2.0), EINS);
        let netz = form.netz_in(TextureId::default(), feld, &ganz, Color32::WHITE);
        let kasten = netz.calc_bounds();
        assert!(nah(kasten.min, pos2(60.0, 20.0)) && nah(kasten.max, pos2(160.0, 120.0)));
        for v in &netz.vertices {
            assert!(EINS.expand(1e-4).contains(v.uv), "{:?}", v.uv);
        }
    }
}
