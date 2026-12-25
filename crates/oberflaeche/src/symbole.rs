//! Symbole aus Phosphor, kräftig und gefüllt, dazu das Kreuz für „Nein“ und die Ausrichtung.

use crate::schrift;
use egui::{Align2, Color32, FontId, Painter, Pos2, Shape, Stroke, epaint::TextShape, vec2};

/// Alle Symbole des Programms. Die Schrift enthält nur diese, siehe tools/schriften.py.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Symbol {
    Herz,
    Kreuz,
    Haken,
    Entfernen,
    Rueckgaengig,
    Drehen,
    Format,
    Text,
    Regler,
    Zuschnitt,
    Licht,
    Ordner,
    OrdnerOffen,
    OrdnerPlus,
    Bild,
    Bilder,
    Haus,
    Zahnrad,
    Plus,
    Minus,
    Abspielen,
    Aufklappen,
    Zurueck,
    Weiter,
    Ziel,
    Datum,
    Ort,
    Notiz,
    Zauberstab,
    Serie,
    Stift,
    Tasten,
    Rahmen,
    Schild,
    Uhr,
    Bedienung,
    Info,
    Palette,
    Kopie,
    Pfeil,
    Griff,
    Nummer,
    Qualitaet,
    Vollansicht,
    VollansichtAus,
    Warnung,
    Funkeln,
    Zuruecksetzen,
    Linie,
    Hilfe,
    Pause,
}

impl Symbol {
    pub const ALLE: [Self; 51] = [
        Self::Herz,
        Self::Kreuz,
        Self::Haken,
        Self::Entfernen,
        Self::Rueckgaengig,
        Self::Drehen,
        Self::Format,
        Self::Text,
        Self::Regler,
        Self::Zuschnitt,
        Self::Licht,
        Self::Ordner,
        Self::OrdnerOffen,
        Self::OrdnerPlus,
        Self::Bild,
        Self::Bilder,
        Self::Haus,
        Self::Zahnrad,
        Self::Plus,
        Self::Minus,
        Self::Abspielen,
        Self::Aufklappen,
        Self::Zurueck,
        Self::Weiter,
        Self::Ziel,
        Self::Datum,
        Self::Ort,
        Self::Notiz,
        Self::Zauberstab,
        Self::Serie,
        Self::Stift,
        Self::Tasten,
        Self::Rahmen,
        Self::Schild,
        Self::Uhr,
        Self::Bedienung,
        Self::Info,
        Self::Palette,
        Self::Kopie,
        Self::Pfeil,
        Self::Griff,
        Self::Nummer,
        Self::Qualitaet,
        Self::Vollansicht,
        Self::VollansichtAus,
        Self::Warnung,
        Self::Funkeln,
        Self::Zuruecksetzen,
        Self::Linie,
        Self::Hilfe,
        Self::Pause,
    ];

    /// Zeichen in der Symbolschrift. Der Name dahinter ist der von Phosphor.
    pub const fn zeichen(self) -> char {
        match self {
            Self::Herz => '\u{e2a8}',           // heart
            Self::Kreuz => '\u{e4f6}',          // x
            Self::Haken => '\u{eba6}',          // check-fat
            Self::Entfernen => '\u{e4a6}',      // trash
            Self::Rueckgaengig => '\u{e08a}',   // arrow-u-up-left
            Self::Drehen => '\u{e036}',         // arrow-clockwise
            Self::Format => '\u{e3f0}',         // rectangle
            Self::Text => '\u{e6ee}',           // text-aa
            Self::Regler => '\u{e434}',         // sliders-horizontal
            Self::Zuschnitt => '\u{e1d4}',      // crop
            Self::Licht => '\u{e472}',          // sun
            Self::Ordner => '\u{e24a}',         // folder
            Self::OrdnerOffen => '\u{e256}',    // folder-open
            Self::OrdnerPlus => '\u{e258}',     // folder-plus
            Self::Bild => '\u{e2ca}',           // image
            Self::Bilder => '\u{e836}',         // images
            Self::Haus => '\u{e2c2}',           // house
            Self::Zahnrad => '\u{e272}',        // gear-six
            Self::Plus => '\u{e3d4}',           // plus
            Self::Minus => '\u{e32a}',          // minus
            Self::Abspielen => '\u{e3d0}',      // play
            Self::Aufklappen => '\u{e136}',     // caret-down
            Self::Zurueck => '\u{e138}',        // caret-left
            Self::Weiter => '\u{e13a}',         // caret-right
            Self::Ziel => '\u{e47c}',           // target
            Self::Datum => '\u{e10a}',          // calendar-blank
            Self::Ort => '\u{e316}',            // map-pin
            Self::Notiz => '\u{e34c}',          // note-pencil
            Self::Zauberstab => '\u{e6b6}',     // magic-wand
            Self::Serie => '\u{e466}',          // stack
            Self::Stift => '\u{e3b4}',          // pencil-simple
            Self::Tasten => '\u{e2d8}',         // keyboard
            Self::Rahmen => '\u{e626}',         // frame-corners
            Self::Schild => '\u{e40c}',         // shield-check
            Self::Uhr => '\u{e19a}',            // clock
            Self::Bedienung => '\u{ec90}',      // hand-tap
            Self::Info => '\u{e2ce}',           // info
            Self::Palette => '\u{e6c8}',        // palette
            Self::Kopie => '\u{e1ca}',          // copy
            Self::Pfeil => '\u{e06c}',          // arrow-right
            Self::Griff => '\u{eae2}',          // dots-six-vertical
            Self::Nummer => '\u{e2a2}',         // hash
            Self::Qualitaet => '\u{e628}',      // gauge
            Self::Vollansicht => '\u{e1d0}',    // corners-out
            Self::VollansichtAus => '\u{e1ce}', // corners-in
            Self::Warnung => '\u{e4e0}',        // warning
            Self::Funkeln => '\u{e6a2}',        // sparkle
            Self::Zuruecksetzen => '\u{e038}',  // arrow-counter-clockwise
            Self::Linie => '\u{e6d2}',          // line-segment
            Self::Hilfe => '\u{e3e8}',          // question
            Self::Pause => '\u{e39e}',          // pause
        }
    }
}

