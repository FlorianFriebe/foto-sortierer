//! Farbtafel, Kanten und Schatten. Alle Bauteile nutzen nur diese Werte (docs/design.md, Abschnitt 2).

use egui::{Color32, CornerRadius, Painter, Rect, epaint::RectShape, pos2, vec2};

/// Akzentfarbe aus den Einstellungen. „Ja“ bleibt davon unberührt.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Akzent {
    #[default]
    Gruen,
    Blau,
    Violett,
    Kupfer,
    Grau,
}

impl Akzent {
    pub const ALLE: [Self; 5] = [
        Self::Gruen,
        Self::Blau,
        Self::Violett,
        Self::Kupfer,
        Self::Grau,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Gruen => "Grün",
            Self::Blau => "Blau",
            Self::Violett => "Violett",
            Self::Kupfer => "Kupfer",
            Self::Grau => "Grau",
        }
    }

    /// akz, aufakz, aw, aufaw
    const fn werte(self, dunkel: bool) -> [Color32; 4] {
        let werte = match (self, dunkel) {
            (Self::Gruen, false) => [0x18744a, 0xffffff, 0xcfeadb, 0x0c3f27],
            (Self::Gruen, true) => [0x5ed197, 0x052313, 0x1f4631, 0xc9f3db],
            (Self::Blau, false) => [0x1f5fa8, 0xffffff, 0xd3e4f7, 0x0c335f],
            (Self::Blau, true) => [0x86b9f5, 0x061a30, 0x1e3a59, 0xd3e6fb],
            (Self::Violett, false) => [0x6a45b0, 0xffffff, 0xe4daf7, 0x3a2170],
            (Self::Violett, true) => [0xbba0f5, 0x1b0d36, 0x3d2c62, 0xe8defc],
            (Self::Kupfer, false) => [0xa24a17, 0xffffff, 0xf7ddcd, 0x5c2606],
            (Self::Kupfer, true) => [0xf0a477, 0x2f1200, 0x55301a, 0xfbdfcf],
            (Self::Grau, false) => [0x3f4442, 0xffffff, 0xd9dddb, 0x1f2321],
            (Self::Grau, true) => [0xc9cfcc, 0x151817, 0x3a403d, 0xeceeed],
        };
        [hex(werte[0]), hex(werte[1]), hex(werte[2]), hex(werte[3])]
    }
}

/// Die Farbtafel. `auf…` ist die Schriftfarbe auf der gleichnamigen Fläche.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Farben {
    pub dunkel: bool,
    /// Fensterfläche
    pub grund: Color32,
    /// Leisten, Karten
    pub flaeche: Color32,
    /// Knöpfe in Leisten, Felder
    pub hoch: Color32,
    /// gedrückt, überfahren
    pub druck: Color32,
    /// gewählter Teil einer Umschaltung
    pub wahl: Color32,
    pub text: Color32,
    /// Nebentext
    pub leise: Color32,
    pub akz: Color32,
    pub aufakz: Color32,
    /// Fläche von Gewähltem
    pub aw: Color32,
    pub aufaw: Color32,
    /// „Ja“, immer grün
    pub ja: Color32,
    pub aufja: Color32,
    /// Nein-Zeichen
    pub rot: Color32,
    pub aufrot: Color32,
    /// Nein-Knopf
    pub rw: Color32,
    pub aufrw: Color32,
    /// Hinweiszeichen, nur für Symbole
    pub warn: Color32,
    kante_oben: Color32,
    kante_unten: Color32,
    schatten_nah: Color32,
    schatten_weit: Color32,
}

