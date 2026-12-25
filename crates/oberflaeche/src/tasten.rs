//! Tasten: Belegung, zwei je Aktion, und was sie in jeder Ansicht bewirken (docs/design.md, Abschnitt 7).

use std::time::Duration;

use egui::{Context, Event, EventFilter, Id, Key, Modifiers, Popup};

use kern::{
    auswahl::TextTeil,
    befehl::Befehl,
    einstellungen::Einstellungen,
    zustand::{Ansicht, Bereich, Werkzeug, Zustand},
};

use crate::ansicht::{
    aussuchen::{karte, zuschnitt_flaeche},
    einfuehrung,
};

/// Was sich mit einer Taste auslösen lässt. Die Belegung lässt sich ändern.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Aktion {
    Ja,
    Nein,
    Rueckgaengig,
    Vollansicht,
    DrehenRechts,
    DrehenLinks,
    Lage,
    Ganz,
    Zuschnitt,
    HorizontZeichnen,
    HorizontFinden,
    Groesser,
    Kleiner,
    Hilfslinien,
    HilfslinienDrehen,
    Anpassen,
    Vorher,
    Automatisch,
    Zuruecksetzen,
    Text,
    Datum,
    Ort,
    Notiz,
    Vorschauleiste,
    Aehnliche,
    Ansehen,
    Tasten,
    Einstellungen,
    Vollbild,
    SchriftGroesser,
    SchriftKleiner,
    SchriftNormal,
}

impl Aktion {
    pub const ALLE: [Self; 32] = [
        Self::Ja,
        Self::Nein,
        Self::Rueckgaengig,
        Self::Vollansicht,
        Self::DrehenRechts,
        Self::DrehenLinks,
        Self::Lage,
        Self::Ganz,
        Self::Zuschnitt,
        Self::HorizontZeichnen,
        Self::HorizontFinden,
        Self::Groesser,
        Self::Kleiner,
        Self::Hilfslinien,
        Self::HilfslinienDrehen,
        Self::Anpassen,
        Self::Vorher,
        Self::Automatisch,
        Self::Zuruecksetzen,
        Self::Text,
        Self::Datum,
        Self::Ort,
        Self::Notiz,
        Self::Vorschauleiste,
        Self::Aehnliche,
        Self::Ansehen,
        Self::Tasten,
        Self::Einstellungen,
        Self::Vollbild,
        Self::SchriftGroesser,
        Self::SchriftKleiner,
        Self::SchriftNormal,
    ];

