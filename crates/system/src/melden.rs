//! Bereitet eine Problemmeldung für GitHub vor, ohne Pfade und Namen (G10).
//!
//! Im Protokoll stehen Ordner, Dateien und Auswahlen beim Namen. Aus freiem Text lassen sich Namen
//! nicht sicher heraussuchen. Darum geht es hier andersherum: Aus dem Protokoll kommt kein Wort in
//! die Meldung. Sie nennt nur, welche der Sätze aus [`SAETZE`] dort vorkamen, dazu Fehlernummern
//! von Windows und bei Abstürzen die Stelle im Quelltext.

use std::fmt::Write as _;
use std::io;

use crate::absturz::{ABSTURZ, FEHLER, TEXT};
use crate::oeffnen;

const SEITE: &str = "https://github.com/FlorianFriebe/foto-sortierer/issues/new";
/// So viele verschiedene Fehler stehen höchstens darin, die neuesten.
const HOECHSTENS: usize = 6;
const ANDERER: &str = "Anderer Fehler";

/// Woran ein Fehler zu erkennen ist, und wie er in der Meldung heißt. Es gilt der erste Treffer.
const SAETZE: [(&str, &str); 38] = [
    // Rust
    ("index out of bounds", "index out of bounds"),
    ("on a `None` value", "unwrap on None"),
    ("on an `Err` value", "unwrap on Err"),
    ("with overflow", "arithmetic overflow"),
    ("divide by zero", "divide by zero"),
    ("already borrowed", "already borrowed"),
    ("already mutably borrowed", "already mutably borrowed"),
    ("out of range for slice", "out of range for slice"),
    ("is not a char boundary", "not a char boundary"),
    ("unreachable code", "unreachable code"),
    ("assertion", "assertion failed"),
    // Zielordner und Stand
    ("ist kein Platz mehr", "Kein Platz im Zielordner"),
    (
        "darf nichts gespeichert werden",
        "Kein Schreibrecht im Zielordner",
    ),
    ("liegt ein anderer Stand", "Anderer Stand im Zielordner"),
    ("Der Zielordner ", "Zielordner nicht da"),
    ("Die Kopie von ", "Kopie des Stands nicht gesichert"),
    (
        "Der Stand lässt sich nicht sichern",
        "Stand nicht gesichert",
    ),
    (
        "Schließen angehalten",
        "Stand beim Schließen nicht gesichert",
    ),
    ("nicht mehr lesbar", "Stand nicht lesbar"),
    ("liegt als Sicherung", "Zwei verschiedene Stände"),
    ("nicht als Sicherung ablegen", "Sicherung nicht abgelegt"),
    ("ließ sich nicht ablegen", "Fertiges Bild nicht abgelegt"),
    // Ordner und Fotos
    ("Der Ordner ", "Ordner nicht da"),
    ("ließ sich nicht öffnen", "Unterordner nicht geöffnet"),
    ("ließen sich nicht öffnen", "Unterordner nicht geöffnet"),
    ("Kein Zugriff auf die Datei", "Kein Zugriff auf ein Foto"),
    ("Die Datei ist nicht mehr da", "Foto nicht mehr da"),
    ("Die Datei ist unvollständig", "Foto unvollständig"),
    ("Die Datei ist beschädigt", "Foto beschädigt"),
    ("kann das Programm nicht lesen", "Unbekanntes Fotoformat"),
    ("Arbeitsspeicher", "Foto zu groß"),
    // Rund ums Programm
    (
        "GitHub ist gerade nicht zu erreichen",
        "GitHub nicht erreichbar",
    ),
    ("Das Laden ist abgebrochen", "Update abgebrochen"),
    ("fehlt die Prüfsumme", "Update ohne Prüfsumme"),
    (
        "nicht mit der Prüfsumme überein",
        "Update mit falscher Prüfsumme",
    ),
    (
        "Neben dem Programm lässt sich nichts speichern",
        "Update nicht eingesetzt",
    ),
    ("Die Verknüpfung ", "Verknüpfung nicht angelegt"),
    ("Das ging gerade nicht", "Hintergrundarbeit nicht begonnen"),
];

