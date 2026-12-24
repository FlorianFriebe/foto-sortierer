//! Haltepunkt H2: das ganze Programm vom ersten Start bis zu den fertigen Bildern, mit den
//! Vorgaben eines neuen PCs. Nur die beiden Dialoge von Windows beantwortet der Test selbst.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen
#![allow(clippy::disallowed_methods)] // schreibt nur in einen Ordner, der danach verschwindet

mod programm;

use std::fs;

use eframe::egui::{Event, Key, Modifiers, PointerButton, vec2};
use kern::{befehl::Hinweis, zustand::Ansicht};
use programm::{FOTO, GROSS, KLEIN, Test};

/// Ohne Vorwissen vom ersten Start bis in den Ordner mit den fertigen Bildern.
#[test]
fn mit_der_maus_vom_ersten_start_bis_zu_den_fertigen_bildern() {
    let mut t = Test::neu("maus", GROSS);
    let originale = t.originale();
    t.mit_maus_starten();

    // Wischen nach rechts ist ein Ja, auch beim allerersten Start.
    t.ziehen(FOTO, vec2(260.0, 0.0));
    t.schuss("wischen-ja");
    t.knopf(FOTO + vec2(260.0, 0.0), PointerButton::Primary, false);
    assert_eq!((t.ja(), t.aktuell()), (1, "IMG_02"));
    for _ in 0..12 {
        t.h.step();
    }
    t.schuss_jetzt("flug");
    t.ruhen();
    t.zahlen_stimmen();
    t.geladen();
    t.ziehen(FOTO, vec2(-260.0, 0.0));
    t.schuss("wischen-nein");
    t.knopf(FOTO - vec2(260.0, 0.0), PointerButton::Primary, false);
    t.ruhen();
    assert_eq!((t.ja(), t.aktuell()), (1, "IMG_03"));
    t.geladen();
    t.schuss("serie");

    while t.z().aktuell().is_some() {
        t.geladen();
        t.schuss(&format!("foto-{}", t.aktuell().to_owned()));
        t.klick("ja");
    }
    assert!(t.sichtbar("Alles entschieden"), "{:?}", t.texte());
    assert!(t.sichtbar("8 Ja, 1 Nein. Deine Originale sind unverändert."));
    t.schuss("fertig");
    t.klick("undo");
    assert_eq!((t.ja(), t.aktuell()), (7, "IMG_12"));
    t.geladen();
    t.klick("ja");
    t.zahlen_stimmen();

    t.bis("fertige Bilder", |t| t.ziel().len() == 8);
    t.klick("ziel:auf");
    assert_eq!(t.p().geoeffnet, [t.a().ablage.ort.clone()]);
    t.klick("go:ansehen");
    assert_eq!(t.z().ansicht, Ansicht::Ansehen);
    assert!(t.sichtbar("8 fertige Bilder"));
    t.schuss("ansehen");
    t.klick("zielordner");
    assert_eq!(t.p().geoeffnet.len(), 2);
    t.klick("Weiter aussuchen");
    assert_eq!(t.z().ansicht, Ansicht::Aussuchen);
    t.klick("heim");
    t.schuss("start-danach");
    assert!(t.sichtbar("9 von 9 entschieden") && t.sichtbar("8 Bilder"));
    assert_eq!(t.originale(), originale);
}

/// Derselbe Weg im kleinsten Fenster, ohne die Maus einmal anzufassen.
#[test]
fn nur_mit_der_tastatur_bis_zu_den_fertigen_bildern() {
    let mut t = Test::neu("tasten", KLEIN);
    let originale = t.originale();
    t.tab("neu");
    assert_eq!(t.z().ansicht, Ansicht::Ordner);
    t.tab("pop:dazu");
    t.gelesen();
    t.tab("los");
    t.tab("zort");
    t.schuss("ablage");
    t.tab("los");
    assert_eq!(t.z().ansicht, Ansicht::Aussuchen);
    // Die Einführung bis zum Ende, Enter führt weiter
    for schritt in 1..=4 {
        t.ruhen();
        assert!(t.sichtbar(&format!("{schritt} von 4")), "{:?}", t.texte());
        assert_eq!(t.gewaehlt().as_deref(), Some("einf:weiter"));
        t.taste(Key::Enter);
    }
    assert!(t.z().einstellungen.einfuehrung_gesehen);
    t.geladen();
    t.schuss("aussuchen");
    for i in 0..9 {
        t.geladen();
        t.taste(if i == 1 {
            Key::ArrowLeft
        } else {
            Key::ArrowRight
        });
        assert_eq!(t.a().verlauf.len(), i + 1);
    }
    assert!(t.sichtbar("8 Ja, 1 Nein. Deine Originale sind unverändert."));
    t.schuss("fertig");
    t.taste(Key::Backspace);
    assert_eq!(t.aktuell(), "IMG_12");
    t.geladen();
    t.taste(Key::ArrowRight);
    t.bis("fertige Bilder", |t| t.ziel().len() == 8);
    t.taste(Key::G);
    assert!(t.sichtbar("8 fertige Bilder"));
    t.schuss("ansehen");
    t.tab("zielordner");
    assert_eq!(t.p().geoeffnet, [t.a().ablage.ort.clone()]);
    t.tab("heim");
    assert_eq!(t.z().ansicht, Ansicht::Start);
    assert_eq!(t.originale(), originale);
}