    /// Name in der Übersicht der Tasten.
    pub const fn name(self) -> &'static str {
        self.eintrag().1
    }

    /// Name in der Datei der Einstellungen. Darf sich nie ändern.
    pub const fn schluessel(self) -> &'static str {
        self.eintrag().0
    }

    /// Vorgabe, höchstens zwei Tasten.
    pub const fn vorgabe(self) -> &'static [Kuerzel] {
        self.eintrag().2
    }

    const fn eintrag(self) -> (&'static str, &'static str, &'static [Kuerzel]) {
        use Kuerzel as K;
        match self {
            Self::Ja => (
                "ja",
                "Ja",
                const { &[K::nur(Key::ArrowRight), K::nur(Key::D)] },
            ),
            Self::Nein => (
                "nein",
                "Nein",
                const { &[K::nur(Key::ArrowLeft), K::nur(Key::A)] },
            ),
            Self::Rueckgaengig => (
                "rueckgaengig",
                "Rückgängig",
                const { &[K::nur(Key::Backspace), K::strg(Key::Z)] },
            ),
            Self::Vollansicht => ("vollansicht", "Vollansicht", const { &[K::nur(Key::V)] }),
            Self::DrehenRechts => ("drehen", "Drehen", const { &[K::nur(Key::R)] }),
            Self::DrehenLinks => (
                "drehen-links",
                "Nach links drehen",
                const { &[K::umschalt(Key::R)] },
            ),
            Self::Lage => ("lage", "Quer oder Hochkant", const { &[K::nur(Key::H)] }),
            Self::Ganz => ("ganz", "Ganzes Foto", const { &[K::nur(Key::F)] }),
            Self::Zuschnitt => ("zuschnitt", "Zuschnitt", const { &[K::nur(Key::Z)] }),
            Self::HorizontZeichnen => {
                ("horizont", "Horizont zeichnen", const { &[K::nur(Key::X)] })
            }
            Self::HorizontFinden => (
                "horizont-finden",
                "Horizont von allein",
                const { &[K::umschalt(Key::X)] },
            ),
            Self::Groesser => (
                "zoom-groesser",
                "Vergrößern",
                const { &[K::nur(Key::Plus)] },
            ),
            Self::Kleiner => (
                "zoom-kleiner",
                "Verkleinern",
                const { &[K::nur(Key::Minus)] },
            ),
            Self::Hilfslinien => (
                "hilfslinien",
                "Hilfslinien wechseln",
                const { &[K::nur(Key::I)] },
            ),
            Self::HilfslinienDrehen => (
                "hilfslinien-drehen",
                "Hilfslinien drehen",
                const { &[K::umschalt(Key::I)] },
            ),
            Self::Anpassen => ("anpassen", "Anpassen", const { &[K::nur(Key::L)] }),
            Self::Vorher => ("vorher", "Vorher oder Nachher", const { &[K::nur(Key::O)] }),
            Self::Automatisch => (
                "automatisch",
                "Automatisch verbessern",
                const { &[K::nur(Key::E)] },
            ),
            Self::Zuruecksetzen => (
                "zuruecksetzen",
                "Zurücksetzen",
                const { &[K::nur(Key::Num0)] },
            ),
            Self::Text => ("text", "Text", const { &[K::nur(Key::T)] }),
            Self::Datum => ("datum", "Datum", const { &[K::nur(Key::Num1)] }),
            Self::Ort => ("ort", "Ort", const { &[K::nur(Key::Num2)] }),
            Self::Notiz => ("notiz", "Notiz", const { &[K::nur(Key::Num3)] }),
            Self::Vorschauleiste => (
                "vorschauleiste",
                "Vorschauleiste",
                const { &[K::nur(Key::B)] },
            ),
            Self::Aehnliche => (
                "aehnliche",
                "Ähnliche vergleichen",
                const { &[K::nur(Key::S)] },
            ),
            Self::Ansehen => ("ansehen", "Auswahl ansehen", const { &[K::nur(Key::G)] }),
            Self::Tasten => (
                "tasten",
                "Tasten zeigen",
                const { &[K::nur(Key::F1), K::nur(Key::Questionmark)] },
            ),
            Self::Einstellungen => (
                "einstellungen",
                "Einstellungen",
                const { &[K::strg(Key::Comma)] },
            ),
            Self::Vollbild => ("vollbild", "Vollbild", const { &[K::nur(Key::F11)] }),
            Self::SchriftGroesser => (
                "schrift-groesser",
                "Größere Schrift",
                const { &[K::strg(Key::Plus)] },
            ),
            Self::SchriftKleiner => (
                "schrift-kleiner",
                "Kleinere Schrift",
                const { &[K::strg(Key::Minus)] },
            ),
            Self::SchriftNormal => (
                "schrift-normal",
                "Normale Schrift",
                const { &[K::strg(Key::Num0)] },
            ),
        }
    }

    /// Tasten, die gerade gelten. Unlesbares in den Einstellungen zählt nicht, und was fest vergeben
    /// ist, bleibt es auch dort.
    pub fn tasten(self, einstellungen: &Einstellungen) -> Vec<Kuerzel> {
        if let Some(eigene) = self.eigene(einstellungen) {
            return eigene;
        }
        let mut tasten = self.vorgabe().to_vec();
        if !einstellungen.tasten.is_empty() {
            // Selbst Vergebenes löst eine Vorgabe ab
            for andere in Self::ALLE.iter().filter_map(|a| a.eigene(einstellungen)) {
                tasten.retain(|t| !andere.contains(t));
            }
        }
        tasten
    }

    /// Selbst vergebene Tasten. `None`, solange die Vorgabe gilt.
    fn eigene(self, einstellungen: &Einstellungen) -> Option<Vec<Kuerzel>> {
        let mut tasten: Vec<Kuerzel> = Vec::new();
        for name in einstellungen.tasten.get(self.schluessel())? {
            let taste = Kuerzel::lesen(name).filter(|t| !t.fest() && !tasten.contains(t));
            tasten.extend(taste);
        }
        tasten.truncate(self.plaetze());
        if self == Self::Rueckgaengig {
            tasten.push(Kuerzel::ZURUECK);
        }
        Some(tasten)
    }

    /// So viele Tasten lassen sich ändern. Strg+Z nimmt immer zurück.
    pub const fn plaetze(self) -> usize {
        match self {
            Self::Rueckgaengig => 1,
            _ => 2,
        }
    }

    /// Die Tasten, die sich ändern lassen.
    pub fn aenderbare(self, einstellungen: &Einstellungen) -> Vec<Kuerzel> {
        let mut tasten = self.tasten(einstellungen);
        tasten.retain(|t| !t.fest());
        tasten
    }

    /// Legt eine Taste auf einen Platz. War sie woanders, kommt dorthin die, die hier weicht.
    /// Was fest vergeben ist, bleibt es.
    pub fn vergeben(
        self,
        platz: usize,
        neu: Kuerzel,
        einstellungen: &mut Einstellungen,
    ) -> Option<Getauscht> {
        let mut hier = self.aenderbare(einstellungen);
        let weicht = hier.get(platz).copied();
        if neu.fest() || weicht == Some(neu) || platz >= self.plaetze() {
            return None;
        }
        if let Some(anderer) = hier.iter().position(|t| *t == neu) {
            // Beide Plätze gehören zu dieser Handlung
            if weicht.is_some() {
                hier.swap(anderer, platz);
                self.setzen(&hier, einstellungen);
            }
            return None;
        }
        match weicht {
            Some(_) => hier[platz] = neu,
            None => hier.push(neu),
        }
        let vorher: Vec<(Self, Vec<Kuerzel>)> = Self::ALLE
            .into_iter()
            .filter(|a| *a != self)
            .map(|a| (a, a.aenderbare(einstellungen)))
            .filter(|(_, tasten)| tasten.contains(&neu))
            .collect();
        self.setzen(&hier, einstellungen);
        let mut getauscht = None;
        for (aktion, mut tasten) in vorher {
            // Aus einer geänderten Datei kann sie auch doppelt kommen, getauscht wird nur einmal
            let dafuer = weicht.filter(|_| getauscht.is_none());
            match (tasten.iter().position(|t| *t == neu), dafuer) {
                (Some(i), Some(dafuer)) => tasten[i] = dafuer,
                _ => tasten.retain(|t| *t != neu),
            }
            aktion.setzen(&tasten, einstellungen);
            getauscht = getauscht.or(Some(Getauscht {
                bei: aktion,
                dafuer,
            }));
        }
        getauscht
    }

    /// Leert einen Platz.
    pub fn entfernen(self, platz: usize, einstellungen: &mut Einstellungen) {
        let mut tasten = self.aenderbare(einstellungen);
        if platz < tasten.len() {
            tasten.remove(platz);
            self.setzen(&tasten, einstellungen);
        }
    }

    fn setzen(self, tasten: &[Kuerzel], einstellungen: &mut Einstellungen) {
        let mut tasten = tasten.to_vec();
        if self == Self::Rueckgaengig {
            tasten.push(Kuerzel::ZURUECK);
        }
        let schluessel = self.schluessel().to_owned();
        if tasten == self.vorgabe() {
            einstellungen.tasten.remove(&schluessel);
        } else {
            let namen = tasten.into_iter().map(Kuerzel::text).collect();
            einstellungen.tasten.insert(schluessel, namen);
        }
    }

    /// Die erste Taste ausgeschrieben, für einen Satz.
    pub fn im_satz(self, einstellungen: &Einstellungen) -> Option<String> {
        let taste = self.tasten(einstellungen).into_iter().next()?;
        Some(taste.text())
    }

    /// Die erste Taste, kurz genug für einen Knopf.
    pub fn hinweis(self, einstellungen: &Einstellungen) -> Option<String> {
        let taste = self.tasten(einstellungen).into_iter().next()?;
        Some(if taste == Kuerzel::nur(Key::Backspace) {
            RUECKTASTE.to_owned()
        } else {
            taste.text()
        })
    }

    /// Welche Handlung eine Taste auslöst.
    pub fn zu(kuerzel: Kuerzel, einstellungen: &Einstellungen) -> Option<Self> {
        let hat = |a: &Self| a.tasten(einstellungen).contains(&kuerzel);
        Self::ALLE.into_iter().find(hat)
    }

    /// Ob die gehaltene Taste weiter wirkt. Was hin und her schaltet, soll nicht flackern.
    const fn wiederholt(self) -> bool {
        matches!(
            self,
            Self::Ja
                | Self::Nein
                | Self::Rueckgaengig
                | Self::Groesser
                | Self::Kleiner
                | Self::SchriftGroesser
                | Self::SchriftKleiner
        )
    }
}

