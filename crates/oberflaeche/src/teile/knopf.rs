//! Knöpfe in allen Arten und der Tastenhinweis.

use egui::{
    Align, Align2, Color32, Id, Painter, Pos2, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui,
    Vec2, Widget, WidgetInfo, emath::Rot2, pos2, vec2,
};

use super::{
    Bild, Schrift, Stand, Untergrund, fokusring, gefaerbt, gerundet, id, maler_auf, mit_druck,
    mit_hinweis, taster, taster_mit,
};
use crate::{
    Aussehen,
    farben::{Farben, Tiefe, durchsichtig, flaeche, mischen, rund, schatten},
    kennung::{Merkmal, melden},
    schrift::{GRUND, KLEIN, NEBEN, Schnitt},
    symbole::{Symbol, symbol},
};

/// Aussehen eines Knopfs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Art {
    /// ohne Fläche, bis man darüberfährt
    #[default]
    Still,
    /// mit Fläche
    Normal,
    /// in Akzentfarbe: das Wichtigste auf der Seite
    Haupt,
    /// wie `Haupt`, größer
    Gross,
    /// Unter der Karte auf der Ordnerseite
    Start,
    /// in den Werkzeugen der unteren Leiste, lässt sich einschalten
    Feld,
    /// mit Häkchen, für eine Reihe von Wörtern
    Haken,
    /// schwebt für sich allein, wie eine kleine Leiste
    Schwebend,
}

struct Masse {
    hoehe: f32,
    innen: f32,
    abstand: f32,
    ecken: f32,
    ecken_gedrueckt: f32,
    faktor: f32,
    symbol: f32,
}

impl Art {
    const fn masse(self) -> Masse {
        let (hoehe, innen, abstand, ecken) = match self {
            Self::Still | Self::Normal | Self::Haupt => (40.0, 14.0, 8.0, 12.0),
            Self::Gross => (48.0, 20.0, 8.0, 14.0),
            Self::Start => (56.0, 20.0, 8.0, 20.0),
            Self::Feld => (40.0, 11.0, 7.0, 12.0),
            Self::Haken => (28.0, 6.0, 6.0, 9.0),
            Self::Schwebend => (44.0, 14.0, 9.0, 18.0),
        };
        let (ecken_gedrueckt, faktor) = match self {
            Self::Still | Self::Normal | Self::Haupt => (22.0, 0.96),
            Self::Gross | Self::Start => (ecken, 0.96),
            Self::Schwebend => (24.0, 0.96),
            Self::Feld | Self::Haken => (ecken, 1.0),
        };
        let symbol = if matches!(self, Self::Feld) {
            18.0
        } else {
            20.0
        };
        Masse {
            hoehe,
            innen,
            abstand,
            ecken,
            ecken_gedrueckt,
            faktor,
            symbol,
        }
    }
}

/// Knopf mit Text, Symbol oder beidem und einem Tastenhinweis.
pub struct Knopf<'a> {
    teil: &'a str,
    text: &'a str,
    name: &'a str,
    art: Art,
    bild: Option<Bild>,
    taste: Option<&'a str>,
    an: bool,
    /// lässt sich ein- und ausschalten, statt nur einmal zu wirken
    schaltet: bool,
    gezeigt: bool,
    schmale_ziffern: bool,
    auf: Untergrund,
    grund: Option<Color32>,
    breite: Option<f32>,
    hoehe: Option<f32>,
    innen: Option<f32>,
    hinweis: Option<&'a str>,
    id: Option<Id>,
}

impl<'a> Knopf<'a> {
    pub fn neu(teil: &'a str, text: &'a str) -> Self {
        Self {
            teil,
            text,
            name: text,
            art: Art::Still,
            bild: None,
            taste: None,
            an: false,
            schaltet: false,
            gezeigt: false,
            schmale_ziffern: false,
            auf: Untergrund::Karte,
            grund: None,
            breite: None,
            hoehe: None,
            innen: None,
            hinweis: None,
            id: None,
        }
    }

