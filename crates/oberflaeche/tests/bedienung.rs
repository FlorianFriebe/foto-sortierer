//! Alles lässt sich mit Tastatur und Maus bedienen, und kein Text verschwindet ohne „…“.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod grafik;

use egui::{Event, Key, Modifiers, Pos2, Rect, Vec2, pos2, vec2};
use egui_kittest::{Harness, OsThreshold, SnapshotOptions, kittest::NodeT};
use oberflaeche::{
    Aussehen,
    bewegung::Takt,
    einrichten,
    kennung::{aufgezeichnet, aufzeichnen},
    teile::{
        Art, Auswahlkarte, Auswahlliste, Einheit, Eintrag, Knopf, Regler, Schalter, Teil, Textfeld,
        Umschaltung, Werkzeugknopf, Zahlenfeld,
    },
};

struct Probe {
    geklickt: Vec<&'static str>,
    filter: usize,
    an: bool,
    wert: f32,
    zahl: u32,
    name: String,
    notiz: String,
    liste: usize,
    gesperrt: bool,
}

const LISTE: [&str; 3] = ["Ohne", "Schatten", "Kasten"];

fn seite(ui: &mut egui::Ui, p: &mut Probe) {
    let grund = Aussehen::von(ui.ctx()).farben.flaeche;
    ui.painter().rect_filled(ui.clip_rect(), 0.0, grund);
    ui.set_width(260.0);
    ui.spacing_mut().item_spacing.y = 12.0;
    if p.gesperrt {
        ui.disable();
    }
    let knopf = Knopf::neu("weiter", "Weiter").art(Art::Haupt).taste("↵");
    if ui.add(knopf).clicked() {
        p.geklickt.push("weiter");
    }
    let werkzeug =
        Werkzeugknopf::neu("text", "Text", oberflaeche::symbole::Symbol::Text).taste(Some("T"));
    if ui.add(werkzeug).clicked() {
        p.geklickt.push("text");
    }
    let teile = ["Alle", "Quer", "Hochkant"].map(Teil::text);
    let wahl = Umschaltung::neu("filter", &teile, p.filter).zeige(ui);
    p.filter = wahl.unwrap_or(p.filter);
    ui.add(Schalter::neu("ziel", "Zielmenge", &mut p.an));
    let regler = Regler::neu("hell", "Helligkeit", &mut p.wert, -50.0..=50.0);
    ui.add(regler.einheit(Einheit::Ohne));
    ui.add(Zahlenfeld::neu("anzahl", "Anzahl", &mut p.zahl, 1..=20));
    ui.add(Textfeld::neu("name", "Name", &mut p.name));
    ui.add(Textfeld::mehrzeilig("notiz", "Notiz", &mut p.notiz));
    let kennungen = LISTE.map(|w| format!("grund:{w}"));
    let eintraege: [_; 3] = std::array::from_fn(|i| Eintrag {
        teil: &kennungen[i],
        text: LISTE[i],
        erklaerung: None,
    });
    let wahl = Auswahlliste::neu("grund", "Hintergrund", &eintraege, p.liste).zeige(ui);
    p.liste = wahl.unwrap_or(p.liste);
    if ui.add(Auswahlkarte::neu("karte", "Full HD")).clicked() {
        p.geklickt.push("karte");
    }
}

fn fenster<'a, Z: 'a>(
    groesse: Vec2,
    zeichnen: impl FnMut(&mut egui::Ui, &mut Z) + 'a,
    zustand: Z,
) -> Harness<'a, Z> {
    let mut fenster = Harness::builder()
        .with_size(groesse)
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| {
            let takt = Takt::neu(Default::default(), false);
            einrichten(
                ctx,
                Aussehen {
                    takt,
                    ..Default::default()
                },
            );
            aufzeichnen(ctx);
        })
        .renderer(grafik::rechner())
        .build_ui_state(zeichnen, zustand);
    fenster.run();
    fenster
}

fn probe() -> Harness<'static, Probe> {
    let probe = Probe {
        geklickt: Vec::new(),
        filter: 0,
        an: false,
        wert: 0.0,
        zahl: 8,
        name: "Urlaub".into(),
        notiz: String::new(),
        liste: 1,
        gesperrt: false,
    };
    fenster(vec2(400.0, 900.0), seite, probe)
}

fn lage<Z>(fenster: &Harness<'_, Z>, teil: &str) -> Rect {
    fenster
        .root()
        .children_recursive()
        .find(|k| k.accesskit_node().author_id() == Some(teil))
        .unwrap_or_else(|| panic!("kein Bauteil {teil}"))
        .rect()
}