#[test]
fn tasten_und_rad_wirken_nur_wo_man_es_erwartet() {
    let mut t = Test::neu("ort", GROSS);
    t.mit_maus_starten();
    t.klick("ja");
    t.geladen();
    let vorher = t.stand();

    let leiste = t.ort("foto:3").unwrap();
    for i in 0..30 {
        let quer = if i % 2 == 0 { 0.0 } else { -1.0 };
        t.rad(leiste, vec2(quer, -2.0), Modifiers::NONE);
    }
    t.ruhen();
    assert!(t.stand() == vorher, "Rollen über der Leiste entscheidet");

    // Hinter der offenen Ordnerliste bleibt das Foto, wie es ist.
    t.klick("pop:ordner");
    t.schuss("ordnerliste");
    for taste in [
        Key::ArrowRight,
        Key::ArrowLeft,
        Key::Backspace,
        Key::R,
        Key::E,
    ] {
        t.taste(taste);
        assert!(t.stand() == vorher, "{taste:?} wirkt hinter der Liste");
    }
    assert!(t.sichtbar("Grundeinstellung ändern"), "noch offen");
    // Im Textfeld sind Buchstaben Text.
    let ort = t.ort("Ort für „Sommer am Meer“").unwrap();
    t.klick_auf(ort + vec2(0.0, 35.0));
    t.ruhen();
    for text in ["R", "e", "g"] {
        t.h.event(Event::Text(text.into()));
        t.h.step();
    }
    t.taste(Key::ArrowLeft);
    assert_eq!(t.a().ordner[0].ort, "Reg");
    assert_eq!(t.a().verlauf, vorher.verlauf);
    t.schuss("ort-tippen");
    t.taste(Key::Escape);
    t.taste(Key::Escape);
    assert!(!t.sichtbar("Grundeinstellung ändern"));

    // Großes Bild, solange die rechte Taste gedrückt ist
    let vorher = t.stand();
    let bild = t.ort("foto:4").unwrap();
    t.h.event(Event::PointerMoved(bild));
    t.h.step();
    t.knopf(bild, PointerButton::Secondary, true);
    t.ruhen();
    t.schuss_jetzt("grossbild");
    t.taste(Key::ArrowRight);
    t.schuss_jetzt("grossbild-weiter");
    t.knopf(bild, PointerButton::Secondary, false);
    t.ruhen();
    assert!(
        t.stand() == vorher,
        "hinter dem großen Bild wird entschieden"
    );

    t.taste(Key::ArrowRight);
    assert_eq!(t.ja(), 2, "danach entscheidet der Pfeil wieder");
}

/// Knopf und Taste öffnen den Vergleich. Ihn und die Einstellungen anzusehen, ändert nichts.
#[test]
fn vergleich_und_einstellungen_ansehen_aendert_nichts() {
    let mut t = Test::neu("ansehen-ohne-wahl", GROSS);
    t.mit_maus_starten();
    for _ in 0..2 {
        t.klick("ja");
        t.geladen();
    }
    t.bis("Serie", |t| t.sichtbar("Vergleichen"));
    t.ruhen();
    let vorher = t.stand();
    // Die Meldung liegt kurz über dem Hinweis zur Serie, wie im Prototyp.
    // Solange die Maus darauf steht, bleibt sie.
    t.h.event(Event::PointerMoved(FOTO));
    t.bis("Meldung fort", |t| {
        !t.texte()
            .iter()
            .any(|x| x.ends_with("im fertigen Programm."))
    });
    t.klick("Vergleichen");
    assert!(t.z().vergleich.is_some());
    t.schuss("vergleichen");
    t.taste(Key::Escape);
    assert!(t.z().vergleich.is_none());
    t.taste(Key::S);
    assert!(t.z().vergleich.is_some(), "Taste S");
    // Im Vergleich ohne Wahl entscheiden weder Enter noch die Pfeile
    t.taste(Key::Enter);
    t.taste(Key::ArrowRight);
    t.taste(Key::Escape);
    let z = t.z();
    assert!(z.werkzeug.is_none() && z.vergleich.is_none() && !z.vollansicht);
    assert!(t.stand() == vorher, "am Foto hat sich etwas geändert");
    t.klick("einst");
    t.schuss("einstellungen");
    t.taste(Key::ArrowRight);
    assert!(t.stand() == vorher);
    t.taste(Key::Escape);
    assert!(t.z().einstellungen_offen.is_none());
}