    /// Schwebender Knopf nur mit Symbol. Der Name steht im Hinweis.
    pub fn rund(teil: &'a str, name: &'a str, symbol: Symbol) -> Self {
        Self {
            name,
            hinweis: Some(name),
            innen: Some(12.0),
            ..Self::neu(teil, "")
                .art(Art::Schwebend)
                .bild(Bild::Symbol(symbol))
        }
    }

    pub fn art(mut self, art: Art) -> Self {
        self.art = art;
        self
    }

    pub fn symbol(self, symbol: Symbol) -> Self {
        self.bild(Bild::Symbol(symbol))
    }

    pub fn bild(mut self, bild: Bild) -> Self {
        self.bild = Some(bild);
        self
    }

    pub fn taste(mut self, taste: &'a str) -> Self {
        self.taste = Some(taste);
        self
    }

    /// Eingeschaltet. Gilt für `Feld` und `Haken`.
    pub fn an(mut self, an: bool) -> Self {
        self.an = an;
        self.schaltet = true;
        self
    }

    /// Bei `Haken`: Zu diesem Wort ist gerade das Feld zu sehen.
    pub fn gezeigt(mut self, gezeigt: bool) -> Self {
        self.gezeigt = gezeigt;
        self
    }

    /// Ziffern so breit, wie sie aussehen, für feste Beschriftungen wie „16:9“.
    pub(crate) fn schmale_ziffern(mut self) -> Self {
        self.schmale_ziffern = true;
        self
    }

    pub fn auf(mut self, auf: Untergrund) -> Self {
        self.auf = auf;
        self
    }

    /// Feste Breite statt der des Inhalts.
    /// Wird anders vorgelesen, wenn der Text allein nicht genug sagt.
    pub fn vorlesen(mut self, name: &'a str) -> Self {
        self.name = name;
        self
    }

    /// Andere Fläche für [`Art::Normal`], etwa auf einem Feld in derselben Farbe.
    pub fn grund(mut self, grund: Color32) -> Self {
        self.grund = Some(grund);
        self
    }

    pub fn breite(mut self, breite: f32) -> Self {
        self.breite = Some(breite);
        self
    }

    pub fn hoehe(mut self, hoehe: f32) -> Self {
        self.hoehe = Some(hoehe);
        self
    }

    /// Abstand vom Rand zum Inhalt.
    pub fn innen(mut self, innen: f32) -> Self {
        self.innen = Some(innen);
        self
    }

    /// Eigene Id, wenn dieselbe Kennung im Fenster zweimal vorkommt.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Erklärung beim Überfahren.
    pub fn hinweis(mut self, hinweis: &'a str) -> Self {
        self.hinweis = Some(hinweis);
        self
    }

    /// Fläche, Schrift und Tiefe. Eine durchscheinende Fläche bleibt durchscheinend.
    fn farben(&self, f: &Farben, ueber: bool) -> (Color32, Color32, Tiefe) {
        let je = |ueberfahren: Color32, sonst: Color32| if ueber { ueberfahren } else { sonst };
        let im_feld = durchsichtig(f.flaeche, 0.75);
        match self.art {
            Art::Still => (je(f.hoch, Color32::TRANSPARENT), f.text, Tiefe::Flach),
            Art::Normal if self.auf == Untergrund::Feld => {
                (je(f.druck, im_feld), f.text, Tiefe::Flach)
            }
            Art::Normal => (
                je(f.druck, self.grund.unwrap_or(f.hoch)),
                f.text,
                Tiefe::Kante,
            ),
            Art::Haupt | Art::Gross | Art::Start => (
                je(mischen(f.akz, f.text, 0.1), f.akz),
                f.aufakz,
                Tiefe::Kraeftig,
            ),
            Art::Feld if self.an => (f.akz, f.aufakz, Tiefe::Flach),
            Art::Feld => (je(f.druck, im_feld), f.text, Tiefe::Flach),
            Art::Haken if self.gezeigt => (f.wahl, f.text, Tiefe::Flach),
            Art::Haken => (je(f.druck, Color32::TRANSPARENT), f.text, Tiefe::Flach),
            Art::Schwebend => (je(f.hoch, f.flaeche), f.text, Tiefe::Schwebend),
        }
    }
}