impl Farben {
    pub const fn neu(dunkel: bool, akzent: Akzent) -> Self {
        let [akz, aufakz, aw, aufaw] = akzent.werte(dunkel);
        let [ja, aufja, ..] = Akzent::Gruen.werte(dunkel);
        if dunkel {
            Self {
                dunkel,
                grund: hex(0x141414),
                flaeche: hex(0x262626),
                hoch: hex(0x363636),
                druck: hex(0x434343),
                wahl: hex(0x575757),
                text: hex(0xf4f4f3),
                leise: hex(0xb2b2af),
                akz,
                aufakz,
                aw,
                aufaw,
                ja,
                aufja,
                rot: hex(0xff9d93),
                aufrot: hex(0x3a0805),
                rw: hex(0x562824),
                aufrw: hex(0xffd9d4),
                warn: hex(0xffb648),
                kante_oben: Color32::from_rgba_premultiplied(0x17, 0x17, 0x17, 0x17),
                kante_unten: Color32::from_black_alpha(0x40),
                schatten_nah: Color32::from_black_alpha(0x66),
                schatten_weit: Color32::from_black_alpha(0xa6),
            }
        } else {
            Self {
                dunkel,
                grund: hex(0xe6e6e4),
                flaeche: hex(0xfbfbfa),
                hoch: hex(0xecece9),
                druck: hex(0xdededa),
                wahl: hex(0xffffff),
                text: hex(0x171717),
                leise: hex(0x5a5a57),
                akz,
                aufakz,
                aw,
                aufaw,
                ja,
                aufja,
                rot: hex(0xb8332b),
                aufrot: hex(0xffffff),
                rw: hex(0xfadcd8),
                aufrw: hex(0x7a1b15),
                warn: hex(0xb45f06),
                kante_oben: Color32::WHITE,
                kante_unten: Color32::from_black_alpha(0x0d),
                schatten_nah: Color32::from_black_alpha(0x14),
                schatten_weit: Color32::from_black_alpha(0x2b),
            }
        }
    }

    /// Jede Schriftfarbe mit den Flächen, auf denen sie stehen darf.
    ///
    /// `leise` steht nie auf `wahl` und `akz` als Schrift nie auf `druck` oder `wahl`: Dort wäre der
    /// Abstand zu klein. `rot` und `warn` färben nur Symbole.
    pub fn schrift_auf(&self) -> Vec<(&'static str, Color32, &'static str, Color32)> {
        let grund = ("grund", self.grund);
        let flaeche = ("flaeche", self.flaeche);
        let hoch = ("hoch", self.hoch);
        let druck = ("druck", self.druck);
        let wahl = ("wahl", self.wahl);
        let aw = ("aw", self.aw);
        let mut paare = Vec::new();
        for (name, farbe, flaechen) in [
            (
                "text",
                self.text,
                vec![grund, flaeche, hoch, druck, wahl, aw],
            ),
            ("leise", self.leise, vec![grund, flaeche, hoch, druck]),
            ("akz", self.akz, vec![grund, flaeche, hoch, aw]),
            ("aufakz", self.aufakz, vec![("akz", self.akz)]),
            ("aufaw", self.aufaw, vec![aw]),
            ("aufja", self.aufja, vec![("ja", self.ja)]),
            ("aufrot", self.aufrot, vec![("rot", self.rot)]),
            ("aufrw", self.aufrw, vec![("rw", self.rw)]),
        ] {
            paare.extend(flaechen.into_iter().map(|(f, wert)| (name, farbe, f, wert)));
        }
        paare
    }
}

const fn hex(wert: u32) -> Color32 {
    Color32::from_rgb((wert >> 16) as u8, (wert >> 8) as u8, wert as u8)
}

/// Mischt wie `color-mix(in srgb, a, b anteil)`.
pub fn mischen(a: Color32, b: Color32, anteil: f32) -> Color32 {
    let t = anteil.clamp(0.0, 1.0);
    let [a, b] = [a.to_array(), b.to_array()];
    let [r, g, blau, alpha] =
        std::array::from_fn(|i| (f32::from(a[i]) * (1.0 - t) + f32::from(b[i]) * t).round() as u8);
    Color32::from_rgba_premultiplied(r, g, blau, alpha)
}

/// Farbe mit `anteil` Deckkraft.
pub fn durchsichtig(farbe: Color32, anteil: f32) -> Color32 {
    mischen(Color32::TRANSPARENT, farbe, anteil)
}

/// Legt eine durchscheinende Farbe auf eine deckende.
pub fn auflegen(unten: Color32, oben: Color32) -> Color32 {
    let rest = 1.0 - f32::from(oben.a()) / 255.0;
    let [u, o] = [unten.to_array(), oben.to_array()];
    let [r, g, b, a] =
        std::array::from_fn(|i| (f32::from(u[i]) * rest + f32::from(o[i])).round() as u8);
    Color32::from_rgba_premultiplied(r, g, b, a)
}

/// Wie sich eine Fläche vom Grund abhebt.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tiefe {
    /// nur die Fläche
    #[default]
    Flach,
    /// Knöpfe in Leisten: innen oben heller, innen unten dunkler
    Kante,
    /// Leisten und Karten: Kante und Schatten
    Schwebend,
    /// Knöpfe in Akzentfarbe
    Kraeftig,
    /// Felder und Reglerbalken: oben ein Schatten nach innen
    Vertieft,
}

