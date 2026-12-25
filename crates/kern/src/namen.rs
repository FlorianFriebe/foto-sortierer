//! Dateinamen aus Bausteinen (N7).

use std::cmp::Ordering;

use crate::auswahl::{Baustein, NameEinst, Trenner};
use crate::zustand::FotoInfo;

/// Längster Name ohne Endung. Windows erlaubt 255, der Pfad davor braucht auch Platz.
pub const LAENGSTENS: usize = 120;

/// Die vier Vorlagen für den Dateinamen.
pub const VORLAGEN: [(&str, &[Baustein]); 4] = [
    (
        "Datum und Originalname",
        &[Baustein::Datum, Baustein::Originalname],
    ),
    (
        "Eigener Name und Nummer",
        &[Baustein::EigenerName, Baustein::Nummer],
    ),
    ("Nur Nummer", &[Baustein::Nummer]),
    ("Wie das Original", &[Baustein::Originalname]),
];

/// Name der Vorlage, der diese Einstellung entspricht. Sonst heißt sie „Selbst gebaut“.
pub fn vorlage(name: &NameEinst) -> Option<&'static str> {
    VORLAGEN
        .iter()
        .find(|(_, teile)| *teile == name.teile)
        .map(|(titel, _)| *titel)
}

/// Woraus der Name eines Bildes entsteht.
#[derive(Clone, Copy, Debug)]
pub struct Angaben<'a> {
    pub foto: &'a FotoInfo,
    /// Platz in der Reihenfolge, beginnt bei 0
    pub platz: u32,
    pub ordner: &'a str,
    pub ort: &'a str,
    /// Name der Auswahl, gilt ohne eigenen Namen
    pub auswahl: &'a str,
}

/// Entfernt, was Windows in Dateinamen verbietet.
pub fn bereinigt(text: &str) -> String {
    let ohne: String = text
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| !c.is_control() && !r#"\/:*?"<>|"#.contains(*c))
        .collect();
    ohne.trim().to_owned()
}

/// Dateiname ohne Endung. Leere Bausteine fallen weg, ebenso ein unbekanntes Aufnahmedatum.
pub fn dateiname(name: &NameEinst, a: Angaben) -> String {
    let trenner = match name.trenner {
        Trenner::Unterstrich => "_",
        Trenner::Bindestrich => "-",
        Trenner::Leerzeichen => " ",
    };
    let aufnahme = |muster: &str| {
        if a.foto.aufnahme_bekannt {
            a.foto.zeit.format(muster).to_string()
        } else {
            String::new()
        }
    };
    // Text und ob er gekürzt werden darf
    let mut teile: Vec<(String, bool)> = name
        .teile
        .iter()
        .map(|teil| match teil {
            Baustein::Datum => (aufnahme("%Y-%m-%d"), false),
            Baustein::Uhrzeit => (aufnahme("%H%M%S"), false),
            Baustein::Originalname => (bereinigt(&a.foto.name), true),
            Baustein::EigenerName => {
                let eigener = [&name.text, a.auswahl]
                    .into_iter()
                    .map(bereinigt)
                    .find(|t| !t.is_empty());
                (eigener.unwrap_or_else(|| "Bild".into()), true)
            }
            Baustein::Nummer => {
                let nr = name.start.saturating_add(a.platz);
                (format!("{nr:0>0$}", usize::from(name.stellen)), false)
            }
            Baustein::Ordner => (bereinigt(a.ordner), true),
            Baustein::Ort => (bereinigt(a.ort), true),
        })
        .filter(|(text, _)| !text.is_empty())
        .collect();
    if teile.is_empty() {
        teile.push((bereinigt(&a.foto.name), true));
    }

    // zu lang: immer den längsten Text kürzen, damit Datum und Nummer erhalten bleiben
    let laenge = |teile: &[(String, bool)]| {
        teile.iter().map(|(t, _)| t.chars().count()).sum::<usize>() + teile.len().saturating_sub(1)
    };
    while laenge(&teile) > LAENGSTENS {
        let gekuerzt = teile
            .iter_mut()
            .filter(|(_, kuerzbar)| *kuerzbar)
            .max_by_key(|(t, _)| t.chars().count())
            .and_then(|(text, _)| text.pop());
        if gekuerzt.is_none() {
            break;
        }
    }
    let texte: Vec<_> = teile
        .iter()
        .map(|(t, _)| t.trim_end_matches('\u{200d}').trim())
        .filter(|t| !t.is_empty())
        .collect();
    erlaubt(&texte.join(trenner))
}

/// Macht aus dem fertigen Text einen Namen, den Windows annimmt.
pub(crate) fn erlaubt(text: &str) -> String {
    let text = text.trim_end_matches(['.', ' ']).trim_start();
    if text.is_empty() {
        return "Bild".into();
    }
    // Gerätenamen gelten auch mit einer Endung dahinter
    let vorn = text.split('.').next().unwrap_or(text).trim().to_uppercase();
    let mit_ziffer = ["COM", "LPT"].iter().any(|g| {
        vorn.strip_prefix(g).is_some_and(|z| {
            z.chars().count() == 1 && z.chars().all(|c| "0123456789¹²³".contains(c))
        })
    });
    if mit_ziffer || ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&vorn.as_str()) {
        format!("_{text}")
    } else {
        text.to_owned()
    }
}

/// Hängt „ (2)“, „ (3)“ … an, bis der Name frei ist.
pub fn eindeutig(name: &str, belegt: impl Fn(&str) -> bool) -> String {
    if !belegt(name) {
        return name.to_owned();
    }
    let mut nr = 2;
    loop {
        let neu = mit_anhang(name, nr);
        if !belegt(&neu) {
            return neu;
        }
        nr += 1;
    }
}

pub(crate) fn mit_anhang(name: &str, nr: u32) -> String {
    let anhang = format!(" ({nr})");
    let platz = LAENGSTENS - anhang.len();
    let vorn: String = name.chars().take(platz).collect();
    format!("{}{anhang}", vorn.trim_end())
}

/// Ist `name` genau `gewuenscht` oder eine Fassung davon mit „ (2)“, „ (3)“ …?
pub fn ist_fassung(name: &str, gewuenscht: &str) -> bool {
    let nr = || {
        let (_, nr) = name.strip_suffix(')')?.rsplit_once(" (")?;
        nr.parse::<u32>().ok().filter(|nr| *nr >= 2)
    };
    name == gewuenscht || nr().is_some_and(|nr| mit_anhang(gewuenscht, nr) == name)
}

/// Vergleicht wie der Explorer: „Bild 2“ vor „Bild 10“, ohne Groß- und Kleinschreibung.
pub fn natuerlich(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        let (Some(&p), Some(&q)) = (x.peek(), y.peek()) else {
            return x.peek().is_some().cmp(&y.peek().is_some()).then(a.cmp(b));
        };
        if p.is_ascii_digit() && q.is_ascii_digit() {
            let zahl = |it: &mut std::iter::Peekable<std::str::Chars>| {
                let mut ziffern = String::new();
                while let Some(z) = it.next_if(char::is_ascii_digit) {
                    ziffern.push(z);
                }
                ziffern.trim_start_matches('0').to_owned()
            };
            let (m, n) = (zahl(&mut x), zahl(&mut y));
            match m.len().cmp(&n.len()).then_with(|| m.cmp(&n)) {
                Ordering::Equal => {}
                ungleich => return ungleich,
            }
        } else {
            match p.to_lowercase().cmp(q.to_lowercase()) {
                Ordering::Equal => {
                    x.next();
                    y.next();
                }
                ungleich => return ungleich,
            }
        }
    }
}
