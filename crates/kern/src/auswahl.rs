//! Datenmodell einer Auswahl, so wie sie auch gespeichert wird.
//!
//! Alle Strukturen heben unbekannte Felder in `mehr` auf. So verliert eine ältere Fassung
//! des Programms nichts, was eine neuere geschrieben hat.

use std::collections::BTreeMap;
use std::sync::Arc;

use chrono::{Datelike, NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};

use crate::einstellungen::form_gueltig;
use crate::verlauf::Schritt;

/// Felder, die diese Fassung nicht kennt.
pub type Mehr = serde_json::Map<String, serde_json::Value>;

/// Farbe als Rot, Grün, Blau.
pub type Farbe = [u8; 3];

/// Aktuelle Fassung der gespeicherten Dateien.
pub const FASSUNG: u32 = 1;

/// Hält eine Zahl in ihren Grenzen. Was keine Zahl ist, wird zur Vorgabe.
pub(crate) fn begrenzt(wert: f32, von: f32, bis: f32, vorgabe: f32) -> f32 {
    if wert.is_finite() {
        wert.clamp(von, bis)
    } else {
        vorgabe
    }
}

/// Kennung eines Fotos: Pfad ohne Laufwerksbuchstaben, Größe und Änderungszeit.
/// So übersteht der Stand einen neuen Laufwerksbuchstaben (S59).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FotoId(Arc<str>);

impl FotoId {
    /// `geaendert` in Sekunden seit 1970.
    pub fn neu(pfad: &str, groesse: u64, geaendert: i64) -> Self {
        let ohne = match pfad.as_bytes() {
            [b, b':', ..] if b.is_ascii_alphabetic() => &pfad[2..],
            _ => pfad,
        };
        // Windows unterscheidet weder / und \ noch Groß- und Kleinschreibung
        let pfad = ohne.replace('/', "\\").to_lowercase();
        Self(format!("{pfad}|{groesse}|{geaendert}").into())
    }

    pub fn als_text(&self) -> &str {
        &self.0
    }

    /// Kennung derselben Datei, wenn sie in `nach` statt in `von` liegt. Beide Ordner ohne
    /// Laufwerk und so geschrieben wie in der Kennung.
    pub(crate) fn umgezogen(&self, von: &str, nach: &str) -> Option<Self> {
        let rest = self.0.strip_prefix(von)?.strip_prefix('\\')?;
        Some(Self(format!("{nach}\\{rest}").into()))
    }
}

/// So lang darf der Name einer Auswahl sein, in Zeichen.
pub const NAME_LAENGE: usize = 80;
/// So heißt eine Auswahl, solange sie keinen eigenen Namen hat.
const OHNE_NAMEN: &str = "Neue Auswahl";

/// Die eine Regel für Namen von Auswahlen: ohne Leerraum am Rand und nicht zu lang. `None`, wenn
/// nichts übrig bleibt, dann gilt der vorige Name weiter.
pub fn auswahl_name(getippt: &str) -> Option<String> {
    let name: String = getippt.trim().chars().take(NAME_LAENGE).collect();
    let name = name.trim_end();
    (!name.is_empty()).then(|| name.to_owned())
}

/// Kennung einer Auswahl, zugleich ihr Dateiname.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AuswahlId(pub String);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Entscheidung {
    Ja,
    Nein,
}