fn gewaehlt<Z>(fenster: &Harness<'_, Z>) -> Option<String> {
    let knoten = fenster
        .root()
        .children_recursive()
        .find(|k| k.accesskit_node().is_focused())?;
    knoten.accesskit_node().author_id().map(str::to_owned)
}

fn druecken<Z>(fenster: &mut Harness<'_, Z>, taste: Key) {
    fenster.key_press(taste);
    fenster.run();
}

/// Geht mit Tab weiter, bis das Bauteil gewählt ist.
fn hin(fenster: &mut Harness<'_, Probe>, teil: &str) {
    for _ in 0..30 {
        if gewaehlt(fenster).as_deref() == Some(teil) {
            return;
        }
        druecken(fenster, Key::Tab);
    }
    panic!("{teil} ist mit Tab nicht zu erreichen");
}

fn maus<Z>(fenster: &mut Harness<'_, Z>, ort: Pos2, unten: bool) {
    fenster.event(Event::PointerMoved(ort));
    fenster.event(Event::PointerButton {
        pos: ort,
        button: egui::PointerButton::Primary,
        pressed: unten,
        modifiers: Modifiers::NONE,
    });
    fenster.step();
}

fn klick<Z>(fenster: &mut Harness<'_, Z>, ort: Pos2) {
    maus(fenster, ort, true);
    maus(fenster, ort, false);
    fenster.run();
}

#[test]
fn tab_erreicht_alles_in_der_reihenfolge_der_seite() {
    let mut f = probe();
    let mut reihe = Vec::new();
    for _ in 0..14 {
        druecken(&mut f, Key::Tab);
        reihe.push(gewaehlt(&f).unwrap());
    }
    let soll = [
        "weiter",
        "text",
        "filter:Alle",
        "filter:Quer",
        "filter:Hochkant",
        "ziel",
        "hell",
        "hell:wert",
        "anzahl:-1",
        "anzahl:wert",
        "anzahl:1",
        "name",
        "notiz",
        "grund",
    ];
    assert_eq!(reihe, soll);
    druecken(&mut f, Key::Tab);
    assert_eq!(gewaehlt(&f).as_deref(), Some("karte"));
}

#[test]
fn leertaste_und_enter_druecken() {
    for taste in [Key::Space, Key::Enter] {
        let mut f = probe();
        for teil in ["weiter", "text", "filter:Quer", "ziel", "anzahl:1", "karte"] {
            hin(&mut f, teil);
            druecken(&mut f, taste);
        }
        let p = f.state();
        assert_eq!(p.geklickt, ["weiter", "text", "karte"], "{taste:?}");
        assert_eq!((p.filter, p.an, p.zahl), (1, true, 9), "{taste:?}");
    }
}

#[test]
fn gesperrtes_nimmt_nichts_an() {
    let mut f = probe();
    f.state_mut().gesperrt = true;
    f.run();
    let ort = lage(&f, "weiter").center();
    klick(&mut f, ort);
    let ort = lage(&f, "hell").center() + vec2(40.0, 0.0);
    klick(&mut f, ort);
    druecken(&mut f, Key::Tab);
    druecken(&mut f, Key::Enter);
    assert!(f.state().geklickt.is_empty());
    assert_eq!(f.state().wert, 0.0);
}

#[test]
fn regler_mit_tasten() {
    let mut f = probe();
    hin(&mut f, "hell");
    for (taste, wert) in [
        (Key::ArrowRight, 1.0),
        (Key::ArrowUp, 2.0),
        (Key::ArrowLeft, 1.0),
        (Key::ArrowDown, 0.0),
        (Key::ArrowDown, -1.0),
        (Key::PageUp, 9.0),
        (Key::End, 50.0),
        (Key::ArrowRight, 50.0),
        (Key::Home, -50.0),
    ] {
        druecken(&mut f, taste);
        assert_eq!(f.state().wert, wert, "{taste:?}");
        assert_eq!(gewaehlt(&f).as_deref(), Some("hell"), "bleibt gewählt");
    }
}