/// Menü, Kalender und Textfelder auf der Ordnerseite: Enter gehört dem, was gerade offen ist.
#[test]
fn auf_der_ordnerseite_startet_enter_nichts_aus_versehen() {
    let mut t = Test::neu("seite", GROSS);
    t.klick("neu");
    t.klick("pop:dazu");
    t.gelesen();
    t.klick("los");
    t.klick("zort");

    let name = t.ort("gtab:auswahl").unwrap();
    t.klick_auf(name);
    t.ruhen();
    let feld = t.ort("Name der Auswahl").unwrap() + vec2(0.0, 37.0);
    t.klick_auf(feld);
    t.taste_mit(Key::A, Modifiers::COMMAND);
    t.h.event(Event::Text("Omas Rahmen".into()));
    t.taste(Key::Enter);
    assert_eq!(t.a().name, "Omas Rahmen");
    assert_eq!(t.z().ansicht, Ansicht::Ordner);

    let kachel = t.ort("Berge").unwrap();
    t.h.event(Event::PointerMoved(kachel));
    t.h.step();
    t.knopf(kachel, PointerButton::Secondary, true);
    t.knopf(kachel, PointerButton::Secondary, false);
    t.ruhen();
    t.schuss_jetzt("menue");
    assert!(t.sichtbar("Nur diesen Ordner starten"));
    t.taste(Key::Enter);
    assert_eq!(t.z().ansicht, Ansicht::Ordner, "hinter dem Menü gestartet");
    t.taste(Key::Escape);

    t.klick("Eigener");
    t.schuss("eigener");
    t.klick("zvon:kalender");
    t.schuss_jetzt("kalender");
    t.taste(Key::Enter);
    assert_eq!(
        t.z().ansicht,
        Ansicht::Ordner,
        "hinter dem Kalender gestartet"
    );
    t.taste(Key::Escape);

    // Kacheln, Zeitraum und Summe nennen dieselbe Zahl, und mit ihr geht es los.
    let zahl = t.z().fotos(t.a()).len();
    assert!(
        t.sichtbar(&format!("{zahl} von 9 Fotos")),
        "{:?}",
        t.texte()
    );
    assert!(t.sichtbar(&format!("2 Ordner, {zahl} Fotos im Zeitraum")));
    t.klick("los");
    assert_eq!(t.z().ansicht, Ansicht::Aussuchen);
    t.einfuehrung_ueberspringen();
    t.schuss("nur-zeitraum");
    assert_eq!(t.z().zahlen(t.a()).gesamt, zahl);

    // Auch später liegt im Zielordner genau das, was der Zähler zeigt.
    for _ in 0..zahl {
        t.geladen();
        t.klick("ja");
    }
    t.bis("beide Bilder", |t| t.ziel().len() == zahl);
    t.klick("go:ordner");
    t.klick("Monat");
    let enger = t.ja();
    assert!(enger < zahl, "{enger}");
    t.bis("nur dieser Monat", |t| t.ziel().len() == enger);
    t.klick("Alle");
    assert_eq!(t.ja(), zahl);
    t.bis("alle wieder da", |t| t.ziel().len() == zahl);
}

/// Aufhören, Programm zu, später weiter. Beim dritten Mal fehlt ein Ordner, etwa der USB-Stick.
#[test]
fn nach_einem_neustart_geht_es_dort_weiter_wo_man_war() {
    let mut t = Test::neu("neu", GROSS);
    t.mit_maus_starten();
    for _ in 0..7 {
        t.geladen();
        t.klick("ja");
    }
    let hier = t.aktuell().to_owned();
    t.klick("heim");
    let fotos = t.ordner.path().join("Fotos");
    t.neu_starten_mit(|| {});
    t.bis("Ordner gelesen", |t| t.sichtbar("7 von 9 entschieden"));
    t.weitermachen("7 von 9 entschieden");
    t.geladen();
    assert_eq!((t.ja(), t.aktuell()), (7, &*hier));
    t.klick("heim");

    t.neu_starten_mit(|| fs::rename(fotos.join("Berge"), fotos.join("fort")).unwrap());
    t.bis("Ordner fehlt", |t| t.sichtbar("Ordner nicht gefunden"));
    t.schuss("ordner-fehlt");
    let zeile = t.texte();
    let zeile = zeile.iter().find(|t| t.ends_with(" entschieden")).unwrap();
    t.weitermachen(zeile);
    t.schuss("weiter-ohne-ordner");
    // Ein Foto, das niemand sieht, lässt sich nicht entscheiden.
    let vorher = t.stand();
    t.klick("ja");
    t.taste(Key::ArrowLeft);
    assert!(t.stand() == vorher, "ungesehen entschieden");
    assert_eq!(t.p().hinweise.last(), Some(&Hinweis::FotoNichtDa));
}