/// Bei wem eine neu vergebene Taste vorher war.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Getauscht {
    pub bei: Aktion,
    /// Diese Taste kam dort an ihre Stelle.
    pub dafuer: Option<Kuerzel>,
}

/// Die Rücktaste auf Knöpfen
const RUECKTASTE: &str = "⌫";

/// Eine Taste mit Umschalt oder Strg.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Kuerzel {
    pub taste: Key,
    pub umschalt: bool,
    pub strg: bool,
}

/// Deutsche Namen. Buchstaben, Ziffern und F-Tasten heißen wie in egui.
const NAMEN: [(Key, &str); 33] = [
    (Key::ArrowRight, "→"),
    (Key::ArrowLeft, "←"),
    (Key::ArrowUp, "↑"),
    (Key::ArrowDown, "↓"),
    (Key::Backspace, "Rücktaste"),
    (Key::Enter, "Enter"),
    (Key::Escape, "Esc"),
    (Key::Space, "Leertaste"),
    (Key::Tab, "Tab"),
    (Key::Delete, "Entf"),
    (Key::Insert, "Einfg"),
    (Key::Home, "Pos1"),
    (Key::End, "Ende"),
    (Key::PageUp, "Bild auf"),
    (Key::PageDown, "Bild ab"),
    (Key::Plus, "+"),
    (Key::Minus, "−"),
    (Key::Questionmark, "?"),
    (Key::Exclamationmark, "!"),
    (Key::Comma, "Komma"),
    (Key::Period, "Punkt"),
    (Key::Colon, ":"),
    (Key::Semicolon, ";"),
    (Key::Slash, "/"),
    (Key::Equals, "="),
    (Key::Backslash, "\\"),
    (Key::Pipe, "|"),
    (Key::OpenBracket, "["),
    (Key::CloseBracket, "]"),
    (Key::OpenCurlyBracket, "{"),
    (Key::CloseCurlyBracket, "}"),
    (Key::Backtick, "`"),
    (Key::Quote, "'"),
];