#[test]
fn regler_ziehen_einrasten_und_doppelklick() {
    let mut f = probe();
    let bahn = lage(&f, "hell");
    let bei = |wert: f32| {
        let weg = (wert + 50.0) / 100.0;
        pos2(
            bahn.left() + 1.5 + weg * (bahn.width() - 3.0),
            bahn.center().y,
        )
    };
    maus(&mut f, bei(30.0), true);
    assert_eq!(f.state().wert, 30.0);
    for (ort, wert) in [
        (bei(-20.0), -20.0),
        (bei(1.4), 0.0),
        (bei(-1.4), 0.0),
        (bei(3.0), 3.0),
        (pos2(bahn.right() + 200.0, bahn.top() - 90.0), 50.0),
        (bei(12.0), 12.0),
    ] {
        f.hover_at(ort);
        f.step();
        assert_eq!(f.state().wert, wert);
    }
    maus(&mut f, bei(12.0), false);
    // Nach dem Ziehen stellen die Pfeiltasten genauer
    druecken(&mut f, Key::ArrowRight);
    assert_eq!(f.state().wert, 13.0);

    let mut f = probe();
    f.state_mut().wert = 25.0;
    for _ in 0..2 {
        maus(&mut f, bei(25.0), true);
        maus(&mut f, bei(25.0), false);
    }
    f.run();
    assert_eq!(f.state().wert, 0.0, "Doppelklick setzt zurück");
}

#[test]
fn werte_eintippen() {
    let mut f = probe();
    for (text, wert) in [("−12", -12.0), ("99", 50.0), ("abc", 50.0), ("7,4", 7.0)] {
        hin(&mut f, "hell:wert");
        f.event(Event::Text(text.into()));
        f.run();
        druecken(&mut f, Key::Enter);
        assert_eq!(f.state().wert, wert, "{text}");
    }
    hin(&mut f, "anzahl:wert");
    f.event(Event::Text("500".into()));
    f.run();
    assert_eq!(f.state().zahl, 8, "erst beim Verlassen");
    druecken(&mut f, Key::Tab);
    assert_eq!(f.state().zahl, 20, "höchstens 20");
    hin(&mut f, "anzahl:1");
    druecken(&mut f, Key::Space);
    assert_eq!(f.state().zahl, 20);
}

#[test]
fn text_tippen_und_enter() {
    let mut f = probe();
    hin(&mut f, "name");
    f.event(Event::Text(" 2026".into()));
    f.run();
    assert_eq!(f.state().name, "Urlaub 2026");
    hin(&mut f, "notiz");
    f.event(Event::Text("Erste".into()));
    druecken(&mut f, Key::Enter);
    f.event(Event::Text("Zweite".into()));
    f.run();
    assert_eq!(f.state().notiz, "Erste\nZweite");
}

#[test]
fn auswahlliste_mit_tasten() {
    let mut f = probe();
    hin(&mut f, "grund");
    druecken(&mut f, Key::Enter);
    assert_eq!(gewaehlt(&f).as_deref(), Some("grund:Schatten"));
    druecken(&mut f, Key::ArrowDown);
    assert_eq!(gewaehlt(&f).as_deref(), Some("grund:Kasten"));
    druecken(&mut f, Key::ArrowDown);
    assert_eq!(gewaehlt(&f).as_deref(), Some("grund:Kasten"), "Ende");
    druecken(&mut f, Key::Enter);
    assert_eq!(f.state().liste, 2);
    assert_eq!(gewaehlt(&f).as_deref(), Some("grund"), "zurück am Knopf");
    let offen = |f: &Harness<'_, Probe>| aufgezeichnet(&f.ctx).iter().any(|m| m.teil == "pop");
    assert!(!offen(&f), "zu");

    druecken(&mut f, Key::Space);
    assert!(offen(&f));
    druecken(&mut f, Key::Escape);
    assert!(!offen(&f));
    assert_eq!(f.state().liste, 2);
}

#[test]
fn offene_auswahlliste_als_bild() {
    let mut f = probe();
    hin(&mut f, "grund");
    druecken(&mut f, Key::Enter);
    // Der Software-Zeichner von Windows setzt einzelne Randpunkte anders als der von Linux
    let randpunkte = OsThreshold::new(0).windows(12);
    let genau = SnapshotOptions::new().max_failed_pixels(randpunkte);
    f.snapshot_options("liste-offen", &genau);
}

#[test]
fn auswahlliste_mit_der_maus() {
    let mut f = probe();
    let knopf = lage(&f, "grund").center();
    klick(&mut f, knopf);
    let eintrag = lage(&f, "grund:Ohne").center();
    klick(&mut f, eintrag);
    assert_eq!(f.state().liste, 0);
    let offen = |f: &Harness<'_, Probe>| aufgezeichnet(&f.ctx).iter().any(|m| m.teil == "pop");
    assert!(!offen(&f));
    // Zweiter Klick auf den Knopf und ein Klick daneben schließen
    klick(&mut f, knopf);
    assert!(offen(&f));
    klick(&mut f, knopf);
    assert!(!offen(&f), "zweiter Klick");
    klick(&mut f, knopf);
    klick(&mut f, pos2(390.0, 5.0));
    assert!(!offen(&f), "Klick daneben");
}

