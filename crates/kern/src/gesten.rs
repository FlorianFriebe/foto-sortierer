//! Wischen, Zoomen und Doppeltippen erkennen (Design, Abschnitt 6).
//!
//! Eine Zustandsmaschine ohne Fenster: Zeiger, Rad und Zeit hinein, [`Geste`] heraus.
//! Längen in Punkten, Zeiten in Millisekunden. Die Oberfläche führt jede Geste sofort aus und
//! gibt beim nächsten Ereignis das neue [`Umfeld`] mit.

use std::collections::BTreeMap;

use crate::auswahl::Entscheidung;
use crate::einstellungen::{Doppeltippen, Wischweg};
use crate::zuschnitt::zoom_an_ecke;

/// So weit wird das Foto für Ja oder Nein gezogen.
const ZIEHEN: f32 = 110.0;
/// Kurzer Schwung: weniger Weg, dafür schnell.
const SCHWUNG: f32 = 45.0;
const SCHWUNG_TEMPO: f32 = 0.7;
/// Weg mit zwei Fingern auf dem Touchpad.
const WISCHEN: f32 = 190.0;
/// Bis hierhin gilt eine Berührung als Tippen.
const TIPPEN: f32 = 6.0;
/// Ab hier folgt das Foto dem Zeiger.
const FOLGEN: f32 = 5.0;
const DOPPELT_MS: f64 = 400.0;
/// So lange gehört eine Radgeste dem Bereich, in dem sie begann.
const BEREICH_MS: f64 = 180.0;
/// Danach darf die Richtung wieder wechseln.
const ACHSE_MS: f64 = 150.0;
/// Pause, nach der das Foto zurückgleitet.
const RUHE_MS: f64 = 130.0;
/// Pause, nach der wieder entschieden werden darf.
const SPERRE_MS: f64 = 110.0;
/// Nach einer Entscheidung läuft der Schwung oft noch schneller weiter. Neu angesetzt ist erst,
/// wenn er auf diesen Teil seiner Spitze gefallen war und dann deutlich zunimmt.
const ABGEKLUNGEN: f32 = 0.35;
const ZUNAHME: f32 = 2.2;
/// Kleinere Bewegungen zählen dabei nicht, auch nicht das Zurückrollen der Finger.
const RUCK: f32 = 25.0;
/// Zoom je Punkt beim Spreizen. Windows meldet es in ganzen Rasten zu 100 Punkten, eine weite
/// Bewegung sind sieben bis neun davon.
const SPREIZEN: f32 = 0.0015;
/// Zoom je Punkt beim Hoch- und Runterwischen
const HOCHWISCHEN: f32 = 0.004;
/// Doppeltippen und halten vergrößert mindestens so weit, damit sich etwas bewegen lässt.
const GREIF_ZOOM: f32 = 1.25;

/// Punkte je Zeile bei [`Eingabe::Rad`]. Windows meldet auch das Touchpad in Bruchteilen von
/// Zeilen, der Wert entspricht dem Browser, in dem der Prototyp erprobt wurde.
pub const PUNKTE_JE_ZEILE: f32 = 100.0;

/// Rechteck: links, oben, Breite, Höhe.
pub type Flaeche = [f32; 4];

fn mitte([x, y, b, h]: Flaeche) -> [f32; 2] {
    [x + b / 2.0, y + h / 2.0]
}