impl Kuerzel {
    /// Nimmt immer zurück, auch wenn dafür eine andere Taste vergeben ist.
    const ZURUECK: Self = Self::strg(Key::Z);

    pub const fn nur(taste: Key) -> Self {
        Self {
            taste,
            umschalt: false,
            strg: false,
        }
    }

    const fn umschalt(taste: Key) -> Self {
        Self {
            umschalt: true,
            ..Self::nur(taste)
        }
    }

    const fn strg(taste: Key) -> Self {
        Self {
            strg: true,
            ..Self::nur(taste)
        }
    }

    /// `None` mit Alt: AltGr schreibt Zeichen, und Alt gehört Windows.
    pub fn gedrueckt(taste: Key, m: Modifiers) -> Option<Self> {
        // Je nach Tastatur braucht „?“ oder „+“ die Umschalttaste, das ändert nichts an der Taste
        let zeichen = matches!(
            taste,
            Key::Plus
                | Key::Minus
                | Key::Questionmark
                | Key::Exclamationmark
                | Key::Comma
                | Key::Period
                | Key::Colon
                | Key::Semicolon
                | Key::Slash
                | Key::Equals
                | Key::Backslash
                | Key::Pipe
                | Key::OpenBracket
                | Key::CloseBracket
                | Key::OpenCurlyBracket
                | Key::CloseCurlyBracket
                | Key::Backtick
                | Key::Quote
        );
        (!m.alt).then_some(Self {
            taste,
            umschalt: m.shift && !zeichen,
            strg: m.command || m.ctrl,
        })
    }

