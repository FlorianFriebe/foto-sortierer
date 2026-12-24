//! Schriften: Inter mit gleich breiten Ziffern und die Symbole von Phosphor.

use std::sync::Arc;

use egui::{FontData, FontDefinitions, FontFamily, FontId};

/// Strichstärke von Inter: 400, 500 und 600.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Schnitt {
    #[default]
    Normal,
    Mittel,
    Halbfett,
}

/// Grundgröße. Kleiner: [`KLEIN`] und [`NEBEN`], größer: [`KARTE`] und [`TITEL`].
pub const GRUND: f32 = 14.0;
pub const KLEIN: f32 = 12.0;
pub const NEBEN: f32 = 13.0;
/// Überschrift einer Karte
pub const KARTE: f32 = 20.0;
/// Überschrift einer Ansicht
pub const TITEL: f32 = 22.0;

pub(crate) const SYMBOLE: &str = "symbole";
pub(crate) const SYMBOLE_VOLL: &str = "symbole-voll";
const MITTEL: &str = "inter-mittel";
const HALBFETT: &str = "inter-halbfett";
const ZIFFERN: &str = "inter-mittel-ziffern";

/// Schrift in einer Größe und Stärke.
pub fn schrift(groesse: f32, schnitt: Schnitt) -> FontId {
    let familie = match schnitt {
        Schnitt::Normal => FontFamily::Proportional,
        Schnitt::Mittel => FontFamily::Name(MITTEL.into()),
        Schnitt::Halbfett => FontFamily::Name(HALBFETT.into()),
    };
    FontId::new(groesse, familie)
}

/// Mittel, aber mit Ziffern, die so breit sind wie sie aussehen. Für kurze Beschriftungen wie
/// „16:9“, die sich nicht ändern. Zahlen, die sich ändern, brauchen gleich breite.
pub(crate) fn schmale_ziffern(groesse: f32) -> FontId {
    FontId::new(groesse, FontFamily::Name(ZIFFERN.into()))
}

/// Alle Schriften des Programms. Was Inter nicht kennt, kommt aus den Schriften von egui.
pub fn schriften() -> FontDefinitions {
    let mut alle = FontDefinitions::default();
    let ersatz = alle
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let texte: [(&str, FontFamily, &'static [u8]); 3] = [
        (
            "inter",
            FontFamily::Proportional,
            include_bytes!("../schriften/Inter-Regular.ttf"),
        ),
        (
            MITTEL,
            FontFamily::Name(MITTEL.into()),
            include_bytes!("../schriften/Inter-Medium.ttf"),
        ),
        (
            HALBFETT,
            FontFamily::Name(HALBFETT.into()),
            include_bytes!("../schriften/Inter-SemiBold.ttf"),
        ),
    ];
    for (name, familie, daten) in texte {
        alle.font_data.insert(name.into(), glatt(daten));
        let mut reihe = vec![name.to_owned()];
        reihe.extend(ersatz.iter().cloned());
        alle.families.insert(familie, reihe);
    }
    let ziffern = include_bytes!("../schriften/Inter-Medium-Ziffern.ttf");
    alle.font_data.insert(ZIFFERN.into(), glatt(ziffern));
    let mut reihe = vec![ZIFFERN.to_owned(), MITTEL.to_owned()];
    reihe.extend(ersatz.iter().cloned());
    alle.families
        .insert(FontFamily::Name(ZIFFERN.into()), reihe);
    let symbole: [(&str, &'static [u8]); 2] = [
        (SYMBOLE, include_bytes!("../schriften/Phosphor-Bold.ttf")),
        (
            SYMBOLE_VOLL,
            include_bytes!("../schriften/Phosphor-Fill.ttf"),
        ),
    ];
    for (name, daten) in symbole {
        alle.font_data.insert(name.into(), glatt(daten));
        alle.families
            .insert(FontFamily::Name(name.into()), vec![name.to_owned()]);
    }
    alle
}

/// Ohne Anpassung ans Pixelraster, damit Breiten und Formen der Vorlage entsprechen.
fn glatt(daten: &'static [u8]) -> Arc<FontData> {
    let mut schrift = FontData::from_static(daten);
    schrift.tweak.hinting = Some(false);
    Arc::new(schrift)
}