/// Farbe und Dicke je Streifen, von außen nach innen.
type Streifen<'a> = &'a [(Color32, f32)];

/// Zeichnet eine deckende Fläche mit Kante und Schatten.
pub fn flaeche(
    maler: &Painter,
    lage: Rect,
    ecken: f32,
    fuellung: Color32,
    tiefe: Tiefe,
    farben: &Farben,
) {
    if tiefe == Tiefe::Schwebend {
        schatten(
            maler,
            lage,
            ecken,
            [0.0, 1.0],
            2.0,
            0.0,
            farben.schatten_nah,
        );
        schatten(
            maler,
            lage,
            ecken,
            [0.0, 10.0],
            28.0,
            -6.0,
            farben.schatten_weit,
        );
    }
    let (oben, unten): (Streifen<'_>, Streifen<'_>) = match tiefe {
        Tiefe::Flach => (&[], &[]),
        Tiefe::Kante | Tiefe::Schwebend => {
            (&[(farben.kante_oben, 1.0)], &[(farben.kante_unten, 1.0)])
        }
        Tiefe::Kraeftig => (
            &[(Color32::from_white_alpha(0x38), 1.0)],
            &[(Color32::from_black_alpha(0x1f), 2.0)],
        ),
        Tiefe::Vertieft => (
            &[
                (Color32::from_black_alpha(0x13), 1.0),
                (Color32::from_black_alpha(0x07), 1.0),
            ],
            &[],
        ),
    };
    let mitte = lage.center().y;
    let halb_oben = Rect::from_min_max(lage.min, pos2(lage.max.x, mitte)).expand2(vec2(2.0, 0.0));
    let halb_unten = Rect::from_min_max(pos2(lage.min.x, mitte), lage.max).expand2(vec2(2.0, 0.0));
    let mut innen = lage;
    for (streifen, halb, richtung) in [(oben, halb_oben, 1.0), (unten, halb_unten, -1.0)] {
        let teil = maler.with_clip_rect(maler.clip_rect().intersect(halb));
        let mut rest = lage;
        for &(farbe, dicke) in streifen {
            teil.rect_filled(rest, rund(ecken), auflegen(fuellung, farbe));
            if richtung > 0.0 {
                rest.min.y += dicke;
                innen.min.y += dicke;
            } else {
                rest.max.y -= dicke;
                innen.max.y -= dicke;
            }
        }
    }
    maler.rect_filled(innen, rund(ecken), fuellung);
}

/// Schatten wie `box-shadow` ohne `inset`.
pub fn schatten(
    maler: &Painter,
    lage: Rect,
    ecken: f32,
    versatz: [f32; 2],
    weich: f32,
    groesser: f32,
    farbe: Color32,
) {
    let lage = lage.translate(versatz.into()).expand(groesser);
    if lage.is_positive() {
        let ecken = rund((ecken + groesser).max(0.0));
        maler.add(RectShape::filled(lage, ecken, farbe).with_blur_width(weich));
    }
}