    /// Zum Beispiel „Strg+Z“, so steht es auch in der Datei der Einstellungen.
    pub fn text(self) -> String {
        let name = NAMEN.iter().find(|(taste, _)| *taste == self.taste);
        let name = name.map_or(self.taste.name(), |(_, name)| name);
        let strg = if self.strg { "Strg+" } else { "" };
        let umschalt = if self.umschalt { "Umschalt+" } else { "" };
        format!("{strg}{umschalt}{name}")
    }

    /// Einzeln, wie die Tasten in der Übersicht stehen: „⇧“ und „R“.
    pub fn einzeln(self) -> Vec<String> {
        let taste = match self.taste {
            Key::Backspace => RUECKTASTE.to_owned(),
            taste => Self::nur(taste).text(),
        };
        let strg = self.strg.then(|| "Strg".to_owned());
        let umschalt = self.umschalt.then(|| "⇧".to_owned());
        strg.into_iter().chain(umschalt).chain([taste]).collect()
    }

    /// Fest vergeben: Esc, Enter, Tab und Strg+Z, dazu was in jedem Programm kopiert, einfügt oder
    /// das Menü öffnet.
    pub fn fest(self) -> bool {
        matches!(self.taste, Key::Escape | Key::Enter | Key::Tab)
            || self == Self::ZURUECK
            || self == Self::umschalt(Key::F10)
            || self.strg && matches!(self.taste, Key::C | Key::X | Key::V)
    }

    /// Ob es für die Taste einen deutschen Namen gibt. Die Lautstärke gehört zum Beispiel Windows.
    pub fn benannt(self) -> bool {
        let name = self.taste.name();
        let f_taste = name.strip_prefix('F').is_some_and(|nr| !nr.is_empty())
            && name[1..].chars().all(|z| z.is_ascii_digit());
        f_taste || name.len() == 1 || NAMEN.iter().any(|(taste, _)| *taste == self.taste)
    }