impl Knopf<'_> {
    fn schrift(&self, farbe: Color32) -> Schrift {
        let groesse = match self.art {
            Art::Haken => NEBEN,
            Art::Start => 15.0,
            _ => GRUND,
        };
        let schnitt = match self.art {
            Art::Haupt | Art::Gross | Art::Start => Schnitt::Halbfett,
            _ => Schnitt::Mittel,
        };
        Schrift::neu(groesse, schnitt, farbe).schmale_ziffern(self.schmale_ziffern)
    }

    /// Breite ohne den Text und die des Textes.
    fn breiten(&self, ui: &Ui) -> (f32, f32) {
        let masse = self.art.masse();
        let innen = self.innen.unwrap_or(masse.innen);
        let taste = self.taste.filter(|_| Aussehen::von(ui.ctx()).tasten);
        let mut fest = Vec2::ZERO;
        let mut stuecke = 0;
        let mut dazu = |groesse: f32| {
            fest.x += groesse;
            stuecke += 1;
        };
        if self.art == Art::Haken {
            dazu(HAKEN);
        }
        if let Some(bild) = self.bild {
            dazu(bild.platz(masse.symbol).x);
        }
        if let Some(taste) = taste {
            dazu(tastenbreite(ui, taste, Tastengroesse::Normal));
        }
        let text = self.schrift(Color32::BLACK).breite(ui, self.text);
        if !self.text.is_empty() {
            stuecke += 1;
        }
        let luft = masse.abstand * (stuecke.max(1) - 1) as f32;
        (fest.x + luft + 2.0 * innen, text)
    }

    /// So breit wird er, wenn genug Platz ist.
    pub(crate) fn bedarf(&self, ui: &Ui) -> f32 {
        let (ohne_text, text) = self.breiten(ui);
        ohne_text + text
    }
}

impl Widget for Knopf<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let Aussehen { farben, tasten, .. } = Aussehen::von(ui.ctx());
        let masse = self.art.masse();
        let innen = self.innen.unwrap_or(masse.innen);
        let schrift = |farbe| self.schrift(farbe);
        let taste = self.taste.filter(|_| tasten);
        let (ohne_text, text) = self.breiten(ui);
        let breite = self.breite.unwrap_or_else(|| {
            let frei = ui.available_width();
            let ganz = ohne_text + text;
            // Ein Punkt zu wenig kommt vom Runden, erst darüber wird gekürzt
            if ganz > frei + 1.0 { frei } else { ganz }
        });
        let platz = (breite - ohne_text).clamp(0.0, text.max(0.0));

        let hoehe = self.hoehe.unwrap_or(masse.hoehe);
        let (_, lage) = ui.allocate_space(vec2(breite, hoehe));
        let info = if self.schaltet {
            WidgetInfo::selected(Role::Button, ui.is_enabled(), self.an, self.name)
        } else {
            WidgetInfo::labeled(Role::Button, ui.is_enabled(), self.name)
        };
        let id = self.id.unwrap_or_else(|| id(self.teil));
        let antwort = taster_mit(ui, id, self.teil, lage, Sense::click(), info);
        let stand = Stand::von(ui.ctx(), &antwort);
        let (fuellung, vorn, tiefe) = self.farben(&farben, stand.ueberfahren);

        let ruhe = if self.art == Art::Feld && self.an {
            16.0
        } else {
            masse.ecken
        };
        let (ecken, faktor) = if stand.gedrueckt && masse.faktor < 1.0 {
            (masse.ecken_gedrueckt, masse.faktor)
        } else {
            (ruhe, 1.0)
        };
        let ecken_jetzt = gerundet(ui.ctx(), antwort.id, ecken);
        let fuellung_jetzt = gefaerbt(ui.ctx(), antwort.id, fuellung);
        let mut gekuerzt = false;
        mit_druck(ui, &antwort, lage, faktor, |ui| {
            let maler = ui.painter();
            if self.art == Art::Haken && self.gezeigt && ui.is_enabled() {
                let dunkel = Color32::from_black_alpha(0x33);
                schatten(maler, lage, ecken, [0.0, 1.0], 3.0, 0.0, dunkel);
            }
            if fuellung_jetzt != Color32::TRANSPARENT {
                flaeche(maler, lage, ecken_jetzt, fuellung_jetzt, tiefe, &farben);
            }
            melden(ui.ctx(), || {
                let merkmal = Merkmal::neu(self.teil, lage).ecken(ecken);
                if fuellung == Color32::TRANSPARENT {
                    merkmal
                } else {
                    merkmal.grund(fuellung)
                }
            });

            let maler = maler_auf(ui, fuellung, vorn, &farben);
            let mitte = lage.center().y;
            let mut x = lage.left() + innen;
            if !matches!(self.art, Art::Feld) || self.text.is_empty() {
                // Inhalt steht mittig, wenn der Knopf breiter ist
                x += (breite - ohne_text - platz).max(0.0) / 2.0;
            }
            if self.art == Art::Haken {
                haken(ui, pos2(x + HAKEN / 2.0, mitte), self.an, &farben);
                x += HAKEN + masse.abstand;
            }
            if let Some(bild) = self.bild {
                let weit = bild.platz(masse.symbol).x;
                bild.zeichnen(ui, &maler, pos2(x + weit / 2.0, mitte), masse.symbol, vorn);
                x += weit + masse.abstand;
            }
            if !self.text.is_empty() {
                let kasten =
                    Rect::from_min_max(pos2(x, lage.top()), pos2(x + platz, lage.bottom()));
                gekuerzt = schrift(vorn).schreiben(ui, &maler, kasten, Align::Min, self.text);
                x += platz + masse.abstand;
            }
            if let Some(wort) = taste {
                taste_in(
                    ui,
                    &maler,
                    pos2(x, mitte),
                    Align2::LEFT_CENTER,
                    wort,
                    Tastengroesse::Normal,
                    vorn,
                );
            }
        });
        if stand.tastatur {
            fokusring(ui, lage, ecken, 2.0);
        }
        mit_hinweis(antwort, gekuerzt, self.text, self.hinweis)
    }
}

