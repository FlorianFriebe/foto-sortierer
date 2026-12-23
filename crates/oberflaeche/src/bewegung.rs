//! Bewegung: Kurven, Dauern und unterbrechbare Übergänge (docs/design.md, Abschnitt 4).

use std::any::Any;

use egui::{Color32, Context, Id, Pos2, Rect, Vec2};

use crate::{Aussehen, farben::mischen};

/// Verlauf einer Bewegung von 0 bis 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kurve {
    /// Feder „Weich“, die Vorgabe
    Weich,
    /// Feder „Lebhaft“, schwingt etwas über
    Lebhaft,
    /// Feder „Ruhig“
    Ruhig,
    /// Werkzeuge und Flüge zwischen Ansichten
    Glatt,
    /// Foto verlässt den Bildschirm
    Weg,
    /// Foto fliegt zur Auswahl
    Flug,
    /// Farbwechsel, wie `ease`
    Sanft,
    Linear,
}

const WEICH: [(f32, f32); 11] = [
    (0.0, 0.0),
    (0.05, 0.075),
    (0.1, 0.228),
    (0.15, 0.39),
    (0.2, 0.537),
    (0.3, 0.751),
    (0.4, 0.874),
    (0.5, 0.939),
    (0.6, 0.971),
    (0.8, 0.994),
    (1.0, 1.0),
];
const LEBHAFT: [(f32, f32); 11] = [
    (0.0, 0.0),
    (0.015, 0.012),
    (0.05, 0.1),
    (0.13, 0.42),
    (0.21, 0.72),
    (0.29, 0.91),
    (0.37, 1.005),
    (0.45, 1.03),
    (0.56, 1.022),
    (0.72, 1.004),
    (1.0, 1.0),
];

impl Kurve {
    /// Kurve der eingestellten Feder.
    pub const fn feder(feder: Feder) -> Self {
        match feder {
            Feder::Weich | Feder::Aus => Self::Weich,
            Feder::Ruhig => Self::Ruhig,
            Feder::Lebhaft => Self::Lebhaft,
        }
    }

    /// Fortschritt nach dem Anteil `t` der Dauer.
    pub fn wert(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Weich => stuetzstellen(&WEICH, t),
            Self::Lebhaft => stuetzstellen(&LEBHAFT, t),
            Self::Ruhig => bezier([0.2, 0.0, 0.0, 1.0], t),
            Self::Glatt => bezier([0.3, 0.0, 0.1, 1.0], t),
            Self::Weg => bezier([0.4, 0.0, 0.9, 0.6], t),
            Self::Flug => bezier([0.4, 0.0, 0.15, 1.0], t),
            Self::Sanft => bezier([0.25, 0.1, 0.25, 1.0], t),
            Self::Linear => t,
        }
    }
}

fn stuetzstellen(stellen: &[(f32, f32)], t: f32) -> f32 {
    for paar in stellen.windows(2) {
        let [(t0, w0), (t1, w1)] = [paar[0], paar[1]];
        if t <= t1 {
            return w0 + (w1 - w0) * (t - t0) / (t1 - t0);
        }
    }
    1.0
}

/// Wie `cubic-bezier(x1, y1, x2, y2)`.
fn bezier([x1, y1, x2, y2]: [f32; 4], t: f32) -> f32 {
    let punkt = |a: f32, b: f32, s: f32| {
        let r = 1.0 - s;
        3.0 * r * r * s * a + 3.0 * r * s * s * b + s * s * s
    };
    // x steigt mit s, also lässt sich s durch Halbieren finden
    let (mut unten, mut oben) = (0.0_f32, 1.0_f32);
    for _ in 0..24 {
        let mitte = (unten + oben) / 2.0;
        if punkt(x1, x2, mitte) < t {
            unten = mitte;
        } else {
            oben = mitte;
        }
    }
    punkt(y1, y2, (unten + oben) / 2.0)
}

/// Einstellung „Übergänge“.
pub use kern::einstellungen::Uebergaenge as Feder;

/// Was sich bewegt. Dauer und Kurve stehen in der Tabelle im Design.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Uebergang {
    FotoEntscheiden,
    FotoZurAuswahl,
    NaechstesFoto,
    FotoLage,
    /// losgelassen, bevor es für Ja oder Nein reichte
    FotoZurueck,
    WerkzeugOeffnen,
    AufklappenAuf,
    AufklappenZu,
    Umschalten,
    AnsichtWechseln,
    MeldungEin,
    MeldungAus,
    /// Knopf wird beim Drücken runder und kleiner
    Druecken,
    /// Farbe beim Überfahren
    Faerben,
    /// Herz und Kreuz werden etwas größer
    Symbol,
}