/// Zeichnet ein Symbol um seine Mitte. `voll` zeigt die gefüllte Fassung, `winkel` dreht im Uhrzeigersinn.
pub fn symbol(
    maler: &Painter,
    mitte: Pos2,
    groesse: f32,
    symbol: Symbol,
    voll: bool,
    winkel: f32,
    farbe: Color32,
) {
    let familie = if voll {
        schrift::SYMBOLE_VOLL
    } else {
        schrift::SYMBOLE
    };
    let zeichen = maler.layout_no_wrap(
        symbol.zeichen().to_string(),
        FontId::new(groesse, egui::FontFamily::Name(familie.into())),
        farbe,
    );
    let lage = Align2::CENTER_CENTER.anchor_size(mitte, zeichen.size());
    maler.add(
        TextShape::new(lage.min, zeichen, farbe)
            .with_angle_and_anchor(winkel, Align2::CENTER_CENTER),
    );
}

/// Kreuz auf dem Nein-Knopf: zwei Striche ohne Kasten, beim Wählen dicker.
pub fn kreuz(maler: &Painter, mitte: Pos2, groesse: f32, dick: bool, farbe: Color32) {
    let arm = 66.0 / 256.0 * groesse;
    let strich = Stroke::new(if dick { 50.0 } else { 28.0 } / 256.0 * groesse, farbe);
    for richtung in [1.0, -1.0] {
        rundstrich(
            maler,
            mitte - vec2(arm, arm * richtung),
            mitte + vec2(arm, arm * richtung),
            strich,
        );
    }
}

/// Ausrichtung des Textes auf dem Foto.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Zeilen {
    Links,
    Mitte,
    Rechts,
    Block,
}

/// Drei Zeilen als Symbol für die Ausrichtung.
pub fn zeilen(maler: &Painter, mitte: Pos2, groesse: f32, art: Zeilen, farbe: Color32) {
    let zeilen = match art {
        Zeilen::Links => [(40.0, 176.0), (40.0, 112.0), (40.0, 144.0)],
        Zeilen::Mitte => [(40.0, 176.0), (72.0, 112.0), (56.0, 144.0)],
        Zeilen::Rechts => [(40.0, 176.0), (104.0, 112.0), (72.0, 144.0)],
        Zeilen::Block => [(40.0, 176.0); 3],
    };
    let mass = groesse / 256.0;
    let ecke = mitte - vec2(groesse, groesse) / 2.0;
    for ((links, breite), y) in zeilen.into_iter().zip([64.0, 128.0, 192.0]) {
        rundstrich(
            maler,
            ecke + vec2(links, y) * mass,
            ecke + vec2(links + breite, y) * mass,
            Stroke::new(22.0 * mass, farbe),
        );
    }
}

/// Strich mit runden Enden.
pub(crate) fn rundstrich(maler: &Painter, von: Pos2, bis: Pos2, strich: Stroke) {
    let quer = (bis - von).normalized().rot90() * strich.width / 2.0;
    let bogen = |mitte: Pos2, start: egui::Vec2| {
        (0..=8).map(move |i| {
            let (sin, cos) = (std::f32::consts::PI * i as f32 / 8.0).sin_cos();
            mitte + start * cos + start.rot90() * sin
        })
    };
    let umriss: Vec<Pos2> = bogen(bis, -quer).chain(bogen(von, quer)).collect();
    maler.add(Shape::convex_polygon(umriss, strich.color, Stroke::NONE));
}