#[test]
fn startknopf_hat_die_masse_unter_der_karte() {
    use crate::kennung;

    let ctx = egui::Context::default();
    crate::einrichten(&ctx, Aussehen::default());
    kennung::aufzeichnen(&ctx);
    ctx.run_ui(Default::default(), |ui| {
        ui.add(
            Knopf::neu("los", "Aussuchen starten")
                .art(Art::Start)
                .breite(392.0)
                .taste("↵"),
        );
    })
    .textures_delta
    .clear();
    let teile = kennung::aufgezeichnet(&ctx);
    let [knopf, text, taste] = teile.as_slice() else {
        panic!("{teile:?}")
    };
    assert_eq!(knopf.lage.size(), vec2(392.0, 56.0));
    assert_eq!(knopf.ecken, Some(20.0));
    assert_eq!(knopf.grund, Some(Aussehen::default().farben.akz));
    let schrift = text.text.as_ref().expect("Beschriftung");
    assert_eq!(
        (schrift.groesse, schrift.schnitt),
        (15.0, Schnitt::Halbfett)
    );
    assert!((taste.lage.left() - text.lage.right() - 8.0).abs() < 0.1);
    assert_eq!(taste.lage.height(), 19.0);
    assert!(
        text.lage
            .union(taste.lage)
            .center()
            .distance(knopf.lage.center())
            < 0.1
    );
}

/// Größe des Kästchens mit Häkchen
const HAKEN: f32 = 14.0;