impl Uebergang {
    pub const fn millisekunden(self) -> f32 {
        match self {
            Self::FotoEntscheiden | Self::WerkzeugOeffnen => 340.0,
            Self::FotoZurAuswahl => 480.0,
            Self::NaechstesFoto => 320.0,
            Self::FotoLage | Self::AnsichtWechseln => 500.0,
            Self::FotoZurueck => 380.0,
            Self::AufklappenAuf => 440.0,
            Self::AufklappenZu => 140.0,
            Self::Umschalten => 450.0,
            Self::MeldungEin => 520.0,
            Self::MeldungAus | Self::Symbol => 200.0,
            Self::Druecken => 350.0,
            Self::Faerben => 150.0,
        }
    }

    pub const fn kurve(self, feder: Feder) -> Kurve {
        match self {
            Self::FotoEntscheiden => Kurve::Weg,
            Self::FotoZurAuswahl => Kurve::Flug,
            Self::WerkzeugOeffnen | Self::AnsichtWechseln | Self::Symbol => Kurve::Glatt,
            Self::AufklappenZu | Self::MeldungAus => Kurve::Linear,
            Self::Faerben => Kurve::Sanft,
            Self::NaechstesFoto
            | Self::FotoLage
            | Self::FotoZurueck
            | Self::AufklappenAuf
            | Self::Umschalten
            | Self::MeldungEin
            | Self::Druecken => Kurve::feder(feder),
        }
    }
}

/// Wer schneller als in diesem Abstand entscheidet, bekommt halb so lange Übergänge (Sekunden).
const EILIG: f64 = 0.45;

/// Wie schnell sich gerade alles bewegt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Takt {
    pub feder: Feder,
    /// Einstellung „Animationseffekte“ von Windows. Aus heißt: alles sofort.
    pub windows_animiert: bool,
    letzte: Option<f64>,
    eilig: bool,
}

impl Default for Takt {
    fn default() -> Self {
        Self::neu(Feder::default(), true)
    }
}

impl Takt {
    /// `windows_animiert` ist die Einstellung „Animationseffekte“ von Windows.
    pub fn neu(feder: Feder, windows_animiert: bool) -> Self {
        Self {
            feder,
            windows_animiert,
            letzte: None,
            eilig: false,
        }
    }

    pub fn steht(&self) -> bool {
        self.feder == Feder::Aus || !self.windows_animiert
    }

    /// Merkt sich ein Ja oder Nein zur Zeit `jetzt` in Sekunden.
    pub fn entschieden(&mut self, jetzt: f64) {
        self.eilig = self.letzte.is_some_and(|letzte| jetzt - letzte < EILIG);
        self.letzte = Some(jetzt);
    }

    /// Dauer in Sekunden.
    pub fn dauer(&self, uebergang: Uebergang) -> f64 {
        self.sekunden(uebergang.millisekunden())
    }

    /// Rechnet eine Dauer aus dem Prototyp um: Tempo der Feder, Eile, stehende Bewegung.
    pub fn sekunden(&self, millisekunden: f32) -> f64 {
        if self.steht() {
            return 0.0;
        }
        let tempo = match self.feder {
            Feder::Weich => 0.95,
            Feder::Ruhig => 0.7,
            Feder::Lebhaft | Feder::Aus => 1.0,
        };
        let eile = if self.eilig { 0.5 } else { 1.0 };
        f64::from(millisekunden) / 1000.0 * tempo * eile
    }
}

/// Werte, die sich bewegen lassen. `t` darf über 1 liegen, wenn die Feder überschwingt.
pub trait Bewegbar: Copy + PartialEq {
    fn zwischen(von: Self, nach: Self, t: f32) -> Self;
}

impl Bewegbar for f32 {
    fn zwischen(von: Self, nach: Self, t: f32) -> Self {
        von + (nach - von) * t
    }
}

impl Bewegbar for Vec2 {
    fn zwischen(von: Self, nach: Self, t: f32) -> Self {
        von + (nach - von) * t
    }
}

impl Bewegbar for Pos2 {
    fn zwischen(von: Self, nach: Self, t: f32) -> Self {
        von + (nach - von) * t
    }
}

impl Bewegbar for Rect {
    fn zwischen(von: Self, nach: Self, t: f32) -> Self {
        Self::from_min_max(
            Pos2::zwischen(von.min, nach.min, t),
            Pos2::zwischen(von.max, nach.max, t),
        )
    }
}

impl Bewegbar for Color32 {
    fn zwischen(von: Self, nach: Self, t: f32) -> Self {
        mischen(von, nach, t)
    }
}

/// Ein Wert auf dem Weg zu seinem Ziel. Ein neues Ziel beginnt immer bei der aktuellen Lage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bewegung<T> {
    von: T,
    ziel: T,
    beginn: f64,
    dauer: f64,
    kurve: Kurve,
}