/// Der Durchgang. Den zweiten gibt es nur beim Ablauf „Nacheinander“.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    #[default]
    Aussuchen,
    Zuschneiden,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ablauf {
    #[default]
    Zusammen,
    Nacheinander,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sammeln {
    #[default]
    Beides,
    Quer,
    Hochkant,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OrdnerWahl {
    pub pfad: String,
    /// abgewählte Ordner bleiben in der Liste
    pub gewaehlt: bool,
    #[serde(default)]
    pub ort: String,
    /// eigener Textstil dieses Ordners (S42)
    #[serde(default)]
    pub stil: Option<TextStil>,
    /// Hier beginnt der Text auf Fotos dieses Ordners, solange er nicht verschoben ist. Nur für
    /// Ordner aus dem Bilderrahmen-Swiper, dort gehörte der Platz zum Stil.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub textplatz: Option<[f32; 2]>,
    #[serde(flatten)]
    pub mehr: Mehr,
}

impl OrdnerWahl {
    pub fn neu(pfad: impl Into<String>) -> Self {
        Self {
            pfad: pfad.into(),
            gewaehlt: true,
            ort: String::new(),
            stil: None,
            textplatz: None,
            mehr: Mehr::new(),
        }
    }

    /// Letzter Teil des Pfads.
    pub fn name(&self) -> &str {
        let pfad = self.pfad.trim_end_matches(['\\', '/']);
        pfad.rsplit(['\\', '/']).next().unwrap_or(pfad)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZeitraumArt {
    #[default]
    Alle,
    LetztesJahr,
    Jahr,
    Monat,
    Eigener,
}

/// Merkt sich alle Angaben, damit sie beim Wechsel der Art erhalten bleiben.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Zeitraum {
    pub art: ZeitraumArt,
    pub jahr: i32,
    pub monat: u32,
    pub von: Option<NaiveDate>,
    pub bis: Option<NaiveDate>,
}

impl Zeitraum {
    /// Vorgabe für eine neue Auswahl: alles, vorbelegt mit dem Sommer des letzten Jahres.
    pub fn neu(heute: NaiveDate) -> Self {
        let jahr = heute.year() - 1;
        Self {
            art: ZeitraumArt::Alle,
            jahr,
            monat: 7,
            von: NaiveDate::from_ymd_opt(jahr, 6, 1),
            bis: NaiveDate::from_ymd_opt(jahr, 8, 31),
        }
    }

    pub fn enthaelt(&self, tag: NaiveDate, heute: NaiveDate) -> bool {
        match self.art {
            ZeitraumArt::Alle => true,
            ZeitraumArt::LetztesJahr => tag.year() == heute.year() - 1,
            ZeitraumArt::Jahr => tag.year() == self.jahr,
            ZeitraumArt::Monat => tag.year() == self.jahr && tag.month() == self.monat,
            ZeitraumArt::Eigener => {
                self.von.is_none_or(|von| tag >= von) && self.bis.is_none_or(|bis| tag <= bis)
            }
        }
    }

    pub(crate) fn begrenzen(&mut self) {
        self.monat = self.monat.clamp(1, 12);
        if let (Some(von), Some(bis)) = (self.von, self.bis)
            && von > bis
        {
            (self.von, self.bis) = (Some(bis), Some(von));
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rahmen {
    pub name: String,
    pub breite: u32,
    pub hoehe: u32,
    #[serde(flatten)]
    pub mehr: Mehr,
}

impl Rahmen {
    pub fn neu(name: impl Into<String>, breite: u32, hoehe: u32) -> Self {
        Self {
            name: name.into(),
            breite,
            hoehe,
            mehr: Mehr::new(),
        }
    }

    /// Lange durch kurze Seite
    pub fn verhaeltnis(&self) -> f32 {
        let (breite, hoehe) = (self.breite.max(1) as f32, self.hoehe.max(1) as f32);
        breite.max(hoehe) / breite.min(hoehe)
    }

    pub(crate) fn begrenzen(&mut self) {
        self.breite = self.breite.clamp(100, 20_000);
        self.hoehe = self.hoehe.clamp(100, 20_000);
    }
}

impl Default for Rahmen {
    fn default() -> Self {
        Self::neu("Full HD", 1920, 1080)
    }
}

/// Die mitgelieferten Rahmen, der erste ist die Vorgabe.
pub const RAHMEN: [(&str, u32, u32); 5] = [
    ("Full HD", 1920, 1080),
    ("4K", 3840, 2160),
    ("10 Zoll", 1280, 800),
    ("8 Zoll", 1024, 768),
    ("7 Zoll", 1024, 600),
];

/// Bausteine des Dateinamens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Baustein {
    Datum,
    Uhrzeit,
    Originalname,
    EigenerName,
    Nummer,
    Ordner,
    Ort,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Trenner {
    #[default]
    Unterstrich,
    Bindestrich,
    Leerzeichen,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NameEinst {
    pub teile: Vec<Baustein>,
    pub text: String,
    pub trenner: Trenner,
    pub start: u32,
    pub stellen: u8,
}

impl Default for NameEinst {
    fn default() -> Self {
        Self {
            teile: vec![Baustein::Datum, Baustein::Originalname],
            text: String::new(),
            trenner: Trenner::Unterstrich,
            start: 1,
            stellen: 3,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AblageEinst {
    /// Zielordner, leer solange keiner gewählt ist
    pub ort: String,
    pub qualitaet: u8,
    pub hoechstgroesse_an: bool,
    pub hoechstgroesse_mb: f32,
    /// Quer und Hochkant in eigenen Ordnern
    pub getrennt: bool,
    pub name: NameEinst,
    #[serde(flatten)]
    pub mehr: Mehr,
}

impl Default for AblageEinst {
    fn default() -> Self {
        Self {
            ort: String::new(),
            qualitaet: 92,
            hoechstgroesse_an: false,
            hoechstgroesse_mb: 2.0,
            getrennt: true,
            name: NameEinst::default(),
            mehr: Mehr::new(),
        }
    }
}

impl AblageEinst {
    pub(crate) fn begrenzen(&mut self) {
        self.qualitaet = self.qualitaet.clamp(40, 100);
        self.hoechstgroesse_mb = begrenzt(self.hoechstgroesse_mb, 0.1, 10.0, 2.0);
        self.name.stellen = self.name.stellen.clamp(1, 4);
        self.name.start = self.name.start.min(99_999);
        let mut gesehen = Vec::new();
        self.name.teile.retain(|teil| {
            let neu = !gesehen.contains(teil);
            gesehen.push(*teil);
            neu
        });
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Schriftart {
    #[default]
    Klar,
    Elegant,
    Handschrift,
    Schmal,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hintergrund {
    Ohne,
    #[default]
    Schatten,
    Verlauf,
    Unschaerfe,
    Kasten,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ausrichtung {
    Links,
    Mitte,
    Rechts,
    Block,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Umbruch {
    #[default]
    AnWoertern,
    MitSilbentrennung,
    NurBeiEnter,
}

/// Aussehen des Textes. Das ist auch, was ein gemerkter Stil enthält.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextStil {
    pub schriftart: Schriftart,
    /// 50 bis 300 %
    pub groesse: u16,
    pub farbe: Farbe,
    pub grossbuchstaben: bool,
    pub hintergrund: Hintergrund,
    pub hintergrundfarbe: Farbe,
    /// 0 bis 100 %
    pub staerke: u8,
    /// 0 bis 100 %
    pub hoehe: u8,
    /// Breite der Textbox, 15 bis 100 %
    pub breite: u8,
    /// `None`: ergibt sich aus dem Platz
    pub ausrichtung: Option<Ausrichtung>,
    pub umbruch: Umbruch,
    #[serde(flatten)]
    pub mehr: Mehr,
}

impl Default for TextStil {
    fn default() -> Self {
        Self {
            schriftart: Schriftart::Klar,
            groesse: 100,
            farbe: [255; 3],
            grossbuchstaben: false,
            hintergrund: Hintergrund::Schatten,
            hintergrundfarbe: [0; 3],
            staerke: 60,
            hoehe: 40,
            breite: 100,
            ausrichtung: None,
            umbruch: Umbruch::AnWoertern,
            mehr: Mehr::new(),
        }
    }
}

impl TextStil {
    /// Ohne eigene Wahl richtet sich der Text danach, wo er steht.
    pub fn ausrichtung_bei(&self, x: f32) -> Ausrichtung {
        self.ausrichtung.unwrap_or(match x {
            x if x < 0.34 => Ausrichtung::Links,
            x if x > 0.66 => Ausrichtung::Rechts,
            _ => Ausrichtung::Mitte,
        })
    }

    pub(crate) fn begrenzen(&mut self) {
        self.groesse = self.groesse.clamp(50, 300);
        self.staerke = self.staerke.min(100);
        self.hoehe = self.hoehe.min(100);
        self.breite = self.breite.clamp(15, 100);
    }
}

/// Vier Schreibweisen des Datums (S41).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Datumsformat {
    /// 12. Juli 2025
    #[default]
    Lang,
    /// 12.07.2025
    Kurz,
    /// Juli 2025
    Monat,
    /// 2025
    Jahr,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextTeil {
    Datum,
    Ort,
    Notiz,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextEinst {
    pub an: bool,
    pub datum: bool,
    pub ort: bool,
    pub notiz: bool,
    pub datumsformat: Datumsformat,
    /// 0 bis 1, links oben ist `[0, 0]`
    pub platz: [f32; 2],
    pub stil: TextStil,
    #[serde(flatten)]
    pub mehr: Mehr,
}

impl Default for TextEinst {
    fn default() -> Self {
        Self {
            an: false,
            datum: true,
            ort: true,
            notiz: false,
            datumsformat: Datumsformat::Lang,
            platz: [0.0, 1.0],
            stil: TextStil::default(),
            mehr: Mehr::new(),
        }
    }
}

impl TextEinst {
    pub fn hat(&self, teil: TextTeil) -> bool {
        match teil {
            TextTeil::Datum => self.datum,
            TextTeil::Ort => self.ort,
            TextTeil::Notiz => self.notiz,
        }
    }

    pub(crate) fn setzen(&mut self, teil: TextTeil, wert: bool) {
        match teil {
            TextTeil::Datum => self.datum = wert,
            TextTeil::Ort => self.ort = wert,
            TextTeil::Notiz => self.notiz = wert,
        }
    }

    /// Schaltet den Teil ein. War der Text aus, bleibt nur dieser Teil übrig.
    pub(crate) fn einschalten(&mut self, teil: TextTeil) {
        if !self.an {
            (self.datum, self.ort, self.notiz) = (false, false, false);
            self.an = true;
        }
        self.setzen(teil, true);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lage {
    #[default]
    Quer,
    Hochkant,
    /// ganzes Foto mit Rand
    Ganz,
}

/// Was den Rand bei [`Lage::Ganz`] füllt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rand {
    /// Stärke 0 bis 100
    Unscharf(u8),
    Fotofarbe,
    Schwarz,
    Weiss,
}

impl Default for Rand {
    fn default() -> Self {
        Self::Unscharf(40)
    }
}

/// Regler von −50 bis 50, Rechenweg im Bauplan unter „Licht“.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Licht {
    pub hell: i8,
    pub kontrast: i8,
    pub waerme: i8,
    pub saettigung: i8,
    pub automatisch: bool,
}

impl Licht {
    pub(crate) fn begrenzen(&mut self) {
        for wert in [
            &mut self.hell,
            &mut self.kontrast,
            &mut self.waerme,
            &mut self.saettigung,
        ] {
            *wert = (*wert).clamp(-50, 50);
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LinienArt {
    Aus,
    #[default]
    Drittel,
    Raster,
    GoldenerSchnitt,
    Diagonale,
    Dreieck,
    Spirale,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hilfslinie {
    pub art: LinienArt,
    /// eine von vier Lagen, 0 bis 3
    pub drehung: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bearbeitung {
    /// Vierteldrehungen nach rechts, 0 bis 3
    pub drehung: u8,
    /// Grad, −45 bis 45
    pub begradigen: f32,
    pub lage: Lage,
    /// Seitenverhältnis, `None` nimmt das des Rahmens
    pub form: Option<[f32; 2]>,
    /// 1 bis 8
    pub zoom: f32,
    /// Lage des Ausschnitts im freien Platz, je 0 bis 1
    pub mitte: [f32; 2],
    pub rand: Rand,
    pub licht: Licht,
    pub hilfslinie: Hilfslinie,
    pub notiz: String,
    /// eigener Platz des Textes, `None` nimmt den der Auswahl
    pub textplatz: Option<[f32; 2]>,
    /// Am Zuschnitt ist noch nichts geändert, etwa nach „Auf ganzen Ordner“. Lage, Mitte und Rand
    /// kommen dann weiter aus dem Vorschlag für das Foto, siehe
    /// [`Zustand::bearbeitung`](crate::zustand::Zustand::bearbeitung).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub zuschnitt_offen: bool,
    #[serde(flatten)]
    pub mehr: Mehr,
}

impl Default for Bearbeitung {
    fn default() -> Self {
        Self {
            drehung: 0,
            begradigen: 0.0,
            lage: Lage::Quer,
            form: None,
            zoom: 1.0,
            mitte: [0.5; 2],
            rand: Rand::default(),
            licht: Licht::default(),
            hilfslinie: Hilfslinie::default(),
            notiz: String::new(),
            textplatz: None,
            zuschnitt_offen: false,
            mehr: Mehr::new(),
        }
    }
}

impl Bearbeitung {
    /// Alles, was den Ausschnitt bestimmt, ohne die Drehung.
    pub(crate) fn zuschnitt(&self) -> (f32, Lage, Option<[f32; 2]>, f32, [f32; 2], Rand) {
        (
            self.begradigen,
            self.lage,
            self.form,
            self.zoom,
            self.mitte,
            self.rand,
        )
    }

    /// Übernimmt den Zuschnitt eines anderen Fotos. Danach gilt er, nicht mehr der Vorschlag.
    pub(crate) fn zuschnitt_von(&mut self, andere: &Self) {
        (
            self.begradigen,
            self.lage,
            self.form,
            self.zoom,
            self.mitte,
            self.rand,
        ) = andere.zuschnitt();
        self.zuschnitt_offen = andere.zuschnitt_offen;
    }

    /// Lässt den Ausschnitt beim Vorschlag. Was hier dazu steht, ist nur noch Platzhalter.
    pub(crate) fn zuschnitt_offen_lassen(&mut self) {
        let leer = Self {
            zuschnitt_offen: true,
            ..Self::default()
        };
        self.zuschnitt_von(&leer);
    }

    /// Setzt ein, womit das Foto beginnt, solange am Zuschnitt nichts geändert ist.
    pub(crate) fn mit_vorschlag(mut self, vorschlag: &Self) -> Self {
        if std::mem::take(&mut self.zuschnitt_offen) {
            (self.lage, self.mitte, self.rand) = (vorschlag.lage, vorschlag.mitte, vorschlag.rand);
            self.textplatz = self.textplatz.or(vorschlag.textplatz);
        }
        self
    }

    pub(crate) fn begrenzen(&mut self) {
        self.drehung %= 4;
        self.begradigen = begrenzt(self.begradigen, -45.0, 45.0, 0.0);
        self.form = self.form.filter(|form| form_gueltig(*form));
        self.zoom = begrenzt(self.zoom, 1.0, 8.0, 1.0);
        self.mitte = self.mitte.map(|v| begrenzt(v, 0.0, 1.0, 0.5));
        self.textplatz = self
            .textplatz
            .map(|platz| platz.map(|v| begrenzt(v, 0.0, 1.0, 0.5)));
        self.licht.begrenzen();
        self.hilfslinie.drehung %= 4;
        if let Rand::Unscharf(staerke) = &mut self.rand {
            *staerke = (*staerke).min(100);
        }
    }
}

/// Merkt sich zu einem Foto, was entschieden und bearbeitet ist.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FotoStand {
    pub entscheidung: Option<Entscheidung>,
    /// im zweiten Durchgang bestätigt
    pub zugeschnitten: bool,
    /// `None`: noch nichts geändert, es gilt der Vorschlag für das Foto
    pub bearbeitung: Option<Bearbeitung>,
    /// Nach „Ganz von vorn“ bleibt das fertige Bild, bis neu entschieden ist (S8).
    pub bleibt: bool,
    /// Fertiges Bild, vom Zielordner aus gesehen
    pub datei: Option<String>,
    /// So heißt das Foto im Zielordner, wenn sein Ordner seit dem Ablegen umgezogen ist.
    /// Siehe [`umzug`](crate::umzug).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub im_ziel: Option<FotoId>,
    #[serde(flatten)]
    pub mehr: Mehr,
}

impl FotoStand {
    /// Die Bearbeitung, wenn ihr Zuschnitt feststeht. Sonst gilt dafür noch der Vorschlag.
    pub fn zugeschnitten_als(&self) -> Option<&Bearbeitung> {
        self.bearbeitung.as_ref().filter(|b| !b.zuschnitt_offen)
    }
}

/// Was von einer Auswahl als Vorlage oder für „Wie zuletzt beginnen“ übernommen wird.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Vorgaben {
    pub sammeln: Sammeln,
    pub rahmen: Rahmen,
    pub volle_aufloesung: bool,
    pub ablauf: Ablauf,
    pub ablage: AblageEinst,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Auswahl {
    #[serde(rename = "version")]
    pub fassung: u32,
    pub id: AuswahlId,
    pub name: String,
    /// zuletzt daran gearbeitet, örtliche Zeit
    pub geaendert: NaiveDateTime,
    /// Zählt jede echte Änderung, nicht Öffnen, Blättern oder das Ablegen fertiger Bilder. Ordnet
    /// zwei Stände auch dann richtig, wenn die Uhr verstellt wurde.
    #[serde(default)]
    pub folge: u64,
    /// Woraus dieser Stand entstand: Programmläufe, in denen er sich geändert hat, je mit ihrer
    /// letzten `folge`. Damit steht fest, ob ein anderer Stand hier schon enthalten ist. Der Zähler
    /// allein sagt das nicht, wenn zwei Rechner oder zwei Kopien getrennt weitergezählt haben.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub herkunft: BTreeMap<String, u64>,
    pub ordner: Vec<OrdnerWahl>,
    pub zeitraum: Zeitraum,
    #[serde(default)]
    pub sammeln: Sammeln,
    #[serde(default)]
    pub rahmen: Rahmen,
    #[serde(default)]
    pub volle_aufloesung: bool,
    #[serde(default)]
    pub ablauf: Ablauf,
    #[serde(default)]
    pub ziel: Option<u32>,
    /// zuletzt eingestellte Zielmenge, gilt wieder beim Einschalten
    #[serde(default = "zielmenge")]
    pub ziel_zuletzt: u32,
    #[serde(default)]
    pub ablage: AblageEinst,
    #[serde(default)]
    pub text: TextEinst,
    #[serde(default)]
    pub fotos: BTreeMap<FotoId, FotoStand>,
    #[serde(default)]
    pub verlauf: Vec<Schritt>,
    /// `None`: alles entschieden
    #[serde(default)]
    pub aktuell: Option<FotoId>,
    #[serde(default)]
    pub phase: Phase,
    /// Zeit beim Aussuchen in Millisekunden, ohne lange Pausen (S25)
    #[serde(default)]
    pub dauer_ms: u64,
    #[serde(flatten)]
    pub mehr: Mehr,
}

/// So viele Programmläufe merkt sich ein Stand.
const LAEUFE: usize = 50;

fn zielmenge() -> u32 {
    10
}

impl Auswahl {
    /// Kommen Quer und Hochkant in eigene Ordner? Wer nur eines sammelt, braucht keine.
    pub fn eigene_ordner(&self) -> bool {
        self.ablage.getrennt && self.sammeln == Sammeln::Beides
    }

    /// Ist der Zielordner zugleich einer der Fotoordner? Dann lägen fertige Bilder zwischen den
    /// Originalen.
    pub fn ziel_ist_quelle(&self) -> bool {
        let gleich = |pfad: &str| {
            pfad.replace('/', "\\")
                .trim_end_matches('\\')
                .to_lowercase()
        };
        let ort = gleich(&self.ablage.ort);
        !ort.is_empty() && self.ordner.iter().any(|o| gleich(&o.pfad) == ort)
    }

    pub fn neu(id: AuswahlId, jetzt: NaiveDateTime) -> Self {
        Self {
            fassung: FASSUNG,
            id,
            name: OHNE_NAMEN.into(),
            geaendert: jetzt,
            folge: 0,
            herkunft: BTreeMap::new(),
            ordner: Vec::new(),
            zeitraum: Zeitraum::neu(jetzt.date()),
            sammeln: Sammeln::default(),
            rahmen: Rahmen::default(),
            volle_aufloesung: false,
            ablauf: Ablauf::default(),
            ziel: None,
            ziel_zuletzt: zielmenge(),
            ablage: AblageEinst::default(),
            text: TextEinst::default(),
            fotos: BTreeMap::new(),
            verlauf: Vec::new(),
            aktuell: None,
            phase: Phase::default(),
            dauer_ms: 0,
            mehr: Mehr::new(),
        }
    }

    /// Ist das ein späterer Stand derselben Auswahl? Die Uhrzeit entscheidet nur bei gleicher Folge,
    /// also bei Ständen, die noch keine haben.
    pub fn neuer_als(&self, andere: &Self) -> bool {
        (self.folge, self.geaendert) > (andere.folge, andere.geaendert)
    }

    /// Hält bei Ständen früherer Fassungen fest, wie weit sie sind, bevor daran weitergearbeitet
    /// wird. Danach ist „kommt von dort“ und „ist nur später gesichert“ zu unterscheiden.
    pub fn herkunft_festhalten(&mut self) {
        if self.herkunft.is_empty() {
            self.herkunft = self.alte_herkunft();
        }
    }

    fn alte_herkunft(&self) -> BTreeMap<String, u64> {
        let (name, wert) = match self.folge {
            0 => {
                let ms = self.geaendert.and_utc().timestamp_millis();
                ("zeit", u64::try_from(ms).unwrap_or(0))
            }
            folge => ("zaehler", folge),
        };
        BTreeMap::from([(name.to_owned(), wert)])
    }

    /// Steckt alles, was `andere` weiß, auch in diesem Stand? Dann darf er ihn ersetzen.
    pub fn enthaelt(&self, andere: &Self) -> bool {
        let herkunft = |a: &Self| match a.herkunft.is_empty() {
            true => a.alte_herkunft(),
            false => a.herkunft.clone(),
        };
        let hier = herkunft(self);
        let dort = herkunft(andere);
        dort.iter()
            .all(|(lauf, folge)| hier.get(lauf).is_some_and(|f| f >= folge))
    }

    /// Eine echte Änderung im Programmlauf `lauf`.
    pub(crate) fn weiterzaehlen(&mut self, lauf: &str) {
        self.herkunft_festhalten();
        self.folge += 1;
        self.herkunft.insert(lauf.to_owned(), self.folge);
        // Fehlt einmal ein sehr alter Lauf, bleibt höchstens eine Sicherung zu viel liegen.
        while self.herkunft.len() > LAEUFE {
            let aeltester = self.herkunft.iter().min_by_key(|(_, folge)| **folge);
            let Some(aeltester) = aeltester.map(|(lauf, _)| lauf.clone()) else {
                break;
            };
            self.herkunft.remove(&aeltester);
        }
    }

    /// Bringt Werte aus einer Datei in die Grenzen, die sonst jeder Befehl einhält.
    pub fn begrenzen(&mut self) {
        self.name = auswahl_name(&self.name).unwrap_or_else(|| OHNE_NAMEN.into());
        self.zeitraum.begrenzen();
        self.rahmen.begrenzen();
        self.ziel = self.ziel.map(|menge| menge.clamp(1, 9999));
        self.ziel_zuletzt = self.ziel_zuletzt.clamp(1, 9999);
        self.ablage.begrenzen();
        self.text.platz = self.text.platz.map(|v| begrenzt(v, 0.0, 1.0, 0.5));
        self.text.stil.begrenzen();
        for platz in self.ordner.iter_mut().filter_map(|o| o.textplatz.as_mut()) {
            *platz = platz.map(|v| begrenzt(v, 0.0, 1.0, 0.5));
        }
        for stil in self.ordner.iter_mut().filter_map(|o| o.stil.as_mut()) {
            stil.begrenzen();
        }
        for foto in self.fotos.values_mut() {
            if let Some(bearbeitung) = &mut foto.bearbeitung {
                bearbeitung.begrenzen();
            }
        }
    }

    pub fn entscheidung(&self, foto: &FotoId) -> Option<Entscheidung> {
        self.fotos.get(foto)?.entscheidung
    }

    pub fn vorgaben(&self) -> Vorgaben {
        Vorgaben {
            sammeln: self.sammeln,
            rahmen: self.rahmen.clone(),
            volle_aufloesung: self.volle_aufloesung,
            ablauf: self.ablauf,
            ablage: self.ablage.clone(),
        }
    }

    pub fn uebernehmen(&mut self, vorgaben: Vorgaben) {
        self.sammeln = vorgaben.sammeln;
        self.rahmen = vorgaben.rahmen;
        self.volle_aufloesung = vorgaben.volle_aufloesung;
        self.ablauf = vorgaben.ablauf;
        self.ablage = vorgaben.ablage;
    }

    /// Entfernt Einträge, in denen nichts steht, damit der Stand klein bleibt.
    pub(crate) fn aufraeumen(&mut self, foto: &FotoId) {
        if self.fotos.get(foto) == Some(&FotoStand::default())
            && !crate::uebernahme::offen_festhalten(self, foto)
        {
            self.fotos.remove(foto);
        }
    }
}