fn haken(ui: &Ui, mitte: Pos2, an: bool, farben: &Farben) {
    let kasten = Rect::from_center_size(mitte, Vec2::splat(HAKEN));
    let maler = ui.painter();
    if an {
        maler.rect_filled(kasten, rund(5.0), farben.akz);
        // Zwei Striche, 2 breit, um 42 Grad gedreht wie im Prototyp
        let drehung = Rot2::from_angle(42.0_f32.to_radians());
        let punkt = |x: f32, y: f32| mitte + vec2(0.5, -0.5) + drehung * vec2(x, y);
        let strich = Stroke::new(2.0, farben.aufakz);
        maler.line(
            vec![punkt(-3.0, 3.5), punkt(2.0, 3.5), punkt(2.0, -4.5)],
            strich,
        );
    } else {
        let strich = Stroke::new(1.8, farben.leise);
        maler.rect_stroke(kasten, rund(5.0), strich, StrokeKind::Inside);
    }
    melden(ui.ctx(), || {
        let merkmal = Merkmal::neu("hkn", kasten).ecken(5.0);
        if an {
            merkmal.grund(farben.akz)
        } else {
            merkmal
        }
    });
}

/// Wie groß ein Tastenhinweis ist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tastengroesse {
    /// in der Ecke eines Werkzeugs
    Klein,
    /// in Knöpfen
    Normal,
    /// in der Übersicht der Tasten
    Gross,
}

struct Tastenmasse {
    hoehe: f32,
    innen: f32,
    ecken: f32,
    schrift: f32,
    symbol: f32,
}

impl Tastengroesse {
    const fn masse(self) -> Tastenmasse {
        let (hoehe, innen, ecken, schrift, symbol) = match self {
            Self::Klein => (16.0, 4.0, 5.0, 10.0, 10.0),
            Self::Normal => (19.0, 5.0, 6.0, 11.0, 12.0),
            Self::Gross => (26.0, 5.0, 8.0, 13.0, 12.0),
        };
        Tastenmasse {
            hoehe,
            innen,
            ecken,
            schrift,
            symbol,
        }
    }
}

/// Tastenhinweis. `ort` ist die Stelle, an der `anker` liegt.
///
/// Pfeile werden als Symbol gezeichnet. In [`Knopf`] und [`Werkzeugknopf`] geht das von allein.
pub fn taste(ui: &Ui, ort: Pos2, anker: Align2, wort: &str, farbe: Color32) -> Rect {
    let groesse = Tastengroesse::Normal;
    taste_in(ui, ui.painter(), ort, anker, wort, groesse, farbe)
}

pub(crate) fn tastenbreite(ui: &Ui, wort: &str, groesse: Tastengroesse) -> f32 {
    let masse = groesse.masse();
    let inhalt = if pfeil(wort).is_some() {
        masse.symbol
    } else {
        Schrift::neu(masse.schrift, Schnitt::Halbfett, Color32::BLACK).breite(ui, wort)
    };
    masse.hoehe.max(inhalt + 2.0 * masse.innen)
}

/// Winkel, um den der Pfeil nach rechts gedreht wird
fn pfeil(wort: &str) -> Option<f32> {
    match wort {
        "→" => Some(0.0),
        "←" => Some(std::f32::consts::PI),
        _ => None,
    }
}

pub(crate) fn taste_in(
    ui: &Ui,
    maler: &Painter,
    ort: Pos2,
    anker: Align2,
    wort: &str,
    groesse: Tastengroesse,
    farbe: Color32,
) -> Rect {
    let masse = groesse.masse();
    let (ecken, zeichen) = (masse.ecken, masse.symbol);
    let lage = anker.anchor_size(ort, vec2(tastenbreite(ui, wort, groesse), masse.hoehe));
    let grund = durchsichtig(farbe, 0.11);
    maler.rect_filled(lage, rund(ecken), grund);
    if let Some(winkel) = pfeil(wort) {
        symbol(
            maler,
            lage.center(),
            zeichen,
            Symbol::Pfeil,
            false,
            winkel,
            farbe,
        );
    } else {
        let schrift = Schrift::neu(masse.schrift, Schnitt::Halbfett, farbe);
        let satz = schrift.zeile(ui, wort, f32::INFINITY);
        schrift.malen(ui, maler, lage.center() - satz.size() / 2.0, satz);
    }
    melden(ui.ctx(), || {
        let merkmal = Merkmal::neu("taste", lage).grund(grund).ecken(ecken);
        if pfeil(wort).is_some() {
            merkmal
        } else {
            merkmal.text(wort, masse.schrift, Schnitt::Halbfett, farbe)
        }
    });
    if pfeil(wort).is_some() {
        melden(ui.ctx(), || {
            let platz = Rect::from_center_size(lage.center(), Vec2::splat(zeichen));
            Merkmal::neu("symbol", platz)
        });
    }
    lage
}