impl<T: Bewegbar> Bewegung<T> {
    /// Ruht an einer Stelle.
    pub fn bei(wert: T) -> Self {
        Self {
            von: wert,
            ziel: wert,
            beginn: 0.0,
            dauer: 0.0,
            kurve: Kurve::Linear,
        }
    }

    /// Bewegt sich ab `jetzt` (Sekunden) von der aktuellen Lage zum Ziel. Dasselbe Ziel ändert nichts.
    pub fn nach(&mut self, ziel: T, jetzt: f64, uebergang: Uebergang, takt: &Takt) {
        if takt.steht() {
            *self = Self::bei(ziel);
        } else if ziel != self.ziel {
            *self = Self {
                von: self.wert(jetzt),
                ziel,
                beginn: jetzt,
                dauer: takt.dauer(uebergang),
                kurve: uebergang.kurve(takt.feder),
            };
        }
    }

    pub fn ziel(&self) -> T {
        self.ziel
    }

    pub fn wert(&self, jetzt: f64) -> T {
        if self.laeuft(jetzt) {
            let t = ((jetzt - self.beginn) / self.dauer) as f32;
            T::zwischen(self.von, self.ziel, self.kurve.wert(t))
        } else {
            self.ziel
        }
    }

    pub fn laeuft(&self, jetzt: f64) -> bool {
        jetzt < self.beginn + self.dauer
    }
}

