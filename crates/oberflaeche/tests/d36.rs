//! Ähnliche Fotos vergleichen (D36, S22) in der ganzen Oberfläche, mit Maus und Tastatur.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod programm;

use egui::{Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, Rect, TouchPhase, Vec2, vec2};
use kern::{
    auswahl::{Entscheidung, FotoId},
    befehl::Befehl,
    verlauf::Schritt,
    zustand::Vergleich,
};
use oberflaeche::kennung::aufgezeichnet;
use programm::{Programm, beispiel, knopf, taste};

fn offen() -> Programm {
    let mut p = Programm::neu("aehnliche-gross");
    p.tun(Befehl::VergleichGross(None));
    p.ruhen();
    p
}

fn v(p: &Programm) -> &Vergleich {
    p.z.vergleich.as_ref().unwrap()
}

fn foto(nr: usize) -> FotoId {
    beispiel::foto(nr).id
}

fn drueck(p: &mut Programm, key: Key) {
    p.bild(16.0, taste(key, Modifiers::NONE));
    p.ruhen();
}

fn klick(p: &mut Programm, teil: &str) {
    let ort = p
        .lage(teil)
        .unwrap_or_else(|| panic!("{teil} fehlt"))
        .center();
    klick_auf(p, ort);
}

fn klick_auf(p: &mut Programm, ort: egui::Pos2) {
    p.bild(16.0, vec![Event::PointerMoved(ort)]);
    p.bild(16.0, vec![knopf(ort, true)]);
    p.bild(16.0, vec![knopf(ort, false)]);
    p.ruhen();
}

fn texte(p: &Programm) -> Vec<String> {
    let teile = aufgezeichnet(&p.ctx).into_iter();
    teile.filter_map(|m| Some(m.text?.text)).collect()
}

fn steht(p: &Programm, text: &str) -> bool {
    texte(p).iter().any(|t| t == text)
}

fn rad(ort: egui::Pos2, punkte: f32) -> Vec<Event> {
    vec![
        Event::PointerMoved(ort),
        Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, punkte),
            phase: TouchPhase::Move,
            source: MouseWheelSource::Unknown,
            modifiers: Modifiers::NONE,
        },
    ]
}

/// Mit Tab bis zu diesem Teil. `false`, wenn es im Kreis herum nicht vorkommt.
fn tab_bis(p: &mut Programm, teil: Rect) -> bool {
    (0..60).any(|_| {
        p.bild(16.0, taste(Key::Tab, Modifiers::NONE));
        p.bild(16.0, vec![]);
        let gewaehlt = p.ctx.memory(|m| m.focused());
        gewaehlt
            .and_then(|id| p.ctx.read_response(id))
            .is_some_and(|a| a.rect.center().distance(teil.center()) < 1.0)
    })
}

#[test]
fn enter_ohne_wahl_tut_nichts() {
    let mut p = offen();
    let vorher = p.auswahl().clone();
    drueck(&mut p, Key::Enter);
    assert!(p.z.vergleich.is_some() && steht(&p, "Noch keins gewählt"));
    // Der gesperrte Knopf auch nicht, und groß ebenso wenig
    klick(&mut p, "sok");
    p.tun(Befehl::VergleichGross(Some(foto(3))));
    p.ruhen();
    drueck(&mut p, Key::Enter);
    klick(&mut p, "sok");
    assert_eq!(v(&p).gross, Some(foto(3)));
    assert_eq!(p.auswahl().verlauf, vorher.verlauf);
    assert_eq!(p.auswahl().entscheidung(&foto(2)), None);
}