/// Werkzeug in der unteren Leiste: Symbol, darunter der Name, oben rechts die Taste.
pub struct Werkzeugknopf<'a> {
    teil: &'a str,
    text: &'a str,
    symbol: Symbol,
    taste: Option<&'a str>,
    an: Option<bool>,
    geaendert: bool,
    gedrueckt: bool,
    ohne_namen: bool,
    winkel: f32,
    groesse: f32,
}

impl<'a> Werkzeugknopf<'a> {
    pub fn neu(teil: &'a str, text: &'a str, symbol: Symbol) -> Self {
        Self {
            teil,
            text,
            symbol,
            taste: None,
            an: None,
            geaendert: false,
            gedrueckt: false,
            ohne_namen: false,
            winkel: 0.0,
            groesse: 1.0,
        }
    }

    pub fn taste(mut self, taste: Option<&'a str>) -> Self {
        self.taste = taste;
        self
    }

    /// Ob das Werkzeug offen ist. Ohne diese Angabe wirkt der Knopf nur einmal, wie „Drehen“.
    pub fn an(mut self, an: bool) -> Self {
        self.an = Some(an);
        self
    }

    /// Am Foto ist damit schon etwas geändert.
    pub fn geaendert(mut self, geaendert: bool) -> Self {
        self.geaendert = geaendert;
        self
    }

    /// Sieht gedrückt aus, weil gerade seine Taste gedrückt wurde.
    pub fn gedrueckt(mut self, gedrueckt: bool) -> Self {
        self.gedrueckt = gedrueckt;
        self
    }

    /// Nur das Symbol. Der Name steht dann im Hinweis.
    pub fn ohne_namen(mut self, ohne: bool) -> Self {
        self.ohne_namen = ohne;
        self
    }

    /// Dreht das Symbol im Uhrzeigersinn und macht es um den Faktor größer.
    pub fn form(mut self, winkel: f32, groesse: f32) -> Self {
        (self.winkel, self.groesse) = (winkel, groesse);
        self
    }

    fn wort(&self) -> &'a str {
        if self.ohne_namen { "" } else { self.text }
    }

    fn schrift(&self, farbe: Color32) -> Schrift {
        let schnitt = if self.geaendert {
            Schnitt::Halbfett
        } else {
            Schnitt::Mittel
        };
        Schrift::neu(KLEIN, schnitt, farbe)
    }

    /// So breit wird er. Damit lässt sich eine Reihe rechts ausrichten.
    pub fn breite(&self, ui: &Ui) -> f32 {
        68.0_f32.max(self.schrift(Color32::BLACK).breite(ui, self.wort()) + 12.0)
    }
}

