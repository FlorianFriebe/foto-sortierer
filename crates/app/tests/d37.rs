//! Beide Wege vom ersten Foto bis zum fertigen Ordner, mit Neustart mittendrin, und die letzte
//! Kontrolle mit echten Dateien.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod programm;

use std::collections::BTreeMap;

use eframe::egui::{Event, Key, Modifiers, PointerButton, vec2};
use image::imageops::blur;
use kern::{
    auswahl::{Ablauf, Entscheidung, Phase},
    befehl::Befehl,
    kontrolle::Grund,
    zustand::{Ansicht, Filter, Werkzeug},
};
use programm::{
    FOTO, GROSS, Test, foto, gezeigter_teil, messfoto, mit_gesicht, motiv, nah, speichern,
};

/// Beendet das Programm, öffnet es wieder und macht mit der Auswahl weiter, bei der das steht.
fn neu_starten(t: &mut Test, zeile: &str) {
    t.neu_starten_mit(|| {});
    t.bis(zeile, |t| t.sichtbar(zeile));
    t.weitermachen(zeile);
}

/// Die Pfeiltaste, sobald dieses Foto da ist
#[track_caller]
fn entscheiden(t: &mut Test, name: &str, taste: Key) {
    t.geladen();
    assert_eq!(t.aktuell(), name);
    t.taste(taste);
}

fn einfuehrung_zeigen(t: &mut Test) {
    let p = t.h.state_mut().as_mut().unwrap();
    p.befehl(Befehl::EinfuehrungZeigen(true));
    t.ruhen();
    assert!(t.sichtbar("1 von 4"), "{:?}", t.texte());
}

fn fertig(t: &mut Test, anzahl: usize) {
    t.bis("fertige Bilder", |t| {
        t.ziel().len() == anzahl && !t.p().arbeiter.gleicht_ab(&t.a().id)
    });
}

/// Welche Bilder gerade einen Hinweis haben, und warum
fn hinweise(t: &Test) -> BTreeMap<&str, &[Grund]> {
    let mit = t.z().ansehen.mit_hinweis.iter();
    mit.map(|(id, gruende)| {
        let name = t.z().foto(id).unwrap().name.as_str();
        (name, gruende.as_slice())
    })
    .collect()
}

/// Alle behaltenen Fotos sind durchsucht, danach ist noch eine Sekunde Zeit.
fn durchsucht(t: &mut Test) {
    t.bis("Gesichter gesucht", |t| {
        let (z, a) = (t.z(), t.a());
        let mut fotos = z.fotos(a).into_iter();
        fotos.all(|f| {
            a.entscheidung(&f.id) != Some(Entscheidung::Ja)
                || t.p().arbeiter.gesichter(&f.id).is_some()
        })
    });
    t.ruhen();
}