#[test]
fn ziffern_waehlen_und_fertig_ist_ein_schritt() {
    let mut p = offen();
    let schritte = p.auswahl().verlauf.len();
    let hier = p.aktuell();
    drueck(&mut p, Key::Num1);
    assert!(steht(&p, "Fertig: 1 Ja, 2 Nein") && steht(&p, "Ja"));
    drueck(&mut p, Key::Num3);
    drueck(&mut p, Key::Num1);
    drueck(&mut p, Key::Num2);
    assert_eq!(v(&p).gewaehlt, [foto(3), foto(4)].into());
    assert!(steht(&p, "Fertig: 2 Ja, 1 Nein"));
    drueck(&mut p, Key::Enter);
    assert!(p.z.vergleich.is_none());
    assert_eq!(p.auswahl().verlauf.len(), schritte + 1);
    assert!(matches!(p.auswahl().verlauf.last(), Some(Schritt::Gruppe(g)) if g.len() == 3));
    let was = [2, 3, 4].map(|nr| p.auswahl().entscheidung(&foto(nr)));
    let (ja, nein) = (Some(Entscheidung::Ja), Some(Entscheidung::Nein));
    assert_eq!(was, [nein, ja, ja]);
    drueck(&mut p, Key::Backspace);
    assert_eq!(
        [2, 3, 4].map(|nr| p.auswahl().entscheidung(&foto(nr))),
        [None; 3]
    );
    assert_eq!((p.auswahl().verlauf.len(), p.aktuell()), (schritte, hier));
}

#[test]
fn alles_geht_mit_der_maus() {
    let mut p = offen();
    klick(&mut p, "wahl:3");
    assert_eq!(v(&p).gewaehlt, [foto(3)].into());
    // Das erste Foto antippen, blättern, wählen, zurück
    klick(&mut p, "sbild");
    assert_eq!(v(&p).gross, Some(foto(2)));
    assert!(steht(&p, "1 von 3"));
    klick(&mut p, "sblatt:1");
    assert_eq!(v(&p).gross, Some(foto(3)));
    klick(&mut p, "szeig:4");
    assert!(steht(&p, "3 von 3") && steht(&p, "Leicht verwackelt"));
    klick(&mut p, "sblatt:1");
    assert_eq!(v(&p).gross, Some(foto(2)), "im Kreis");
    klick(&mut p, "sblatt:-1");
    assert_eq!(v(&p).gross, Some(foto(4)));
    klick(&mut p, "swahl");
    assert_eq!(v(&p).gewaehlt, [foto(3), foto(4)].into());
    assert!(steht(&p, "Behalten"));
    klick(&mut p, "szu");
    assert!(v(&p).gross.is_none() && p.lage("sgr").is_none());
    klick(&mut p, "einzeln");
    assert!(p.z.vergleich.is_none());
    assert_eq!(
        p.auswahl().entscheidung(&foto(3)),
        None,
        "nichts entschieden"
    );
}

#[test]
fn alles_geht_mit_der_tastatur() {
    let mut p = offen();
    let kachel = p.lage("sbild").unwrap();
    assert!(tab_bis(&mut p, kachel));
    drueck(&mut p, Key::Enter);
    assert_eq!(v(&p).gross, Some(foto(2)));
    // Leertaste wählt, obwohl eben noch das Foto in der Übersicht gewählt war
    drueck(&mut p, Key::Space);
    assert_eq!(v(&p).gewaehlt, [foto(2)].into());
    drueck(&mut p, Key::ArrowLeft);
    assert_eq!(v(&p).gross, Some(foto(4)));
    drueck(&mut p, Key::Num2);
    assert_eq!(v(&p).gewaehlt, [foto(2), foto(3)].into());
    // Tab bleibt in dem, was zu sehen ist
    let haus = p.lage("heim").unwrap();
    assert!(!tab_bis(&mut p, haus), "Kopfzeile liegt dahinter");
    let zurueck = p.lage("szu").unwrap();
    assert!(tab_bis(&mut p, zurueck));
    drueck(&mut p, Key::Enter);
    assert!(v(&p).gross.is_none());
    // Die Tastatur steht wieder auf dem Foto, von dem es ausging. Esc schließt eins nach dem andern
    drueck(&mut p, Key::Enter);
    assert!(v(&p).gross.is_some());
    drueck(&mut p, Key::Escape);
    assert!(v(&p).gross.is_none());
    drueck(&mut p, Key::Escape);
    assert!(p.z.vergleich.is_none());
}

