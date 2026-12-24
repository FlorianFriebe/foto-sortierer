//! Umzug vom Bilderrahmen-Swiper im ganzen Programm (E45): übernehmen, weitermachen, neu starten,
//! noch einmal übernehmen. Der Vorgänger bleibt dabei Byte für Byte, wie er war.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen
#![allow(clippy::disallowed_methods)] // schreibt nur in einen Ordner, der danach verschwindet

mod programm;
#[path = "../../ablage/tests/vorgaenger/mod.rs"]
mod vorgaenger;

use std::fs;
use std::path::Path;

use eframe::egui::{Key, Vec2};
use kern::auswahl::{Auswahl, Entscheidung};
use kern::zustand::Ansicht;
use programm::{GROSS, KLEIN, Test, foto};
use vorgaenger::{abbild, anlegen};

fn start(name: &'static str, groesse: Vec2) -> Test {
    let mut t = Test::mit_fotos(name, groesse, 9, |fotos| {
        anlegen(fotos.parent().unwrap(), &|ordner, name, groesse| {
            let nr = name[4..6].parse().unwrap();
            foto(ordner, name, groesse, nr, 0.0, Some(nr));
        });
        vec![]
    });
    t.bis("Karte", |t| t.z().vorgaenger.is_some());
    t.ruhen();
    t
}

fn uebernommen(t: &mut Test) {
    t.bis("übernommen", |t| {
        t.z().vorgaenger.as_ref().is_none_or(|k| !k.laeuft)
    });
    t.ruhen();
}

fn auswahl<'a>(t: &'a Test, name: &str) -> &'a Auswahl {
    t.z().auswahlen.iter().find(|a| a.name == name).unwrap()
}

fn entschieden(a: &Auswahl) -> (usize, usize) {
    let zahl = |e| {
        a.fotos
            .values()
            .filter(|f| f.entscheidung == Some(e))
            .count()
    };
    (zahl(Entscheidung::Ja), zahl(Entscheidung::Nein))
}

fn ohne_fehler(t: &Test) {
    let hinweise = &t.p().hinweise;
    let fehler = |h: &_| format!("{h:?}").contains("Fehler");
    assert!(!hinweise.iter().any(fehler), "{hinweise:?}");
}

#[test]
fn uebernehmen_weitermachen_neu_starten_und_noch_einmal() {
    let mut t = start("e45", GROSS);
    let wurzel = t.ordner.path().to_owned();
    let vorher = abbild(&wurzel);
    let zahlen = "3 Auswahlen · 7 Fotos behalten · 4 aussortiert · 7 Bearbeitungen · 1 Ort · \
                  1 eigener Stil · 2 Vorlagen · 2 geänderte Tasten";
    assert!(t.sichtbar(zahlen), "{:?}", t.texte());
    t.schuss("karte");
    t.klick("vorgaenger:ja");
    uebernommen(&mut t);
    let namen: Vec<_> = t.z().auswahlen.iter().map(|a| a.name.clone()).collect();
    assert_eq!(namen, ["Wohnzimmer", "Sommer 2025", "Oma"]);
    let rest = t.z().einstellungen.vorgaenger.rest.clone();
    assert_eq!(rest.len(), 1, "{rest:?}");
    assert!(rest[0].starts_with("Nicht erreichbar: "));
    assert!(t.sichtbar(&rest[0]) && t.sichtbar("Noch einmal übernehmen"));
    t.schuss("uebernommen-mit-rest");

    // Weitermachen: Nur ein neuer Zielordner fehlt noch.
    t.klick("weiter:1");
    if t.z().ansicht == Ansicht::Ordner {
        t.klick("zort");
        t.klick("los");
    }
    assert_eq!(t.z().ansicht, Ansicht::Aussuchen);
    t.geladen();
    t.einfuehrung_ueberspringen();
    assert_eq!(t.aktuell(), "IMG_05", "dort wurde pausiert");
    assert_eq!(entschieden(t.a()), (4, 3));
    t.schuss("weitermachen");
    t.taste(Key::J);
    assert_eq!(entschieden(t.a()), (5, 3), "mit der Taste von früher");
    t.bis("fertige Bilder", |t| t.ziel().len() == 5);
    assert!(
        abbild(&wurzel) == vorher,
        "beim Vorgänger ist nichts anders"
    );

    // Neustart, dazwischen steckt jemand den Stick an.
    let stick = wurzel.join("Stick/Alt");
    t.neu_starten_mit(|| {
        foto(&stick, "IMG_31.jpg", (600, 400), 31, 0.0, Some(3));
        foto(&stick, "IMG_32.jpg", (600, 400), 32, 0.0, Some(3));
    });
    t.bis("Karte", |t| t.z().vorgaenger.is_some());
    t.ruhen();
    assert!(t.sichtbar(&rest[0]), "der Rest steht noch da");
    let sommer = |t: &Test| {
        let mut a = auswahl(t, "Sommer 2025").clone();
        (a.geaendert, a.dauer_ms) = (Default::default(), 0);
        a
    };
    let (da, einstellungen) = (sommer(&t), t.z().einstellungen.clone());
    assert_eq!(entschieden(&da), (5, 3));
    t.klick("vorgaenger:ja");
    uebernommen(&mut t);
    assert_eq!(t.z().auswahlen.len(), 3, "nichts ist doppelt");
    assert_eq!(sommer(&t), da);
    assert_eq!(entschieden(auswahl(&t, "Wohnzimmer")), (1, 1), "nachgeholt");
    assert!(t.z().vorgaenger.is_none(), "jetzt ist alles da");
    let e = &t.z().einstellungen;
    assert_eq!(
        (&e.stile, &e.vorlagen),
        (&einstellungen.stile, &einstellungen.vorlagen)
    );
    assert_eq!(
        (&e.tasten, &e.rahmen),
        (&einstellungen.tasten, &einstellungen.rahmen)
    );
    t.schuss("alles-da");

    t.neu_starten_mit(|| {});
    t.bis("gelesen", |t| t.sichtbar("2 von 2 entschieden"));
    assert!(t.z().vorgaenger.is_none());
    assert_eq!(t.z().auswahlen.len(), 3);
    assert_eq!(sommer(&t), da);
    assert!(
        abbild(&wurzel) == vorher,
        "beim Vorgänger ist nichts anders"
    );
    ohne_fehler(&t);
}