    pub fn lesen(text: &str) -> Option<Self> {
        let (strg, rest) = match text.strip_prefix("Strg+") {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let (umschalt, name) = match rest.strip_prefix("Umschalt+") {
            Some(name) => (true, name),
            None => (false, rest),
        };
        let taste = match NAMEN.iter().find(|(_, n)| *n == name) {
            Some((taste, _)) => *taste,
            None => Key::from_name(name)?,
        };
        Some(Self {
            taste,
            umschalt,
            strg,
        })
    }
}

/// Faktor je Druck auf + oder −
const ZOOM: f32 = 1.15;

/// Was eine Taste gerade bewirkt. `gehalten` heißt: Sie ist noch vom letzten Mal gedrückt.
pub fn befehl(z: &Zustand, kuerzel: Kuerzel, gehalten: bool) -> Option<Befehl> {
    if kuerzel == Kuerzel::nur(Key::Escape) {
        return (!gehalten).then_some(Befehl::Schliessen);
    }
    if let Some(befehl) = der_ansicht(z, kuerzel) {
        let weiter = matches!(
            befehl,
            Befehl::GrossBlaettern(_) | Befehl::VergleichBlaettern(_)
        );
        return (!gehalten || weiter).then_some(befehl);
    }
    let aktion = Aktion::zu(kuerzel, &z.einstellungen);
    let aktion = aktion.filter(|a| !gehalten || a.wiederholt());

    // Überall gleich
    match aktion {
        Some(Aktion::Vollbild) => return Some(Befehl::VollbildUmschalten),
        Some(Aktion::SchriftGroesser) => return Some(Befehl::Schriftgroesse(1)),
        Some(Aktion::SchriftKleiner) => return Some(Befehl::Schriftgroesse(-1)),
        Some(Aktion::SchriftNormal) => return Some(Befehl::Schriftgroesse(0)),
        Some(Aktion::Tasten) => return Some(Befehl::EinstellungenOeffnen(Bereich::Tasten)),
        // Hinter den Einstellungen geschieht nichts
        _ if z.einstellungen_offen.is_some() => return None,
        Some(Aktion::Einstellungen) => {
            return Some(Befehl::EinstellungenOeffnen(Bereich::Aussehen));
        }
        _ => {}
    }

    let enter = kuerzel == Kuerzel::nur(Key::Enter) && !gehalten;
    match z.ansicht {
        Ansicht::Start => match aktion {
            Some(Aktion::Rueckgaengig) => Some(Befehl::Rueckgaengig),
            _ => None,
        },
        Ansicht::Ordner => match aktion {
            Some(Aktion::Rueckgaengig) => Some(Befehl::Rueckgaengig),
            _ => enter.then_some(Befehl::Starten),
        },
        Ansicht::Ansehen => {
            let Some(foto) = z.ansehen.gross.clone() else {
                let alle = kuerzel == Kuerzel::strg(Key::A) && !gehalten;
                return match aktion {
                    Some(Aktion::Rueckgaengig) => Some(Befehl::Rueckgaengig),
                    _ => alle.then_some(Befehl::AlleMarkieren),
                };
            };
            if z.ansehen.diashow {
                return None;
            }
            match aktion? {
                Aktion::Zuschnitt => Some(Befehl::Nachbearbeiten(foto, Werkzeug::Zuschnitt)),
                Aktion::Anpassen => Some(Befehl::Nachbearbeiten(foto, Werkzeug::Anpassen)),
                Aktion::Text => Some(Befehl::Nachbearbeiten(foto, Werkzeug::Text)),
                aktion => drehen(aktion),
            }
        }
        Ansicht::Aussuchen => {
            if z.vergleich.is_some() {
                return enter.then_some(Befehl::VergleichFertig);
            }
            if z.aktuell().is_none() {
                return match aktion? {
                    Aktion::Rueckgaengig => Some(Befehl::Rueckgaengig),
                    Aktion::Ansehen => Some(Befehl::AnsichtOeffnen(Ansicht::Ansehen)),
                    _ => None,
                };
            }
            if enter && z.werkzeug.is_some() {
                return Some(Befehl::WerkzeugSchliessen);
            }
            beim_aussuchen(z, aktion?)
        }
    }
}

/// Pfeile und Leertaste groß, in der Diashow und beim Vergleichen, dort auch die Ziffern. Sie sind
/// fest, eigene Tasten gehen dort nicht vor.
fn der_ansicht(z: &Zustand, kuerzel: Kuerzel) -> Option<Befehl> {
    let taste = kuerzel.taste;
    if z.einstellungen_offen.is_some() || kuerzel != Kuerzel::nur(taste) {
        return None;
    }
    let schritt = match taste {
        Key::ArrowRight => Some(1),
        Key::ArrowLeft => Some(-1),
        _ => None,
    };
    let leertaste = taste == Key::Space;
    if z.ansicht == Ansicht::Ansehen && z.ansehen.gross.is_some() {
        let anhalten_oder_starten = if z.ansehen.diashow {
            Befehl::DiashowAnhalten(!z.ansehen.angehalten)
        } else {
            Befehl::Diashow(true)
        };
        let blaettern = schritt.map(Befehl::GrossBlaettern);
        return blaettern.or(leertaste.then_some(anhalten_oder_starten));
    }
    let v = z.vergleich.as_ref()?;
    let nummer = taste.name().parse::<usize>().ok();
    if let Some(foto) = nummer.and_then(|n| v.fotos.get(n.checked_sub(1)?)) {
        return Some(Befehl::VergleichWaehlen(foto.clone()));
    }
    let gross = v.gross.as_ref()?;
    let blaettern = schritt.map(Befehl::VergleichBlaettern);
    blaettern.or_else(|| leertaste.then(|| Befehl::VergleichWaehlen(gross.clone())))
}

fn drehen(aktion: Aktion) -> Option<Befehl> {
    match aktion {
        Aktion::DrehenRechts => Some(Befehl::Drehen(1)),
        Aktion::DrehenLinks => Some(Befehl::Drehen(-1)),
        Aktion::Lage => Some(Befehl::LageWechseln),
        Aktion::Ganz => Some(Befehl::GanzUmschalten),
        _ => None,
    }
}

fn beim_aussuchen(z: &Zustand, aktion: Aktion) -> Option<Befehl> {
    use kern::auswahl::Entscheidung;

    let zuschnitt = z.werkzeug == Some(Werkzeug::Zuschnitt);
    let befehl = match aktion {
        Aktion::Ja => Befehl::Entscheiden(Entscheidung::Ja),
        Aktion::Nein => Befehl::Entscheiden(Entscheidung::Nein),
        Aktion::Rueckgaengig => Befehl::Rueckgaengig,
        Aktion::Vollansicht => Befehl::Vollansicht(!z.vollansicht),
        Aktion::DrehenRechts | Aktion::DrehenLinks | Aktion::Lage | Aktion::Ganz => {
            return drehen(aktion);
        }
        Aktion::Zuschnitt => Befehl::WerkzeugUmschalten(Werkzeug::Zuschnitt),
        Aktion::HorizontZeichnen => Befehl::HorizontZeichnen(!z.horizont),
        Aktion::HorizontFinden => Befehl::HorizontFinden,
        Aktion::Groesser if zuschnitt => Befehl::ZoomMal(ZOOM),
        Aktion::Kleiner if zuschnitt => Befehl::ZoomMal(1.0 / ZOOM),
        Aktion::Hilfslinien if zuschnitt => Befehl::HilfslinieWechseln,
        Aktion::HilfslinienDrehen if zuschnitt => Befehl::HilfslinieDrehen,
        Aktion::Anpassen => Befehl::WerkzeugUmschalten(Werkzeug::Anpassen),
        Aktion::Vorher => Befehl::VorherZeigen(!z.original),
        Aktion::Automatisch => Befehl::AutomatischUmschalten,
        Aktion::Zuruecksetzen => Befehl::Zuruecksetzen,
        Aktion::Text => Befehl::WerkzeugUmschalten(Werkzeug::Text),
        Aktion::Datum => Befehl::TextTeilTippen(TextTeil::Datum),
        Aktion::Ort => Befehl::TextTeilTippen(TextTeil::Ort),
        Aktion::Notiz => Befehl::TextTeilTippen(TextTeil::Notiz),
        Aktion::Vorschauleiste => Befehl::VorschauleisteUmschalten,
        Aktion::Aehnliche => Befehl::VergleichOeffnen,
        Aktion::Ansehen => Befehl::AnsichtOeffnen(Ansicht::Ansehen),
        _ => return None,
    };
    Some(befehl)
}

/// Wirkt auch, solange etwas aufgeklappt ist: Es ändert nichts an der Auswahl.
const fn ueberall(befehl: &Befehl) -> bool {
    matches!(
        befehl,
        Befehl::VollbildUmschalten | Befehl::Schriftgroesse(_) | Befehl::EinstellungenOeffnen(_)
    )
}

/// Wohin die Tasten gingen, als das letzte Bild fertig war. Bis dahin hat egui Esc schon verarbeitet.
#[derive(Clone, Copy, Debug, Default)]
struct Empfaenger {
    textfeld: bool,
    gewaehlt: bool,
    aufgeklappt: bool,
}

/// So lange sieht ein Knopf nach seiner Taste gedrückt aus (Sekunden).
const DRUCK: f64 = 0.13;

fn zuletzt() -> Id {
    Id::unique("oberflaeche::zuletzt_gedrueckt")
}

/// Ob gerade eine Taste zu dieser Handlung gewirkt hat. Ihr Knopf zeigt es kurz.
pub(crate) fn eben(ctx: &Context, aktion: Aktion) -> bool {
    let Some((letzte, wann)) = ctx.data(|d| d.get_temp::<(Aktion, f64)>(zuletzt())) else {
        return false;
    };
    let rest = wann + DRUCK - ctx.input(|i| i.time);
    if letzte != aktion || rest <= 0.0 {
        return false;
    }
    ctx.request_repaint_after(Duration::from_secs_f64(rest));
    true
}

fn platz() -> Id {
    Id::unique("oberflaeche::empfaenger")
}

/// Vor dem Zeichnen: Pfeile sollen nicht nebenbei von Knopf zu Knopf springen.
pub(crate) fn vorbereiten(ctx: &Context) {
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    let pfeile = EventFilter {
        horizontal_arrows: true,
        vertical_arrows: true,
        ..Default::default()
    };
    ctx.memory_mut(|m| {
        if let Some(id) = m.focused() {
            m.set_focus_lock_filter(id, pfeile);
        }
    });
}

/// Nach dem Zeichnen: alles, was kein Bauteil für sich gebraucht hat.
pub(crate) fn auswerten(ctx: &Context, z: &Zustand, befehle: &mut Vec<Befehl>) {
    let vorher: Empfaenger = ctx.data(|d| d.get_temp(platz())).unwrap_or_default();
    let jetzt = Empfaenger {
        textfeld: ctx.text_edit_focused(),
        gewaehlt: ctx.memory(|m| m.focused().is_some()),
        aufgeklappt: Popup::is_any_open(ctx),
    };
    ctx.data_mut(|d| d.insert_temp(platz(), jetzt));
    if vorher.textfeld || (vorher.aufgeklappt && vorher.gewaehlt) {
        return;
    }
    let gedrueckt: Vec<(Kuerzel, bool)> = ctx.input(|i| {
        let tasten = i.events.iter().filter_map(|ereignis| match ereignis {
            Event::Key {
                key,
                pressed: true,
                repeat,
                modifiers,
                ..
            } => Some((Kuerzel::gedrueckt(*key, *modifiers)?, *repeat)),
            _ => None,
        });
        tasten.collect()
    });
    let einfuehrung = einfuehrung::offen(ctx, z);
    for (kuerzel, gehalten) in gedrueckt {
        // Enter und Leertaste drücken den gewählten Knopf, Esc schließt zuerst das Aufgeklappte
        let vergeben = match kuerzel.taste {
            Key::Enter | Key::Space => vorher.gewaehlt,
            Key::Escape => vorher.aufgeklappt,
            _ => false,
        };
        if vergeben {
            continue;
        }
        let befehl =
            zuschnitt_flaeche::schritt(ctx, z, kuerzel).or_else(|| befehl(z, kuerzel, gehalten));
        // Hinter etwas Aufgeklapptem geschieht nichts, sonst entschiede ein Pfeil das Foto dahinter
        let befehl = befehl.filter(|b| !(vorher.aufgeklappt || einfuehrung) || ueberall(b));
        if let Some(Befehl::ZoomMal(_) | Befehl::MitteSetzen(_)) = befehl {
            karte::folgen(ctx);
        }
        if let (Some(_), Some(aktion)) = (&befehl, Aktion::zu(kuerzel, &z.einstellungen)) {
            let jetzt = ctx.input(|i| i.time);
            ctx.data_mut(|d| d.insert_temp(zuletzt(), (aktion, jetzt)));
        }
        befehle.extend(befehl);
    }
}