/// Abnahme: Zoom 3× auf einer Stelle bleibt beim Blättern auf 1 Pixel gleich.
#[test]
fn zoom_und_stelle_bleiben_beim_blaettern() {
    let mut p = Programm::neu("aehnliche-gross");
    p.ruhen();
    let ganz = p.lage("mini").unwrap();
    let maus = ganz.min + ganz.size() * vec2(0.7, 0.3);
    let punkte = 3.0_f32.ln() / 0.004;
    for _ in 0..5 {
        p.bild(16.0, rad(maus, punkte / 5.0));
    }
    p.ruhen();
    // `mini` heißt auch der Stapel in der Kopfzeile
    let gross = |p: &Programm| {
        let teile = aufgezeichnet(&p.ctx).into_iter();
        let minis = teile.filter(|m| m.teil == "mini");
        minis
            .max_by(|a, b| a.lage.area().total_cmp(&b.lage.area()))
            .unwrap()
            .lage
    };
    let da = gross(&p);
    assert!((da.width() / 1128.0 - 3.0).abs() < 0.01, "{da}");
    let fest = da.min + da.size() * vec2(0.7, 0.3);
    println!("{fest:?} {maus:?}");
    assert!(steht(&p, "3,0×, bleibt beim Blättern"), "{:?}", texte(&p));
    let gleich = |ist: Rect| {
        let weg = (ist.min - da.min).length().max((ist.max - da.max).length());
        assert!(weg < 1.0, "{ist} statt {da}");
    };
    for key in [
        Key::ArrowRight,
        Key::ArrowRight,
        Key::ArrowRight,
        Key::ArrowLeft,
    ] {
        drueck(&mut p, key);
        gleich(gross(&p));
    }
    for teil in ["szeig:3", "sblatt:1"] {
        klick(&mut p, teil);
        gleich(gross(&p));
    }
    assert_eq!(v(&p).gross, Some(foto(4)));
    // Mitten im Überblenden auch
    p.bild(16.0, taste(Key::ArrowRight, Modifiers::NONE));
    for _ in 0..12 {
        p.bild(16.0, vec![]);
        gleich(gross(&p));
    }
    // Wieder geöffnet, ist alles zu sehen
    drueck(&mut p, Key::Escape);
    klick(&mut p, "sbild");
    assert!((gross(&p).width() - 1128.0).abs() < 1.0);
}

#[test]
fn ziehen_und_tasten_verschieben_nur_vergroessert() {
    let mut p = Programm::neu("aehnliche-gross");
    p.ruhen();
    let foto_lage = |p: &Programm| {
        let teile = aufgezeichnet(&p.ctx).into_iter();
        let minis = teile.filter(|m| m.teil == "mini");
        minis
            .max_by(|a, b| a.lage.area().total_cmp(&b.lage.area()))
            .unwrap()
            .lage
    };
    let ziehen = |p: &mut Programm, um: Vec2| {
        let von = programm::MITTE;
        p.bild(16.0, vec![Event::PointerMoved(von)]);
        p.bild(16.0, vec![knopf(von, true)]);
        for i in 1..=8 {
            let hier = von + um * (i as f32 / 8.0);
            p.bild(16.0, vec![Event::PointerMoved(hier)]);
        }
        p.bild(16.0, vec![knopf(von + um, false)]);
        p.ruhen();
    };
    let ruhig = foto_lage(&p);
    ziehen(&mut p, vec2(120.0, 40.0));
    assert_eq!(foto_lage(&p), ruhig);
    for _ in 0..6 {
        drueck(&mut p, Key::Plus);
    }
    let gross = foto_lage(&p);
    assert!((gross.width() / ruhig.width() - 1.15_f32.powi(6)).abs() < 0.01);
    ziehen(&mut p, vec2(120.0, 40.0));
    let weg = foto_lage(&p).center() - gross.center();
    assert!((weg - vec2(120.0, 40.0)).length() < 1.0, "{weg:?}");
    p.bild(16.0, taste(Key::ArrowRight, Modifiers::SHIFT));
    p.ruhen();
    let weiter = foto_lage(&p).center() - gross.center();
    assert!((weiter - vec2(60.0, 40.0)).length() < 1.0, "{weiter:?}");
    assert_eq!(
        v(&p).gross,
        Some(foto(2)),
        "Umschalt mit Pfeil blättert nicht"
    );
    for _ in 0..7 {
        drueck(&mut p, Key::Minus);
    }
    assert_eq!(foto_lage(&p), ruhig);
}