#[test]
fn nur_mit_der_tastatur_und_im_kleinen_fenster() {
    let mut t = start("e45-klein", KLEIN);
    t.tab("vorgaenger:weg");
    assert!(t.z().vorgaenger.is_none());
    t.schuss("ausgeblendet");
    t.taste(Key::Backspace);
    assert!(t.z().vorgaenger.is_some(), "zurückgenommen");
    t.tab("vorgaenger:ja");
    uebernommen(&mut t);
    assert_eq!(t.z().auswahlen.len(), 3);
    t.tab("vorgaenger:weg");
    assert!(t.z().vorgaenger.is_none());
    t.neu_starten_mit(|| {});
    assert!(t.z().vorgaenger.is_none(), "bleibt ausgeblendet");
    ohne_fehler(&t);
}

/// Der alte Zielordner taugt nicht als neuer: Dort liegen die Bilder und der Stand des Vorgängers.
#[test]
fn alter_zielordner_wird_abgelehnt() {
    let mut t = start("e45-ziel", GROSS);
    let wurzel = t.ordner.path().to_owned();
    let vorher = abbild(&wurzel);
    t.klick("vorgaenger:ja");
    uebernommen(&mut t);
    let alt = wurzel.join("Rahmen Oma");
    t.h.state_mut().as_mut().unwrap().ziel = alt.clone();
    t.klick("weiter:2");
    assert_eq!(t.z().ansicht, Ansicht::Ordner);
    t.klick("zort");
    t.klick("los");
    t.geladen();
    t.einfuehrung_ueberspringen();
    let satz = abgelehnt(&alt);
    t.bis("Meldung", |t| t.sichtbar(&satz));
    t.schuss("alter-zielordner");
    assert!(abbild(&wurzel) == vorher, "dort entsteht nichts");
}

fn abgelehnt(ort: &Path) -> String {
    format!(
        "In {} liegen die Bilder aus dem Bilderrahmen-Swiper. Wähl einen anderen Ordner.",
        ort.display()
    )
}

/// Wer nie einen Bilderrahmen-Swiper hatte, sieht keine Karte.
#[test]
fn ohne_vorgaenger_keine_karte() {
    let mut t = Test::mit_fotos("e45-ohne", GROSS, 0, |fotos| {
        fs::create_dir_all(fotos.parent().unwrap().join("Vorgaenger")).unwrap();
        vec![]
    });
    t.ruhen();
    assert!(t.z().vorgaenger.is_none());
    assert!(t.sichtbar("Noch keine Auswahl gemerkt. Wähle oben „Neue Auswahl“, um loszulegen."));
}