/// Mit eingeschalteter Bewegung wächst die Liste auf ihre Größe und ist nach dem Schließen weg.
#[test]
fn auswahlliste_oeffnet_sich_mit_bewegung() {
    let mut f = probe();
    Aussehen::default().setzen(&f.ctx);
    f.run_steps(60);
    let breite = |f: &Harness<'_, Probe>| {
        let alle = aufgezeichnet(&f.ctx);
        let feld = alle.iter().find(|m| m.teil == "pop");
        feld.map(|m| m.lage.width())
    };
    let knopf = lage(&f, "grund").center();
    maus(&mut f, knopf, true);
    maus(&mut f, knopf, false);
    f.run_steps(3);
    let anfangs = breite(&f).unwrap();
    assert!(anfangs < 200.0, "wächst erst noch: {anfangs}");
    f.run_steps(60);
    assert_eq!(breite(&f), Some(210.0));
    f.key_press(Key::Escape);
    f.run_steps(2);
    assert!(breite(&f).is_some(), "schließt mit Bewegung");
    f.run_steps(60);
    assert_eq!(breite(&f), None);
}

const LANG: &str = "Ein sehr langer Name, der in keine schmale Spalte passt";

/// Jedes Bauteil in einer Breite, in die sein Text nicht passt.
fn eng(ui: &mut egui::Ui, welches: &mut usize) {
    ui.set_width(120.0);
    match *welches {
        0 => drop(ui.add(Knopf::neu("eng", LANG))),
        1 => drop(ui.add(Knopf::neu("eng", LANG).art(Art::Haken).breite(110.0))),
        2 => _ = Umschaltung::neu("eng", &[Teil::text(LANG).wert("a")], 0).zeige(ui),
        3 => drop(ui.add(Schalter::neu("eng", LANG, &mut false))),
        4 => drop(ui.add(Regler::neu("eng", LANG, &mut 0.0, 0.0..=1.0))),
        5 => drop(ui.add(Textfeld::neu("eng", "Name", &mut LANG.to_owned()))),
        6 => drop(ui.add(Auswahlkarte::neu("eng", LANG))),
        _ => {
            let eintrag = Eintrag {
                teil: "x",
                text: LANG,
                erklaerung: None,
            };
            _ = Auswahlliste::neu("eng", "Liste", &[eintrag], 0).zeige(ui);
        }
    }
}

fn texte(formen: &[egui::epaint::ClippedShape]) -> Vec<(String, bool)> {
    fn sammeln(form: &egui::Shape, aus: &mut Vec<(String, bool)>) {
        match form {
            egui::Shape::Text(t) => aus.push((t.galley.text().to_owned(), t.galley.elided)),
            egui::Shape::Vec(v) => v.iter().for_each(|f| sammeln(f, aus)),
            _ => {}
        }
    }
    let mut aus = Vec::new();
    for form in formen {
        sammeln(&form.shape, &mut aus);
    }
    aus
}

#[test]
fn gekuerzter_text_endet_mit_punkten_und_steht_im_hinweis() {
    for welches in 0..8 {
        let mut f = fenster(vec2(500.0, 200.0), eng, welches);
        let ganz_oder_gekuerzt = |f: &Harness<'_, usize>| texte(&f.output().shapes);
        let vorher = ganz_oder_gekuerzt(&f);
        assert!(
            vorher.iter().any(|(t, kurz)| t == LANG && *kurz),
            "{welches}: ohne „…“: {vorher:?}"
        );
        let teil = if welches == 2 { "eng:a" } else { "eng" };
        let mut ort = lage(&f, teil);
        if welches == 4 {
            // Der Name steht über dem Balken
            ort = ort.translate(vec2(-40.0, -26.0));
        }
        f.hover_at(ort.center());
        for _ in 0..60 {
            f.step();
        }
        let nachher = ganz_oder_gekuerzt(&f);
        let hinweis = |(t, kurz): &(String, bool)| t.contains(LANG) && !kurz;
        assert!(nachher.iter().any(hinweis), "{welches}: ohne Hinweis");
    }
}