/// „In einem Durchgang“: Jedes vorbereitete Problem steht am Ende in der Kontrolle, sonst nichts.
#[test]
fn zusammen_bis_zur_letzten_kontrolle() {
    let mut t = Test::mit_fotos("d37-zusammen", GROSS, 8, |ordner| {
        speichern(ordner, "1 Gesicht ganz.jpg", &mit_gesicht(1), 1);
        speichern(ordner, "2 Gesicht halb.jpg", &mit_gesicht(2), 2);
        let scharf = motiv(2400, 1600, 3, 0.0);
        speichern(ordner, "3 Scharf.jpg", &scharf, 3);
        speichern(ordner, "4 Verwackelt.jpg", &blur(&scharf, 6.0), 3);
        foto(ordner, "5 Weg.jpg", (640, 480), 4, 0.0, None);
        speichern(ordner, "6 Klein.jpg", &motiv(640, 480, 5, 0.0), 5);
        speichern(ordner, "7 Text.jpg", &motiv(2400, 1600, 6, 0.0), 6);
        foto(ordner, "8 Ohne Datum.jpg", (2400, 1600), 7, 0.0, None);
        vec![ordner.to_owned()]
    });
    let originale = t.originale();
    t.mit_maus_starten();
    assert_eq!(t.a().ablauf, Ablauf::Zusammen);
    entscheiden(&mut t, "1 Gesicht ganz", Key::ArrowRight);

    // Von Hand so geschoben, dass das Gesicht oben nur noch halb im Bild ist
    t.geladen();
    t.klick_auf(FOTO);
    t.klick_auf(FOTO);
    t.ruhen();
    assert_eq!(t.z().werkzeug, Some(Werkzeug::Zuschnitt));
    let um = vec2(0.0, 200.0);
    t.ziehen(FOTO, um);
    t.knopf(FOTO + um, PointerButton::Primary, false);
    t.ruhen();
    entscheiden(&mut t, "2 Gesicht halb", Key::ArrowRight);
    entscheiden(&mut t, "3 Scharf", Key::ArrowRight);

    neu_starten(&mut t, "3 von 8 entschieden");
    let namen = ["4 Verwackelt", "6 Klein", "7 Text", "5 Weg", "8 Ohne Datum"];
    // Ohne Aufnahmezeit zählt die der Datei, beide liegen am Ende
    for name in &namen[..2] {
        entscheiden(&mut t, name, Key::ArrowRight);
    }
    t.geladen();
    t.klick("Text");
    t.klick("chip:notiz");
    t.h.event(Event::Paste("Ein Tag am Meer\n".repeat(24)));
    t.ruhen();
    t.taste(Key::Escape);
    t.taste(Key::Escape);
    entscheiden(&mut t, namen[2], Key::ArrowRight);
    entscheiden(&mut t, namen[3], Key::ArrowLeft);
    entscheiden(&mut t, namen[4], Key::ArrowRight);
    assert!(t.sichtbar("Alles entschieden"));
    assert!(t.sichtbar("7 Ja, 1 Nein. Deine Originale sind unverändert."));
    fertig(&mut t, 7);

    let soll: BTreeMap<&str, &[Grund]> = BTreeMap::from([
        ("2 Gesicht halb", &[Grund::GesichtAngeschnitten][..]),
        ("4 Verwackelt", &[Grund::Unscharf]),
        ("6 Klein", &[Grund::ZuKlein]),
        ("7 Text", &[Grund::TextZuLang]),
        ("8 Ohne Datum", &[Grund::KeinDatum]),
    ]);
    durchsucht(&mut t);
    assert_eq!(hinweise(&t), soll);
    t.schuss("schlussseite");

    // Nach einem Neustart ist alles wieder da
    neu_starten(&mut t, "8 von 8 entschieden");
    assert!(t.sichtbar("Alles entschieden"));
    durchsucht(&mut t);
    assert_eq!(hinweise(&t), soll);

    t.klick("kontrolle");
    assert_eq!(t.z().ansicht, Ansicht::Ansehen);
    assert_eq!(t.z().ansehen.filter, Filter::MitHinweis);
    for text in [
        "5 Bilder mit Hinweis",
        "Gesicht angeschnitten",
        "Unscharf",
        "Zu klein",
        "Text zu lang",
        "Kein Datum",
    ] {
        assert!(t.sichtbar(text), "{text}: {:?}", t.texte());
    }
    t.schuss("kontrolle");
    // Was nicht mehr dabei ist, braucht keinen Hinweis
    let mut klein = t.z().ansehen.mit_hinweis.keys();
    let klein = klein.find(|id| t.z().foto(id).unwrap().name == "6 Klein");
    let klein = klein.unwrap().clone();
    let p = t.h.state_mut().as_mut().unwrap();
    p.befehl(Befehl::BildEntfernen(klein));
    t.ruhen();
    assert!(t.sichtbar("4 Bilder mit Hinweis"), "{:?}", t.texte());
    fertig(&mut t, 6);
    assert_eq!(t.originale(), originale);
}