fn abstand(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bereich {
    Foto,
    Vorschauleiste,
    /// Leisten und Aufklappfelder
    Sonst,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Eingabe {
    /// Maustaste oder Finger auf dem Foto
    Ab {
        finger: u64,
        ort: [f32; 2],
        /// auf einer Griffecke des Ausschnitts
        ecke: bool,
    },
    Bewegt {
        finger: u64,
        ort: [f32; 2],
    },
    Auf {
        finger: u64,
    },
    Abgebrochen {
        finger: u64,
    },
    /// Mausrad oder zwei Finger. Positiv heißt: die Finger gehen nach rechts oder unten.
    Rad {
        um: [f32; 2],
        /// Strg gedrückt, so meldet Windows auch das Spreizen
        strg: bool,
        bereich: Bereich,
    },
    /// Nur Zeit vergangen, siehe [`Gesten::wecken`]
    Zeit,
}

/// Was die Oberfläche gerade zeigt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Umfeld {
    pub zuschnitt_offen: bool,
    pub zoom: f32,
    /// ganzes Foto mit Rand, das hat keinen Zoom
    pub ganz: bool,
    /// das angezeigte Foto
    pub foto: Flaeche,
    /// der Ausschnitt darin, wenn der Zuschnitt offen ist
    pub ausschnitt: Flaeche,
    pub wischweg: Wischweg,
    pub doppeltippen: Doppeltippen,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Geste {
    /// Foto so weit neben der Mitte zeigen
    Halten(f32),
    /// Foto gleitet in die Mitte zurück
    Zurueck,
    Entscheiden(Entscheidung),
    ZuschnittOeffnen,
    ZuschnittSchliessen,
    VollansichtUmschalten,
    /// Ab hier zählt [`Geste::Schieben`], die Lage des Ausschnitts merken
    Greifen,
    /// Ausschnitt seit dem Greifen um so viele Punkte verschoben
    Schieben([f32; 2]),
    ZoomAuf(f32),
    ZoomMal(f32),
    /// Vorschauleiste, gleiche Richtung wie [`Eingabe::Rad`]
    LeisteRollen(f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Achse {
    Seitlich,
    Hoch,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Danach {
    Zurueck,
    Entsperren,
}

#[derive(Clone, Debug)]
struct Zug {
    start: [f32; 2],
    beginn: f64,
    um: [f32; 2],
    /// Mitte, um die eine gezogene Ecke vergrößert
    ecke: Option<[f32; 2]>,
    zoom: f32,
    /// dieser Zug hat den Zuschnitt erst geöffnet
    geoeffnet: bool,
    /// gegriffen, aber noch nicht bewegt
    greift: bool,
}

/// Tempo eines Schwungs in Punkten je 16 ms.
#[derive(Clone, Copy, Debug, Default)]
struct Nachlauf {
    zeit: f64,
    abstand: f64,
    /// Weg zur Zeit `zeit`, ein Bild der Oberfläche kann mehrere Meldungen enthalten
    weg: f32,
    /// Tempo bis dahin. Geglättet, weil Meldungen auch mal ein Bild zu spät ankommen.
    bisher: f32,
    spitze: f32,
    tief: f32,
}

impl Nachlauf {
    fn neu(weg: f32, ms: f64) -> Self {
        Self {
            zeit: ms,
            abstand: 16.0,
            weg,
            bisher: weg,
            spitze: 0.0,
            tief: 0.0,
        }
    }

    fn tempo(&self) -> f32 {
        (self.bisher + self.weg * (16.0 / self.abstand.max(8.0)) as f32) / 2.0
    }

    /// Nimmt eine Meldung auf. `true`, wenn die Finger neu angesetzt haben.
    fn weiter(&mut self, weg: f32, ms: f64) -> bool {
        if ms > self.zeit {
            let tempo = self.tempo();
            self.bisher = tempo;
            if tempo >= self.spitze {
                (self.spitze, self.tief) = (tempo, tempo);
            } else {
                self.tief = self.tief.min(tempo);
            }
            self.abstand = ms - self.zeit;
            self.zeit = ms;
            self.weg = 0.0;
        }
        self.weg += weg;
        self.tief <= self.spitze * ABGEKLUNGEN && self.tempo() > self.tief * ZUNAHME + RUCK
    }
}

#[derive(Clone, Debug, Default)]
pub struct Gesten {
    finger: BTreeMap<u64, [f32; 2]>,
    zug: Option<Zug>,
    /// Abstand zweier Finger zu Beginn und der Zoom dabei
    spreizen: Option<(f32, f32)>,
    getippt: Option<f64>,

    bereich: Option<(Bereich, f64)>,
    achse: Option<(Achse, f64)>,
    weg: f32,
    /// nach einer Entscheidung: der Nachlauf des Touchpads zählt nicht
    gesperrt: bool,
    nachlauf: Nachlauf,
    richtung: f32,
    danach: Option<(Danach, f64)>,
}

fn faktor(weg: Wischweg) -> f32 {
    match weg {
        Wischweg::Leicht => 0.6,
        Wischweg::Normal => 1.0,
        Wischweg::Fest => 1.5,
    }
}

fn nach(weg: f32) -> Geste {
    Geste::Entscheiden(if weg > 0.0 {
        Entscheidung::Ja
    } else {
        Entscheidung::Nein
    })
}

impl Gesten {
    /// Verarbeitet ein Ereignis zur Zeit `ms`.
    pub fn eingabe(&mut self, eingabe: Eingabe, ms: f64, u: &Umfeld) -> Vec<Geste> {
        let mut aus = Vec::new();
        self.ablaufen(ms, &mut aus);
        match eingabe {
            Eingabe::Ab { finger, ort, ecke } => self.ab(finger, ort, ecke, ms, u, &mut aus),
            Eingabe::Bewegt { finger, ort } => self.bewegt(finger, ort, u, &mut aus),
            Eingabe::Auf { finger } => self.auf(finger, ms, u, &mut aus),
            Eingabe::Abgebrochen { finger } => {
                if self.finger.remove(&finger).is_some() && self.finger.is_empty() {
                    self.zug = None;
                    self.spreizen = None;
                    if !u.zuschnitt_offen {
                        aus.push(Geste::Zurueck);
                    }
                }
            }
            Eingabe::Rad { um, strg, bereich } => self.rad(um, strg, bereich, ms, u, &mut aus),
            Eingabe::Zeit => {}
        }
        aus
    }

    /// Wann spätestens wieder [`Eingabe::Zeit`] kommen muss. `None`: nichts läuft.
    pub fn wecken(&self) -> Option<f64> {
        self.danach.map(|(_, wann)| wann)
    }

    /// Vergisst alles Laufende, etwa beim Wechsel der Ansicht.
    pub fn verwerfen(&mut self) {
        *self = Self::default();
    }

    fn ablaufen(&mut self, ms: f64, aus: &mut Vec<Geste>) {
        self.bereich.take_if(|(_, bis)| ms >= *bis);
        self.achse.take_if(|(_, bis)| ms >= *bis);
        match self.danach.take_if(|(_, wann)| ms >= *wann) {
            Some((Danach::Zurueck, _)) => {
                self.weg = 0.0;
                aus.push(Geste::Zurueck);
            }
            Some((Danach::Entsperren, _)) => {
                self.weg = 0.0;
                self.gesperrt = false;
            }
            None => {}
        }
    }

    fn ab(
        &mut self,
        finger: u64,
        ort: [f32; 2],
        ecke: bool,
        ms: f64,
        u: &Umfeld,
        aus: &mut Vec<Geste>,
    ) {
        self.finger.insert(finger, ort);
        match self.finger.len() {
            1 => {}
            2 => {
                let orte: Vec<_> = self.finger.values().copied().collect();
                self.spreizen = Some((abstand(orte[0], orte[1]).max(1.0), u.zoom));
                if !u.zuschnitt_offen {
                    aus.push(Geste::Zurueck);
                    aus.push(Geste::ZuschnittOeffnen);
                }
                return;
            }
            _ => return,
        }
        let mut zug = Zug {
            start: ort,
            beginn: ms,
            um: [0.0; 2],
            ecke: ecke.then(|| mitte(u.ausschnitt)),
            zoom: u.zoom,
            geoeffnet: false,
            greift: false,
        };
        let doppelt = self.getippt.is_some_and(|t| ms - t < DOPPELT_MS);
        if doppelt && !u.zuschnitt_offen {
            self.getippt = None;
            if u.doppeltippen == Doppeltippen::Vollansicht {
                self.finger.remove(&finger);
                aus.push(Geste::VollansichtUmschalten);
                return;
            }
            let m = mitte(u.foto);
            let aussen =
                |achse: usize| (ort[achse] - m[achse]).abs() / u.foto[achse + 2].max(1.0) > 0.3;
            if aussen(0) && aussen(1) {
                zug.ecke = Some(m);
            }
            zug.geoeffnet = true;
            zug.greift = true;
            aus.push(Geste::ZuschnittOeffnen);
            aus.push(Geste::Greifen);
        } else if u.zuschnitt_offen {
            aus.push(Geste::Greifen);
        }
        self.zug = Some(zug);
    }

    fn bewegt(&mut self, finger: u64, ort: [f32; 2], u: &Umfeld, aus: &mut Vec<Geste>) {
        let Some(alt) = self.finger.get_mut(&finger) else {
            return;
        };
        *alt = ort;
        if self.finger.len() > 1 {
            if let Some((anfang, zoom)) = self.spreizen {
                let mut orte = self.finger.values();
                if let (Some(a), Some(b)) = (orte.next(), orte.next()) {
                    aus.push(Geste::ZoomAuf(
                        (zoom * abstand(*a, *b) / anfang).clamp(1.0, 8.0),
                    ));
                }
            }
            return;
        }
        let Some(zug) = &mut self.zug else {
            return;
        };
        zug.um = [ort[0] - zug.start[0], ort[1] - zug.start[1]];
        let weit = zug.um[0].hypot(zug.um[1]);
        if !u.zuschnitt_offen {
            if zug.um[0].abs() > FOLGEN {
                aus.push(Geste::Halten(zug.um[0]));
            }
            return;
        }
        if zug.greift && weit > FOLGEN {
            zug.greift = false;
            if zug.ecke.is_none() && u.zoom < GREIF_ZOOM && !u.ganz {
                aus.push(Geste::ZoomAuf(GREIF_ZOOM));
            }
        }
        if let Some(m) = zug.ecke {
            if weit > 0.0 {
                let zoom = zoom_an_ecke(zug.zoom, abstand(zug.start, m), abstand(ort, m));
                aus.push(Geste::ZoomAuf(zoom));
            }
        } else if weit > 3.0 {
            aus.push(Geste::Schieben(zug.um));
        }
    }

    fn auf(&mut self, finger: u64, ms: f64, u: &Umfeld, aus: &mut Vec<Geste>) {
        if self.finger.remove(&finger).is_none() {
            return;
        }
        if let Some(rest) = self.finger.values().next() {
            // nach dem Spreizen geht es mit dem anderen Finger ohne Sprung weiter
            if self.finger.len() == 1 {
                self.spreizen = None;
                self.zug = Some(Zug {
                    start: *rest,
                    beginn: ms,
                    um: [0.0; 2],
                    ecke: None,
                    zoom: u.zoom,
                    geoeffnet: true,
                    greift: false,
                });
                aus.push(Geste::Greifen);
            }
            return;
        }
        self.spreizen = None;
        let Some(zug) = self.zug.take() else {
            return;
        };
        let getippt = zug.um[0].hypot(zug.um[1]) < TIPPEN;
        if u.zuschnitt_offen {
            if getippt && !zug.geoeffnet {
                if self.getippt.take().is_some_and(|t| ms - t < DOPPELT_MS) {
                    aus.push(Geste::ZuschnittSchliessen);
                } else {
                    self.getippt = Some(ms);
                }
            }
            return;
        }
        let dx = zug.um[0];
        if getippt {
            self.getippt = Some(ms);
            aus.push(Geste::Zurueck);
            return;
        }
        let k = faktor(u.wischweg);
        let tempo = dx.abs() / (ms - zug.beginn).max(1.0) as f32;
        if dx.abs() > ZIEHEN * k || dx.abs() > SCHWUNG * k && tempo > SCHWUNG_TEMPO {
            aus.push(nach(dx));
        } else {
            aus.push(Geste::Zurueck);
        }
    }

    fn rad(
        &mut self,
        [x, y]: [f32; 2],
        strg: bool,
        hier: Bereich,
        ms: f64,
        u: &Umfeld,
        aus: &mut Vec<Geste>,
    ) {
        if !(x.is_finite() && y.is_finite()) {
            return;
        }
        let bereich = self.bereich.map_or(hier, |(b, _)| b);
        self.bereich = Some((bereich, ms + BEREICH_MS));
        match bereich {
            Bereich::Sonst => return,
            Bereich::Vorschauleiste => {
                if !strg {
                    aus.push(Geste::LeisteRollen(if x.abs() > y.abs() { x } else { y }));
                }
                return;
            }
            Bereich::Foto => {}
        }
        if strg {
            self.achse = Some((Achse::Hoch, ms + ACHSE_MS));
            if !u.zuschnitt_offen {
                aus.push(Geste::ZuschnittOeffnen);
            }
            aus.push(Geste::ZoomMal((y.clamp(-300.0, 300.0) * SPREIZEN).exp()));
            return;
        }
        let neu = if x.abs() > y.abs() {
            Achse::Seitlich
        } else {
            Achse::Hoch
        };
        // hält der Zeiger das Foto fest, wird nur gezoomt
        let achse = if self.zug.is_some() {
            Achse::Hoch
        } else {
            self.achse.map_or(neu, |(a, _)| a)
        };
        self.achse = Some((achse, ms + ACHSE_MS));
        if achse == Achse::Hoch {
            if u.zuschnitt_offen {
                aus.push(Geste::ZoomMal((y.clamp(-60.0, 60.0) * HOCHWISCHEN).exp()));
            }
            return;
        }
        if x.abs() <= y.abs() && self.weg == 0.0 {
            return;
        }
        if self.gesperrt {
            let angesetzt = if x.signum() == self.richtung {
                self.nachlauf.weiter(x.abs(), ms)
            } else {
                x.abs() > RUCK
            };
            if !angesetzt {
                self.danach = Some((Danach::Entsperren, ms + SPERRE_MS));
                return;
            }
            self.gesperrt = false;
            self.weg = 0.0;
        }
        self.weg += x;
        aus.push(Geste::Halten(self.weg));
        if self.weg.abs() > WISCHEN * faktor(u.wischweg) {
            aus.push(nach(self.weg));
            self.richtung = x.signum();
            self.nachlauf = Nachlauf::neu(x.abs(), ms);
            self.gesperrt = true;
            self.weg = 0.0;
            self.danach = Some((Danach::Entsperren, ms + SPERRE_MS));
        } else {
            self.danach = Some((Danach::Zurueck, ms + RUHE_MS));
        }
    }
}