#[test]
fn halten_zeigt_nur_kurz_gross() {
    let mut p = offen();
    let ort = p.lage("sbild").unwrap().center();
    let gross = |p: &Programm| p.lage("sgr").is_some();
    // Bis 320 ms ist nichts zu sehen, danach das Foto ohne Knöpfe
    p.bild(16.0, vec![Event::PointerMoved(ort)]);
    p.bild(16.0, vec![knopf(ort, true)]);
    p.bild(300.0, vec![]);
    p.bild(8.0, vec![]);
    assert!(!gross(&p));
    p.bild(20.0, vec![]);
    p.bild(16.0, vec![]);
    p.bild(16.0, vec![]);
    assert!(gross(&p) && p.lage("szu").is_none() && v(&p).gross.is_none());
    // Tasten wirken dabei nicht
    p.bild(16.0, taste(Key::Num1, Modifiers::NONE));
    p.bild(16.0, taste(Key::Enter, Modifiers::NONE));
    assert!(gross(&p) && v(&p).gewaehlt.is_empty());
    p.bild(16.0, vec![knopf(ort, false)]);
    p.ruhen();
    assert!(!gross(&p) && v(&p).gross.is_none(), "zählt nicht als Klick");

    // Esc beendet nur das Halten, und es kommt nicht gleich wieder
    p.bild(16.0, vec![knopf(ort, true)]);
    for _ in 0..30 {
        p.bild(16.0, vec![]);
    }
    assert!(gross(&p));
    p.bild(16.0, taste(Key::Escape, Modifiers::NONE));
    p.ruhen();
    assert!(!gross(&p) && p.z.vergleich.is_some());
    p.bild(16.0, vec![knopf(ort, false)]);
    p.ruhen();
    assert!(!gross(&p) && v(&p).gross.is_none());
    // Danach geht ein Klick wieder
    klick_auf(&mut p, ort);
    assert_eq!(v(&p).gross, Some(foto(2)));
}

#[test]
fn fotos_fliegen_hin_und_zurueck() {
    let mut p = Programm::neu("aehnliche-gross");
    p.tun(Befehl::Schliessen);
    p.tun(Befehl::Schliessen);
    p.ruhen();
    assert!(p.z.vergleich.is_none() && !p.fenster.fluege.laeuft());
    for (was, befehl, dauer) in [
        ("auf", Befehl::VergleichOeffnen, 420.0),
        ("groß", Befehl::VergleichGross(Some(foto(3))), 360.0),
        ("zu", Befehl::VergleichGross(None), 320.0),
        ("einzeln", Befehl::Schliessen, 420.0),
        ("auf", Befehl::VergleichOeffnen, 420.0),
        ("gewählt", Befehl::VergleichWaehlen(foto(3)), 0.0),
        ("fertig", Befehl::VergleichFertig, 460.0),
    ] {
        p.tun(befehl);
        p.bild(16.0, vec![]);
        assert_eq!(p.fenster.fluege.laeuft(), dauer > 0.0, "{was}");
        p.bild(dauer * 0.7, vec![]);
        assert_eq!(p.fenster.fluege.laeuft(), dauer > 0.0, "{was}");
        p.bild(dauer * 0.4, vec![]);
        p.bild(16.0, vec![]);
        assert!(!p.fenster.fluege.laeuft(), "{was} dauert zu lange");
    }
}
