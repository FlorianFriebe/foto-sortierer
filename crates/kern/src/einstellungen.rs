//! Einstellungen, die für das ganze Programm gelten.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::auswahl::{
    FASSUNG, Farbe, Hintergrund, Mehr, Rahmen, Rand, Schriftart, TextEinst, TextStil, Vorgaben,
    begrenzt,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Thema {
    #[default]
    Windows,
    Hell,
    Dunkel,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Akzent {
    #[default]
    Gruen,
    Blau,
    Violett,
    Kupfer,
    Grau,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ecken {
    Gerade,
    #[default]
    Leicht,
    Rund,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum NaechstesFoto {
    GarNicht,
    #[default]
    Kaum,
    Deutlicher,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Farbschein {
    Aus,
    #[default]
    Zart,
    Kraeftig,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Uebergaenge {
    Aus,
    Ruhig,
    #[default]
    Weich,
    Lebhaft,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum JaWeg {
    #[default]
    NachRechts,
    ZurAuswahl,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Wischweg {
    Leicht,
    #[default]
    Normal,
    Fest,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Doppeltippen {
    #[default]
    Zuschnitt,
    Vollansicht,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextplatzFuer {
    #[default]
    AlleFotos,
    NurDieses,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Aussehen {
    pub thema: Thema,
    pub akzent: Akzent,
    pub aussuchen_dunkel: bool,
    pub ecken: Ecken,
    pub naechstes_foto: NaechstesFoto,
    pub farbschein: Farbschein,
    /// 80 bis 140 %
    pub schriftgroesse: u8,
    pub vorschauleiste: bool,
    /// 30 bis 130 Punkte
    pub vorschau_hoehe: f32,
    pub namen: bool,
    pub tasten_zeigen: bool,
    pub uebergaenge: Uebergaenge,
    #[serde(flatten)]
    pub mehr: Mehr,
}

impl Default for Aussehen {
    fn default() -> Self {
        Self {
            thema: Thema::Windows,
            akzent: Akzent::Gruen,
            aussuchen_dunkel: false,
            ecken: Ecken::Leicht,
            naechstes_foto: NaechstesFoto::Kaum,
            farbschein: Farbschein::Zart,
            schriftgroesse: 100,
            vorschauleiste: true,
            vorschau_hoehe: 44.0,
            namen: true,
            tasten_zeigen: true,
            uebergaenge: Uebergaenge::Weich,
            mehr: Mehr::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiaUebergang {
    #[default]
    Ueberblenden,
    Schieben,
    Ohne,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiaReihenfolge {
    #[default]
    NachDatum,
    Zufall,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiaBilder {
    #[default]
    Alle,
    Quer,
    Hochkant,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Diashow {
    /// Sekunden je Bild, 2 bis 60
    pub dauer: f32,
    pub uebergang: DiaUebergang,
    pub reihenfolge: DiaReihenfolge,
    /// Sind Bilder markiert, laufen stattdessen genau diese.
    pub bilder: DiaBilder,
    pub datum: bool,
    pub vollbild: bool,
}

impl Default for Diashow {
    fn default() -> Self {
        Self {
            dauer: 8.0,
            uebergang: DiaUebergang::Ueberblenden,
            reihenfolge: DiaReihenfolge::NachDatum,
            bilder: DiaBilder::Alle,
            datum: false,
            vollbild: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bedienung {
    pub ja_weg: JaWeg,
    pub wischweg: Wischweg,
    pub ton: bool,
    pub doppeltippen: Doppeltippen,
    pub zuschnitt_offen_lassen: bool,
    pub textplatz_fuer: TextplatzFuer,
    pub schlauer_ausschnitt: bool,
    pub gesichter_schuetzen: bool,
    pub diashow: Diashow,
    #[serde(flatten)]
    pub mehr: Mehr,
}

impl Default for Bedienung {
    fn default() -> Self {
        Self {
            ja_weg: JaWeg::NachRechts,
            wischweg: Wischweg::Normal,
            ton: false,
            doppeltippen: Doppeltippen::Zuschnitt,
            zuschnitt_offen_lassen: true,
            textplatz_fuer: TextplatzFuer::AlleFotos,
            schlauer_ausschnitt: true,
            gesichter_schuetzen: true,
            diashow: Diashow::default(),
            mehr: Mehr::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BenannterStil {
    pub name: String,
    pub stil: TextStil,
}

/// Alles, was sich an einer Auswahl einstellen lässt, ohne ihre Ordner und Fotos (N9). Was damit
/// geht, steht in `anwenden/vorlagen.rs`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Vorlage {
    pub name: String,
    pub vorgaben: Vorgaben,
    /// `None` bei Vorlagen von früher. Der Text der Auswahl bleibt dann, wie er ist.
    #[serde(default)]
    pub text: Option<TextEinst>,
    /// Zielmenge, `None` ohne
    #[serde(default)]
    pub ziel: Option<u32>,
    /// Zuletzt eingestellte Zielmenge. `None` bei Vorlagen von früher, die Zielmenge der Auswahl
    /// bleibt dann.
    #[serde(default)]
    pub ziel_zuletzt: Option<u32>,
    #[serde(flatten)]
    pub mehr: Mehr,
}

/// Größe des Fensters beim letzten Mal, in Punkten bei 100 % Schriftgröße.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fenstergroesse {
    pub breite: f32,
    pub hoehe: f32,
    /// füllte den ganzen Bildschirm, die Größe gilt danach
    #[serde(default)]
    pub maximiert: bool,
}

impl Fenstergroesse {
    /// Kleiner lässt sich das Fenster nicht ziehen.
    pub const KLEINSTE: [f32; 2] = [980.0, 620.0];
}

impl Default for Fenstergroesse {
    fn default() -> Self {
        Self {
            breite: 1280.0,
            hoehe: 820.0,
            maximiert: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Einstellungen {
    #[serde(rename = "version")]
    pub fassung: u32,
    pub aussehen: Aussehen,
    pub bedienung: Bedienung,
    /// geänderte Tasten je Aktion, höchstens zwei
    pub tasten: BTreeMap<String, Vec<String>>,
    pub wie_zuletzt: bool,
    /// Vorschlag für neue Auswahlen
    pub zielordner: String,
    pub rahmen: Vec<Rahmen>,
    pub formate: Vec<[f32; 2]>,
    pub stile: Vec<BenannterStil>,
    pub vorlagen: Vec<Vorlage>,
    pub farben_zuletzt: Vec<Farbe>,
    /// Rand für neue Fotos (S33)
    pub rand: Rand,
    pub einfuehrung_gesehen: bool,
    pub fenster: Fenstergroesse,
    #[serde(flatten)]
    pub mehr: Mehr,
}

impl Default for Einstellungen {
    fn default() -> Self {
        Self {
            fassung: FASSUNG,
            aussehen: Aussehen::default(),
            bedienung: Bedienung::default(),
            tasten: BTreeMap::new(),
            wie_zuletzt: true,
            zielordner: String::new(),
            rahmen: Vec::new(),
            formate: Vec::new(),
            stile: Vec::new(),
            vorlagen: Vec::new(),
            farben_zuletzt: Vec::new(),
            rand: Rand::default(),
            einfuehrung_gesehen: false,
            fenster: Fenstergroesse::default(),
            mehr: Mehr::new(),
        }
    }
}

impl Einstellungen {
    /// Hält alle Werte in ihren Grenzen, auch solche aus einer geänderten Datei.
    pub fn begrenzen(&mut self) {
        let a = &mut self.aussehen;
        a.schriftgroesse = a.schriftgroesse.clamp(80, 140);
        a.vorschau_hoehe = begrenzt(a.vorschau_hoehe, 30.0, 130.0, 44.0);
        let dia = &mut self.bedienung.diashow;
        dia.dauer = begrenzt(dia.dauer, 2.0, 60.0, 8.0);
        self.rahmen.iter_mut().for_each(Rahmen::begrenzen);
        self.formate.retain(|form| form_gueltig(*form));
        self.stile.iter_mut().for_each(|s| s.stil.begrenzen());
        self.vorlagen.iter_mut().for_each(Vorlage::begrenzen);
        self.tasten.values_mut().for_each(|t| t.truncate(2));
        let [breite, hoehe] = Fenstergroesse::KLEINSTE;
        let f = &mut self.fenster;
        f.breite = begrenzt(f.breite, breite, 20_000.0, 1280.0);
        f.hoehe = begrenzt(f.hoehe, hoehe, 20_000.0, 820.0);
    }
}

/// Seitenverhältnisse bis 10 : 1 sind erlaubt.
pub fn form_gueltig([breite, hoehe]: [f32; 2]) -> bool {
    breite.is_finite()
        && hoehe.is_finite()
        && breite > 0.0
        && hoehe > 0.0
        && breite.max(hoehe) / breite.min(hoehe) <= 10.0
}

/// Mitgelieferte Formate (N15).
pub const FORMATE: [[f32; 2]; 8] = [
    [16.0, 9.0],
    [16.0, 10.0],
    [3.0, 2.0],
    [4.0, 3.0],
    [5.0, 4.0],
    [1.0, 1.0],
    [2.0, 1.0],
    [21.0, 9.0],
];

/// Mitgelieferte Textstile. Die ersten drei stammen aus dem Prototyp, die übrigen aus S42.
/// Ihre Werte sind am fertigen Bild geprüft.
pub fn mitgelieferte_stile() -> Vec<BenannterStil> {
    let stil = |name: &str, stil: TextStil| BenannterStil {
        name: name.into(),
        stil,
    };
    let grund = TextStil::default;
    vec![
        stil(
            "Dezent",
            TextStil {
                groesse: 80,
                staerke: 45,
                ..grund()
            },
        ),
        stil(
            "Klassisch",
            TextStil {
                schriftart: Schriftart::Elegant,
                groesse: 110,
                farbe: [0xff, 0xe3, 0xa3],
                hintergrund: Hintergrund::Verlauf,
                ..grund()
            },
        ),
        stil(
            "Postkarte",
            TextStil {
                schriftart: Schriftart::Handschrift,
                groesse: 160,
                hintergrund: Hintergrund::Unschaerfe,
                ..grund()
            },
        ),
        stil("Schatten", grund()),
        stil(
            "Dunkles Band",
            TextStil {
                hintergrund: Hintergrund::Verlauf,
                staerke: 80,
                hoehe: 30,
                ..grund()
            },
        ),
        stil(
            "Glas",
            TextStil {
                hintergrund: Hintergrund::Unschaerfe,
                staerke: 80,
                ..grund()
            },
        ),
        stil(
            "Plakat",
            TextStil {
                schriftart: Schriftart::Schmal,
                groesse: 220,
                grossbuchstaben: true,
                ..grund()
            },
        ),
    ]
}