/// Die ganze Meldung. `protokoll` ist das Ende von [`Protokoll`](crate::absturz::Protokoll).
pub fn bericht(version: &str, protokoll: &str) -> String {
    let mut text = format!("Version {version}, {}\n\n", system());
    // Neueste zuerst, gleiche zusammengezählt
    let mut fehler: Vec<(String, usize)> = Vec::new();
    for satz in protokoll.lines().rev().filter_map(satz) {
        match fehler.iter_mut().find(|(da, _)| *da == satz) {
            Some((_, zahl)) => *zahl += 1,
            None => fehler.push((satz, 1)),
        }
    }
    if fehler.is_empty() {
        text += "Keine Fehler aufgezeichnet.";
        return text;
    }
    text += "Letzte Fehler:";
    for (satz, zahl) in fehler.iter().take(HOECHSTENS) {
        let _ = write!(text, "\n- {satz}");
        if *zahl > 1 {
            let _ = write!(text, " ({zahl}-mal)");
        }
    }
    text
}

/// Was von einer Zeile des Protokolls in die Meldung darf. `None`: Es ist keine ganze Zeile.
fn satz(zeile: &str) -> Option<String> {
    let (kopf, text) = zeile.split_once(TEXT)?;
    let bekannt = SAETZE.iter().find(|(woran, _)| text.contains(woran));
    let satz = bekannt.map_or(ANDERER, |(_, satz)| satz);
    let mut satz = match kopf.split_once(ABSTURZ) {
        Some((_, stelle)) => match quelltext(stelle) {
            Some(stelle) => format!("Absturz in {stelle}: {satz}"),
            None => format!("Absturz: {satz}"),
        },
        None if kopf.contains(FEHLER.trim_end()) => satz.to_owned(),
        None => return None,
    };
    if let Some(nummer) = fehlernummer(text) {
        let _ = write!(satz, ", Windows-Fehler {nummer}");
    }
    Some(satz)
}

/// Die Stelle schreibt das Programm selbst, sie kommt nie aus einem Pfad des Benutzers. Trotzdem
/// gilt nur, was so aussieht wie Quelltext aus diesem Projekt, aus Rust oder aus einem Paket.
fn quelltext(stelle: &str) -> Option<&str> {
    let (datei, zeile) = stelle.rsplit_once(':')?;
    let teile: Vec<_> = datei.strip_suffix(".rs")?.split('/').collect();
    let brav = |t: &&str| {
        !t.is_empty()
            && t.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
            && !t.starts_with('.')
    };
    let paket = |name: &str| {
        name.rsplit_once('-')
            .is_some_and(|(_, fassung)| fassung.starts_with(|z: char| z.is_ascii_digit()))
    };
    let bekannt = match teile.as_slice() {
        ["crates", _, "src", _, ..] | ["library", _, _, ..] => true,
        [name, _, ..] => paket(name),
        _ => false,
    };
    let zeile_gut = (1..=6).contains(&zeile.len()) && zeile.bytes().all(|b| b.is_ascii_digit());
    let kurz = datei.len() <= 100;
    (bekannt && zeile_gut && kurz && teile.iter().all(brav)).then_some(stelle)
}

/// Rust schreibt sie ans Ende: `Zugriff verweigert (os error 5)`
fn fehlernummer(text: &str) -> Option<u32> {
    let (_, rest) = text.rsplit_once("(os error ")?;
    let nummer = rest.split_once(')')?.0;
    let nummer = nummer.parse().ok()?;
    (nummer <= 99_999).then_some(nummer)
}

/// Windows mit der genauen Nummer
#[cfg(windows)]
fn system() -> String {
    use windows::Wdk::System::SystemServices::RtlGetVersion;
    use windows::Win32::System::SystemInformation::OSVERSIONINFOW;

    let mut v = OSVERSIONINFOW {
        dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32,
        ..Default::default()
    };
    // SAFETY: Windows füllt genau diese Struktur, ihre Größe steht darin.
    if unsafe { RtlGetVersion(&mut v) }.is_err() {
        return "Windows".into();
    }
    let (gross, klein, nummer) = (v.dwMajorVersion, v.dwMinorVersion, v.dwBuildNumber);
    format!("Windows {gross}.{klein}.{nummer}")
}