/// Eckenrundung aus einer Kommazahl, zum Beispiel mitten in einer Bewegung.
pub fn rund(ecken: f32) -> CornerRadius {
    CornerRadius::same(ecken.round().clamp(0.0, 255.0) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn helligkeit(farbe: Color32) -> f64 {
        let linear = |wert: u8| {
            let wert = f64::from(wert) / 255.0;
            if wert <= 0.04045 {
                wert / 12.92
            } else {
                ((wert + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(farbe.r()) + 0.7152 * linear(farbe.g()) + 0.0722 * linear(farbe.b())
    }

    fn kontrast(a: Color32, b: Color32) -> f64 {
        let (a, b) = (helligkeit(a), helligkeit(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    fn als_hex(farbe: Color32) -> String {
        format!("#{:02x}{:02x}{:02x}", farbe.r(), farbe.g(), farbe.b())
    }

    /// Liest die Tabelle aus docs/design.md, damit Doku und Programm nicht auseinanderlaufen.
    #[test]
    fn farben_entsprechen_der_tabelle_im_design() {
        let design = include_str!("../../../docs/design.md");
        let mut gelesen = 0;
        for (spalte, dunkel) in [(2, false), (3, true)] {
            let f = Farben::neu(dunkel, Akzent::Gruen);
            for (name, werte) in [
                ("grund", vec![f.grund]),
                ("flaeche", vec![f.flaeche]),
                ("hoch", vec![f.hoch]),
                ("druck", vec![f.druck]),
                ("wahl", vec![f.wahl]),
                ("text", vec![f.text]),
                ("leise", vec![f.leise]),
                ("akz / aufakz", vec![f.akz, f.aufakz]),
                ("aw / aufaw", vec![f.aw, f.aufaw]),
                ("rot / aufrot", vec![f.rot, f.aufrot]),
                ("rw / aufrw", vec![f.rw, f.aufrw]),
                ("warn", vec![f.warn]),
            ] {
                let zeile = design
                    .lines()
                    .find(|z| z.starts_with(&format!("| {name} |")))
                    .unwrap_or_else(|| panic!("{name} fehlt in docs/design.md"));
                let soll = zeile
                    .split('|')
                    .nth(spalte)
                    .unwrap()
                    .replace(['`', ' '], "");
                let ist: Vec<_> = werte.into_iter().map(als_hex).collect();
                assert_eq!(ist.join("/"), soll, "{name}, dunkel: {dunkel}");
                gelesen += 1;
            }
        }
        assert_eq!(gelesen, 24);
    }

    /// Vergleicht die Akzente mit `AKZ` im Prototyp.
    #[test]
    fn akzente_entsprechen_dem_prototyp() {
        let prototyp = include_str!("../../../docs/design/prototyp/app.js");
        let tafel = prototyp.split("AKZ={").nth(1).unwrap();
        let tafel = tafel.split("]}").next().unwrap();
        let eintraege: Vec<_> = tafel.split("],").collect();
        assert_eq!(eintraege.len(), Akzent::ALLE.len());
        for (akzent, eintrag) in Akzent::ALLE.into_iter().zip(eintraege) {
            assert!(eintrag.contains(&format!("'{}'", akzent.name())));
            let paare: Vec<Vec<String>> = eintrag
                .split("light-dark(")
                .skip(1)
                .map(|p| {
                    let p = p.split(')').next().unwrap();
                    p.split(',').map(|w| w.replace("#fff", "#ffffff")).collect()
                })
                .map(|p: Vec<String>| p.iter().map(|w| w[..7].to_owned()).collect())
                .collect();
            for (i, dunkel) in [false, true].into_iter().enumerate() {
                let ist = akzent.werte(dunkel).map(als_hex);
                let soll: Vec<_> = paare.iter().map(|p| p[i].clone()).collect();
                assert_eq!(ist.to_vec(), soll, "{akzent:?}, dunkel: {dunkel}");
            }
        }
    }

    #[test]
    fn ja_bleibt_immer_gruen() {
        for dunkel in [false, true] {
            let gruen = Farben::neu(dunkel, Akzent::Gruen);
            for akzent in Akzent::ALLE {
                let f = Farben::neu(dunkel, akzent);
                assert_eq!((f.ja, f.aufja), (gruen.akz, gruen.aufakz));
            }
        }
    }

    #[test]
    fn schrift_ist_auf_jeder_flaeche_lesbar() {
        let mut geprueft = 0;
        for dunkel in [false, true] {
            for akzent in Akzent::ALLE {
                let farben = Farben::neu(dunkel, akzent);
                for (schrift, vorn, flaeche, hinten) in farben.schrift_auf() {
                    let wert = kontrast(vorn, hinten);
                    assert!(
                        wert >= 4.5,
                        "{schrift} auf {flaeche}: {wert:.2}, {akzent:?}, dunkel: {dunkel}"
                    );
                    geprueft += 1;
                }
                // Hinweiszeichen sind Symbole, dafür genügen 3 : 1
                for flaeche in [farben.grund, farben.flaeche, farben.hoch] {
                    assert!(kontrast(farben.warn, flaeche) >= 3.0);
                    assert!(kontrast(farben.rot, flaeche) >= 3.0);
                }
            }
        }
        assert_eq!(geprueft, 190);
    }

    #[test]
    fn mischen_und_auflegen() {
        let grau = mischen(Color32::BLACK, Color32::WHITE, 0.5);
        assert_eq!(grau, Color32::from_rgb(128, 128, 128));
        assert_eq!(durchsichtig(Color32::WHITE, 0.0), Color32::TRANSPARENT);
        assert_eq!(auflegen(grau, Color32::TRANSPARENT), grau);
        assert_eq!(auflegen(grau, Color32::WHITE), Color32::WHITE);
        let dunkler = auflegen(Color32::WHITE, Color32::from_black_alpha(51));
        assert_eq!(dunkler, Color32::from_rgb(204, 204, 204));
    }
}