/// „Nacheinander“ von Anfang bis Ende, mit Neustart in beiden Durchgängen, bis in die Dateien.
/// Danach geht es mit dem nächsten Ordner weiter.
#[test]
fn nacheinander_mit_pause_bis_zum_fertigen_ordner() {
    let mut t = Test::mit_fotos("d37-nacheinander", GROSS, 5, |wurzel| {
        let (meer, berge) = (wurzel.join("Meer"), wurzel.join("Berge"));
        for tag in 1..=4 {
            messfoto(&meer, &format!("IMG_{tag}.jpg"), (2400, 1600), tag);
        }
        messfoto(&berge, "IMG_5.jpg", (2400, 1600), 5);
        vec![meer, berge]
    });
    let originale = t.originale();
    t.klick("neu");
    t.klick("pop:dazu");
    t.gelesen();
    t.klick("ordner:1");
    t.klick("plauf:nacheinander");
    // Der Zielordner fehlt noch, der Knopf führt hin
    t.klick("los");
    t.klick("zort");
    t.klick("los");
    assert_eq!(t.z().ansicht, Ansicht::Aussuchen);
    assert_eq!(t.a().ablauf, Ablauf::Nacheinander);

    t.ruhen();
    t.einfuehrung_ueberspringen();

    // Erst nur aussuchen, der Zuschnitt geht nicht von allein auf
    entscheiden(&mut t, "IMG_1", Key::ArrowRight);
    assert_eq!(t.z().werkzeug, None);
    entscheiden(&mut t, "IMG_2", Key::ArrowLeft);
    neu_starten(&mut t, "2 von 4 entschieden");
    assert_eq!(t.z().werkzeug, None);
    entscheiden(&mut t, "IMG_3", Key::ArrowRight);
    entscheiden(&mut t, "IMG_4", Key::ArrowRight);
    assert!(t.sichtbar("Aussuchen geschafft"), "{:?}", t.texte());
    t.schuss("ausgesucht");
    t.klick("phase2");

    // Das erste enger zuschneiden, dann eine Pause
    t.geladen();
    assert_eq!(t.z().werkzeug, Some(Werkzeug::Zuschnitt));
    for _ in 0..2 {
        t.rad(FOTO, vec2(0.0, 1.0), Default::default());
    }
    t.ruhen();
    let hell = t.heller_teil();
    t.schuss("zuschneiden");
    entscheiden(&mut t, "IMG_1", Key::ArrowRight);
    // Wer die Einführung noch einmal zeigt und dann schließt, sieht sie beim Start wieder. Auch im
    // zweiten Durchgang ändert sie nichts, und Esc beendet nur sie.
    einfuehrung_zeigen(&mut t);
    neu_starten(&mut t, "1 von 3 zugeschnitten");
    t.geladen();
    let im_zweiten = |t: &Test| {
        assert_eq!(t.a().phase, Phase::Zuschneiden);
        assert_eq!(t.z().werkzeug, Some(Werkzeug::Zuschnitt));
        assert_eq!(t.aktuell(), "IMG_3");
    };
    t.einfuehrung_ueberspringen();
    im_zweiten(&t);
    einfuehrung_zeigen(&mut t);
    t.taste(Key::Escape);
    assert!(!t.sichtbar("1 von 4"));
    im_zweiten(&t);

    // Nein nimmt heraus, Rückgängig holt zurück
    entscheiden(&mut t, "IMG_3", Key::ArrowLeft);
    assert_eq!(t.ja(), 2);
    t.taste(Key::Backspace);
    assert_eq!(t.ja(), 3);
    entscheiden(&mut t, "IMG_3", Key::ArrowLeft);
    entscheiden(&mut t, "IMG_4", Key::ArrowRight);
    assert!(t.sichtbar("Alles zugeschnitten"), "{:?}", t.texte());
    fertig(&mut t, 2);
    let erstes = t.ziel().into_values().next().unwrap();
    let erstes = image::load_from_memory(&erstes).unwrap().into_rgb8();
    nah(&gezeigter_teil(&erstes), &hell, 0.01);
    durchsucht(&mut t);
    assert!(hinweise(&t).is_empty(), "{:?}", hinweise(&t));

    // Der nächste Ordner beginnt wieder mit dem Aussuchen
    assert!(t.sichtbar("Weiter mit „Berge“, 1 offen"));
    t.schuss("naechster-ordner");
    t.klick("naechster");
    entscheiden(&mut t, "IMG_5", Key::ArrowRight);
    assert!(t.sichtbar("Jetzt 1 Bild zuschneiden"), "{:?}", t.texte());
    t.klick("phase2");
    entscheiden(&mut t, "IMG_5", Key::ArrowRight);
    assert!(t.sichtbar("Alles zugeschnitten"), "{:?}", t.texte());
    fertig(&mut t, 3);
    assert_eq!(t.originale(), originale);
}