impl Widget for Werkzeugknopf<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let Aussehen { farben, tasten, .. } = Aussehen::von(ui.ctx());
        let an = self.an == Some(true);
        let (vorn, neben) = match (an, self.geaendert) {
            (true, _) => (farben.aufaw, farben.aufaw),
            (false, true) => (farben.akz, farben.akz),
            (false, false) => (farben.text, farben.leise),
        };
        let (schrift, wort, breite) = (self.schrift(neben), self.wort(), self.breite(ui));
        let (_, lage) = ui.allocate_space(vec2(breite, 54.0));
        let info = match self.an {
            Some(an) => WidgetInfo::selected(Role::Button, ui.is_enabled(), an, self.text),
            None => WidgetInfo::labeled(Role::Button, ui.is_enabled(), self.text),
        };
        let antwort = taster(ui, self.teil, lage, Sense::click(), info);
        let mut stand = Stand::von(ui.ctx(), &antwort);
        stand.gedrueckt |= self.gedrueckt;

        let fuellung = if an {
            farben.aw
        } else if stand.gedrueckt {
            farben.druck
        } else if stand.ueberfahren {
            farben.hoch
        } else {
            Color32::TRANSPARENT
        };
        let (ecken, faktor) = if stand.gedrueckt {
            (22.0, 0.94)
        } else {
            (12.0, 1.0)
        };
        let ecken_jetzt = gerundet(ui.ctx(), antwort.id, ecken);
        let fuellung_jetzt = gefaerbt(ui.ctx(), antwort.id, fuellung);
        mit_druck(ui, &antwort, lage, faktor, |ui| {
            let maler = ui.painter();
            maler.rect_filled(lage, rund(ecken_jetzt), fuellung_jetzt);
            melden(ui.ctx(), || {
                let merkmal = Merkmal::neu(self.teil, lage).ecken(ecken);
                if fuellung == Color32::TRANSPARENT {
                    merkmal
                } else {
                    merkmal.grund(fuellung)
                }
            });
            let mitte = pos2(lage.center().x, lage.top() + 19.0);
            let groesse = SYMBOL * self.groesse;
            let zeichen = self.symbol;
            symbol(maler, mitte, groesse, zeichen, false, self.winkel, vorn);
            melden(ui.ctx(), || {
                let platz = Rect::from_center_size(mitte, Vec2::splat(groesse));
                Merkmal::neu("symbol", platz)
            });
            if !wort.is_empty() {
                // Einen Punkt höher als gerechnet: Der Browser rundet hier ab
                let ecke = pos2(lage.left(), lage.top() + 32.0);
                let kasten = Rect::from_min_size(ecke, vec2(breite, 16.0));
                schrift.schreiben(ui, maler, kasten, Align::Center, wort);
            }
            // Selbst vergebene Tasten können lang sein. Dann steht die Taste nur im Hinweis
            let frei = (breite - SYMBOL) / 2.0 - 3.0;
            let taste = self.taste.filter(|_| tasten);
            let klein = Tastengroesse::Klein;
            if let Some(taste) = taste.filter(|t| tastenbreite(ui, t, klein) <= frei) {
                let ort = lage.right_top() + vec2(-3.0, 3.0);
                let farbe = if an { farben.aufaw } else { farben.leise };
                taste_in(ui, maler, ort, Align2::RIGHT_TOP, taste, klein, farbe);
            }
        });
        if stand.tastatur {
            fokusring(ui, lage, ecken, 2.0);
        }
        if self.ohne_namen {
            let hinweis = match self.taste {
                Some(taste) => format!("{} ({taste})", self.text),
                None => self.text.to_owned(),
            };
            return mit_hinweis(antwort, false, self.text, Some(&hinweis));
        }
        antwort
    }
}

/// Größe der Symbole in der unteren Leiste
const SYMBOL: f32 = 20.0;

/// Plus und Minus am Zahlenfeld, etwas stärker beim Drücken.
pub(super) fn kleiner_knopf(
    ui: &Ui,
    teil: &str,
    name: &str,
    lage: Rect,
    zeichen: Symbol,
) -> Response {
    let farben = Aussehen::von(ui.ctx()).farben;
    let info = WidgetInfo::labeled(Role::Button, ui.is_enabled(), name);
    let antwort = taster(ui, teil, lage, Sense::click(), info);
    let stand = Stand::von(ui.ctx(), &antwort);
    let (ecken, faktor) = if stand.gedrueckt {
        (20.0, 0.92)
    } else {
        (12.0, 1.0)
    };
    let ecken_jetzt = gerundet(ui.ctx(), antwort.id, ecken);
    mit_druck(ui, &antwort, lage, faktor, |ui| {
        let maler = ui.painter();
        flaeche(maler, lage, ecken_jetzt, farben.hoch, Tiefe::Kante, &farben);
        melden(ui.ctx(), || {
            Merkmal::neu(teil, lage).grund(farben.hoch).ecken(ecken)
        });
        Bild::Symbol(zeichen).zeichnen(ui, maler, lage.center(), 20.0, farben.text);
    });
    if stand.tastatur {
        fokusring(ui, lage, ecken, 2.0);
    }
    antwort
}