#[cfg(not(windows))]
fn system() -> String {
    std::env::consts::OS.into()
}

/// Die Seite auf GitHub, auf der dieser Text schon im Formular steht. Abgesendet ist damit nichts.
pub fn adresse(bericht: &str) -> String {
    let erste = bericht.lines().next().unwrap_or_default();
    let version = erste.strip_prefix("Version ").unwrap_or(erste);
    let was = format!("\n\n\n{bericht}");
    format!(
        "{SEITE}?template=fehler.yml&version={}&was={}",
        kodiert(version),
        kodiert(&was)
    )
}

/// Öffnet die vorbereitete Meldung im Browser.
pub fn oeffnen(bericht: &str) -> io::Result<()> {
    oeffnen::seite(&adresse(bericht))
}

fn kodiert(text: &str) -> String {
    let mut aus = String::new();
    for b in text.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                aus.push(b.into());
            }
            _ => {
                let _ = write!(aus, "%{b:02X}");
            }
        }
    }
    aus
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Alles, was außer Zahlen und Stellen im Quelltext in einer Meldung stehen darf
    fn nur_erlaubtes(bericht: &str) {
        let mut zeilen = bericht.lines();
        let erste = zeilen.next().unwrap();
        assert_eq!(erste, format!("Version 1.2.3, {}", system()));
        for zeile in zeilen {
            if matches!(zeile, "" | "Letzte Fehler:" | "Keine Fehler aufgezeichnet.") {
                continue;
            }
            let mut rest = zeile.strip_prefix("- ").unwrap();
            if let Some(ohne) = rest.strip_suffix("-mal)") {
                let (vorn, zahl) = ohne.rsplit_once(" (").unwrap();
                zahl.parse::<usize>().unwrap();
                rest = vorn;
            }
            if let Some((vorn, nummer)) = rest.split_once(", Windows-Fehler ") {
                nummer.parse::<u32>().unwrap();
                rest = vorn;
            }
            if let Some(absturz) = rest.strip_prefix("Absturz in ") {
                let (stelle, satz) = absturz.split_once(": ").unwrap();
                assert!(quelltext(stelle).is_some(), "{stelle}");
                rest = satz;
            } else if let Some(satz) = rest.strip_prefix("Absturz: ") {
                rest = satz;
            }
            let satz = rest == ANDERER || SAETZE.iter().any(|(_, s)| *s == rest);
            assert!(satz, "Das darf hier nicht stehen: {zeile}");
        }
    }

    const PFADE: [&str; 12] = [
        r"C:\Users\Jörg Müller\Bilder\Omas 80. Geburtstag\IMG_0042.jpg",
        r"D:\Fotos\Urlaub: Übersee\Straße.HEIC",
        r"\\NAS-Müller\Familie\Größe 3\Baby (1).png",
        r"\\?\UNC\nas\Müller\ä.jpg",
        r"\\?\C:\Users\joerg\x.jpg",
        "/home/jörg/Bilder/Zoë.jpg",
        "C:/Users/Jörg/Bilder",
        r"%LOCALAPPDATA%\Foto-Sortierer",
        "„Hochzeit von Zoë & Jörg“",
        "Müller | Meier",
        "IMG_0042.jpg",
        r"E:\crates\kern\src\Müller.rs:12",
    ];
    /// Bruchstücke, die in keiner Meldung vorkommen dürfen
    const GEHEIM: [&str; 24] = [
        "Jörg",
        "joerg",
        "jörg",
        "Müller",
        "Meier",
        "Zoë",
        "Omas",
        "Geburtstag",
        "IMG",
        "0042",
        "Urlaub",
        "Übersee",
        "Straße",
        "HEIC",
        "NAS",
        "nas",
        "Familie",
        "Baby",
        "Hochzeit",
        "Users",
        "home",
        "\\",
        "C:",
        ".jpg",
    ];

    /// Jeder Pfad an jeder Stelle in jedem Satz, den das Programm kennt, auch im Absturztext.
    #[test]
    fn bericht_enthaelt_keine_pfade_und_namen() {
        let mut alle = String::new();
        for pfad in PFADE {
            for (woran, _) in SAETZE.iter().chain([&("", "")]) {
                for text in [
                    format!("{pfad}: {woran}"),
                    format!("{woran} {pfad} ist nicht da. (os error 2)"),
                    format!("{woran}: Err {{ path: {pfad:?}, user: \"Jörg\" }}"),
                    format!("{pfad} (os error 5) {pfad} (os error {pfad})"),
                ] {
                    for kopf in [
                        "2026-12-24 09:00:00 FEHLER ".to_owned(),
                        "2026-12-24 09:00:00 ABSTURZ crates/kern/src/zustand.rs:12".into(),
                        "2026-12-24 09:00:00 ABSTURZ ".into(),
                        // So eine Stelle schreibt das Programm nie, sie käme trotzdem nicht durch
                        format!("2026-12-24 09:00:00 ABSTURZ {pfad}:12"),
                    ] {
                        let zeile = format!("{kopf} | {text}\n");
                        let einzeln = bericht("1.2.3", &zeile);
                        nur_erlaubtes(&einzeln);
                        for geheim in GEHEIM {
                            assert!(!einzeln.contains(geheim), "{geheim} in {einzeln}");
                        }
                        alle += &zeile;
                    }
                }
            }
        }
        nur_erlaubtes(&bericht("1.2.3", &alle));
        // Angeschnitten, umgebrochen oder von Hand verändert
        for ab in (0..2000).filter(|ab| alle.is_char_boundary(*ab)) {
            let teil: String = alle[ab..].chars().take(400).collect();
            nur_erlaubtes(&bericht("1.2.3", &teil.replace('|', "\n")));
        }
    }

    #[test]
    fn bericht_sagt_trotzdem_was_los_war() {
        let protokoll = "\
            angeschnittene Zeile\n\
            1 FEHLER  | D:\\Fotos\\a.jpg: Die Datei ist beschädigt.\n\
            2 FEHLER  | D:\\Fotos\\b.jpg: Die Datei ist beschädigt.\n\
            3 FEHLER  | D:\\Fotos: Zugriff verweigert (os error 5)\n\
            4 ABSTURZ egui-0.38.0/src/ui.rs:77 | index out of bounds: the len is 3\n";
        let soll = format!(
            "Version 1.2.3, {}\n\n\
             Letzte Fehler:\n\
             - Absturz in egui-0.38.0/src/ui.rs:77: index out of bounds\n\
             - Anderer Fehler, Windows-Fehler 5\n\
             - Foto beschädigt (2-mal)",
            system()
        );
        assert_eq!(bericht("1.2.3", protokoll), soll);
        assert!(bericht("1.2.3", "").ends_with("\n\nKeine Fehler aufgezeichnet."));
    }

    /// Windows öffnet nur Adressen bis etwa 2000 Zeichen.
    #[test]
    fn adresse_enthaelt_genau_den_gezeigten_text_und_bleibt_kurz() {
        let mut protokoll = String::new();
        for (nr, (woran, _)) in SAETZE.iter().enumerate() {
            let stelle = format!("crates/{}/src/x.rs:12345{}", "a".repeat(80), nr % 10);
            protokoll += &format!("1 ABSTURZ {stelle} | {woran} (os error 99999)\n");
        }
        let text = bericht("100.100.100", &protokoll);
        assert_eq!(text.matches("\n- ").count(), HOECHSTENS);
        let adresse = adresse(&text);
        assert!(adresse.len() < 2000, "{}", adresse.len());
        assert!(adresse.is_ascii() && !adresse.contains(' '));
        let (vorn, was) = adresse.split_once("&was=").unwrap();
        let version = format!("100.100.100%2C%20{}", system().replace(' ', "%20"));
        assert_eq!(
            vorn,
            format!("{SEITE}?template=fehler.yml&version={version}")
        );
        assert_eq!(entkodiert(was).trim_start(), text);
    }

    fn entkodiert(text: &str) -> String {
        let mut aus = Vec::new();
        let mut teile = text.split('%');
        aus.extend(teile.next().unwrap().bytes());
        for teil in teile {
            aus.push(u8::from_str_radix(&teil[..2], 16).unwrap());
            aus.extend(teil[2..].bytes());
        }
        String::from_utf8(aus).unwrap()
    }
}