/// Führt einen Wert zu seinem Ziel und zeichnet nur weiter, solange er sich bewegt.
/// Beim ersten Mal steht er sofort am Ziel.
pub fn bewegt<T>(ctx: &Context, id: Id, ziel: T, uebergang: Uebergang) -> T
where
    T: Bewegbar + Any + Send + Sync,
{
    let takt = Aussehen::von(ctx).takt;
    let jetzt = ctx.input(|i| i.time);
    let bewegung = ctx.data_mut(|daten| {
        let bewegung = daten.get_temp_mut_or_insert_with(id, || Bewegung::bei(ziel));
        bewegung.nach(ziel, jetzt, uebergang, &takt);
        *bewegung
    });
    if bewegung.laeuft(jetzt) {
        ctx.request_repaint();
    }
    bewegung.wert(jetzt)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Werte aus Chromium bei t = 1/21 bis 20/21, gemessen mit den Kurven des Prototyps.
    const CHROMIUM: [(Kurve, [f32; 20]); 7] = [
        (
            Kurve::Weich,
            [
                0.0714, 0.2134, 0.3669, 0.5090, 0.6185, 0.7204, 0.7920, 0.8506, 0.8926, 0.9235,
                0.9466, 0.9619, 0.9732, 0.9787, 0.9841, 0.9896, 0.9943, 0.9957, 0.9971, 0.9986,
            ],
        ),
        (
            Kurve::Lebhaft,
            [
                0.0940, 0.2810, 0.4682, 0.6468, 0.7867, 0.8998, 0.9615, 1.0084, 1.0233, 1.0281,
                1.0246, 1.0207, 1.0154, 1.0100, 1.0046, 1.0034, 1.0027, 1.0020, 1.0014, 1.0007,
            ],
        ),
        (
            Kurve::Ruhig,
            [
                0.0255, 0.1388, 0.3247, 0.4754, 0.5845, 0.6670, 0.7319, 0.7842, 0.8270, 0.8624,
                0.8919, 0.9164, 0.9367, 0.9535, 0.9671, 0.9780, 0.9864, 0.9926, 0.9968, 0.9992,
            ],
        ),
        (
            Kurve::Glatt,
            [
                0.0098, 0.0464, 0.1248, 0.2528, 0.3993, 0.5261, 0.6260, 0.7044, 0.7668, 0.8170,
                0.8578, 0.8912, 0.9184, 0.9404, 0.9581, 0.9721, 0.9829, 0.9907, 0.9960, 0.9990,
            ],
        ),
        (
            Kurve::Weg,
            [
                0.0027, 0.0106, 0.0231, 0.0399, 0.0608, 0.0854, 0.1138, 0.1456, 0.1809, 0.2197,
                0.2619, 0.3076, 0.3570, 0.4104, 0.4680, 0.5304, 0.5986, 0.6739, 0.7590, 0.8600,
            ],
        ),
        (
            Kurve::Flug,
            [
                0.0053, 0.0238, 0.0616, 0.1278, 0.2322, 0.3692, 0.5055, 0.6179, 0.7054, 0.7734,
                0.8269, 0.8694, 0.9032, 0.9301, 0.9513, 0.9678, 0.9804, 0.9894, 0.9955, 0.9989,
            ],
        ),
        (
            Kurve::Sanft,
            [
                0.0308, 0.0876, 0.1710, 0.2736, 0.3820, 0.4846, 0.5759, 0.6545, 0.7213, 0.7777,
                0.8251, 0.8647, 0.8977, 0.9248, 0.9469, 0.9645, 0.9780, 0.9881, 0.9949, 0.9988,
            ],
        ),
    ];

    #[test]
    fn kurven_stimmen_an_zwanzig_stellen() {
        for (kurve, soll) in CHROMIUM {
            for (i, soll) in soll.into_iter().enumerate() {
                let t = (i + 1) as f32 / 21.0;
                let ist = kurve.wert(t);
                assert!(
                    (ist - soll).abs() <= 0.005,
                    "{kurve:?} bei {t}: {ist} statt {soll}"
                );
            }
            assert!(kurve.wert(0.0).abs() < 1e-3);
            assert!((kurve.wert(1.0) - 1.0).abs() < 1e-3);
        }
    }

    #[test]
    fn neue_eingabe_springt_nicht() {
        let takt = Takt::default();
        let mut lage = Bewegung::bei(0.0_f32);
        lage.nach(100.0, 10.0, Uebergang::FotoLage, &takt);
        for (jetzt, ziel) in [(10.1, -50.0), (10.13, 300.0), (10.5, 0.0), (10.6, 100.0)] {
            let vorher = lage.wert(jetzt);
            lage.nach(ziel, jetzt, Uebergang::FotoLage, &takt);
            assert!((lage.wert(jetzt) - vorher).abs() < 1e-3);
            let gleich_danach = lage.wert(jetzt + 0.001);
            assert!((gleich_danach - vorher).abs() < 3.0, "springt bei {jetzt}");
        }
        assert_eq!(lage.wert(12.0), 100.0);
        assert!(!lage.laeuft(12.0));
    }

    #[test]
    fn dasselbe_ziel_beginnt_nicht_von_vorn() {
        let takt = Takt::default();
        let mut lage = Bewegung::bei(0.0_f32);
        lage.nach(1.0, 0.0, Uebergang::Umschalten, &takt);
        let einmal = lage;
        lage.nach(1.0, 0.2, Uebergang::Umschalten, &takt);
        assert_eq!(lage, einmal);
    }

    #[test]
    fn aus_heisst_sofort() {
        let aus = Takt {
            feder: Feder::Aus,
            ..Takt::default()
        };
        let windows_aus = Takt {
            windows_animiert: false,
            ..Takt::default()
        };
        for takt in [aus, windows_aus] {
            let mut lage = Bewegung::bei(0.0_f32);
            // auch mitten in einer Bewegung
            lage.nach(1.0, 0.0, Uebergang::FotoLage, &Takt::default());
            lage.nach(1.0, 0.01, Uebergang::FotoLage, &takt);
            assert_eq!(lage.wert(0.01), 1.0);
            assert!(!lage.laeuft(0.01));
        }
    }

    #[test]
    fn tempo_je_feder_und_bei_schnellen_entscheidungen() {
        let nah = |a: f64, b: f64| assert!((a - b).abs() < 1e-6, "{a} statt {b}");
        let mut takt = Takt::default();
        nah(takt.dauer(Uebergang::FotoLage), 0.475);
        takt.feder = Feder::Ruhig;
        nah(takt.dauer(Uebergang::FotoLage), 0.35);
        takt.feder = Feder::Lebhaft;
        nah(takt.dauer(Uebergang::FotoLage), 0.5);

        takt.entschieden(1.0);
        nah(takt.dauer(Uebergang::FotoLage), 0.5);
        takt.entschieden(1.4);
        nah(takt.dauer(Uebergang::FotoLage), 0.25);
        takt.entschieden(1.9);
        nah(takt.dauer(Uebergang::FotoLage), 0.5);
    }

    #[test]
    fn bewegt_zeichnet_nur_solange_noetig() {
        let ctx = Context::default();
        let mut werte = Vec::new();
        let mut letzter = None;
        for bild in 0..60 {
            let eingabe = egui::RawInput {
                time: Some(f64::from(bild) / 60.0),
                ..Default::default()
            };
            let ziel = if bild == 0 { 0.0_f32 } else { 1.0 };
            let mut aus = ctx.run_ui(eingabe, |ui| {
                werte.push(bewegt(
                    ui.ctx(),
                    Id::unique("probe"),
                    ziel,
                    Uebergang::Druecken,
                ));
            });
            aus.textures_delta.clear();
            letzter = aus
                .viewport_output
                .get(&egui::ViewportId::ROOT)
                .map(|v| v.repaint_delay);
        }
        assert_eq!(werte[0], 0.0);
        assert!(werte[5] > 0.0 && werte[5] < 1.0);
        assert_eq!(werte[59], 1.0);
        assert_eq!(letzter, Some(std::time::Duration::MAX), "zeichnet weiter");
    }
}