/// In der Kontrolle markiert, groß mit F behoben, zurück: „Entfernen“ träfe jetzt die übrigen drei.
#[test]
fn beheben_in_der_kontrolle_nimmt_die_markierung_mit() {
    let mut t = Test::mit_fotos("d37-markiert", GROSS, 4, |o| {
        // 1800 × 1200 reicht nur ohne Vergrößern
        for nr in 1..=4 {
            let bild = motiv(1800, 1200, nr, 0.0);
            speichern(o, &format!("IMG_{nr}.jpg"), &bild, nr);
        }
        vec![o.to_owned()]
    });
    t.mit_maus_starten();
    for _ in 0..4 {
        t.geladen();
        t.taste(Key::Z);
        for _ in 0..4 {
            t.taste(Key::Plus);
        }
        t.taste(Key::Escape);
        t.taste(Key::ArrowRight);
    }
    t.bis("Hinweise", |t| hinweise(t).len() == 4);
    t.klick("kontrolle");
    let ort = t.ort("gross:0").unwrap();
    let mit_strg = Modifiers::COMMAND;
    t.h.event(Event::PointerMoved(ort));
    t.h.event(Event::ModifiersChanged(mit_strg));
    t.h.step();
    for pressed in [true, false] {
        t.h.event(Event::PointerButton {
            pos: ort,
            button: PointerButton::Primary,
            pressed,
            modifiers: mit_strg,
        });
        t.h.step();
    }
    t.h.event(Event::ModifiersChanged(Modifiers::NONE));
    t.ruhen();
    assert!(t.sichtbar("1 markiert"), "{:?}", t.texte());
    t.klick("gross:0");
    t.taste(Key::F);
    t.bis("Hinweis weg", |t| hinweise(t).len() == 3);
    t.taste(Key::Escape);
    t.ruhen();
    assert!(!t.sichtbar("1 markiert"), "{:?}", t.texte());
    assert!(t.ort("raus").is_none() && t.sichtbar("Weiter aussuchen"));
    fertig(&mut t, 4);
    assert_eq!(t.ja(), 4);

    // Auch nach einem Neustart ist nichts markiert
    t.neu_starten_mit(|| {});
    assert!(t.z().ansehen.markiert.is_empty());
}

/// Ein angeschnittenes Gesicht, in der Kontrolle groß mit F ganz gezeigt: Der Hinweis geht weg.
#[test]
fn hinweis_auf_das_gesicht_verschwindet_nach_dem_beheben() {
    let mut t = Test::mit_fotos("d37-gesicht", GROSS, 2, |ordner| {
        speichern(ordner, "1 Gesicht.jpg", &mit_gesicht(2), 1);
        speichern(ordner, "2 Ohne.jpg", &motiv(2400, 1600, 3, 0.0), 2);
        vec![ordner.to_owned()]
    });
    t.mit_maus_starten();
    // So geschoben, dass das Gesicht oben nur noch halb im Bild ist
    t.taste(Key::Z);
    let um = vec2(0.0, 200.0);
    t.ziehen(FOTO, um);
    t.knopf(FOTO + um, PointerButton::Primary, false);
    t.ruhen();
    entscheiden(&mut t, "1 Gesicht", Key::ArrowRight);
    entscheiden(&mut t, "2 Ohne", Key::ArrowRight);
    fertig(&mut t, 2);
    durchsucht(&mut t);
    let angeschnitten = [Grund::GesichtAngeschnitten];
    assert_eq!(
        hinweise(&t),
        BTreeMap::from([("1 Gesicht", &angeschnitten[..])])
    );

    t.klick("kontrolle");
    assert!(t.sichtbar("Gesicht angeschnitten"), "{:?}", t.texte());
    t.klick("gross:0");
    t.taste(Key::F);
    t.bis("Hinweis weg", |t| hinweise(t).is_empty());
    t.taste(Key::Escape);
    t.ruhen();
    assert!(t.sichtbar("Alles in Ordnung"), "{:?}", t.texte());
    assert!(!t.sichtbar("Gesicht angeschnitten"));
    fertig(&mut t, 2);
    assert_eq!(t.ja(), 2);
}
