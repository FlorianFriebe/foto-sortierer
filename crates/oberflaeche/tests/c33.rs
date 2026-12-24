//! Text auf dem Foto ziehen, Textbox und die neun Plätze, mit echten Klicks und Tasten.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod programm;

use egui::{Event, Key, Modifiers, Pos2, RawInput, Rect, Vec2, accesskit, pos2, vec2};
use kern::{
    auswahl::{Ausrichtung, TextStil, TextTeil, Umbruch},
    befehl::Befehl,
    einstellungen::{TextplatzFuer, Uebergaenge},
    zustand::Werkzeug,
};
use oberflaeche::{
    ansicht::aussuchen::{karte, text::auf_dem_foto},
    kennung::aufgezeichnet,
};
use programm::{
    GROESSE, MITTE, Programm,
    beispiel::{foto, texte_nachladen},
    knopf, taste,
};

/// Das kleinste Fenster ohne Titelleiste
const KLEIN: Rect = Rect {
    min: Pos2::ZERO,
    max: pos2(980.0, 588.0),
};
const PLAETZE: [(&str, [f32; 2], &str); 9] = [
    ("tp:0/0", [0.0, 0.0], "Oben links"),
    ("tp:0.5/0", [0.5, 0.0], "Oben mittig"),
    ("tp:1/0", [1.0, 0.0], "Oben rechts"),
    ("tp:0/0.5", [0.0, 0.5], "Mitte links"),
    ("tp:0.5/0.5", [0.5, 0.5], "Mitte mittig"),
    ("tp:1/0.5", [1.0, 0.5], "Mitte rechts"),
    ("tp:0/1", [0.0, 1.0], "Unten links"),
    ("tp:0.5/1", [0.5, 1.0], "Unten mittig"),
    ("tp:1/1", [1.0, 1.0], "Unten rechts"),
];

/// Die Leiste ist offen, auf dem Foto steht das Datum.
fn offen() -> Programm {
    let mut p = Programm::neu("aussuchen");
    p.z.einstellungen.aussehen.uebergaenge = Uebergaenge::Aus;
    p.tun(Befehl::WerkzeugOeffnen(Werkzeug::Text));
    p.tun(Befehl::TextTeilTippen(TextTeil::Datum));
    warten(&mut p);
    p
}

/// Dazu eine Notiz, die über mehrere Zeilen geht.
fn mit_notiz() -> Programm {
    let mut p = offen();
    let notiz =
        "Unser erster Tag auf der Insel. Wir sind früh los und haben am Hafen gefrühstückt.";
    p.tun(Befehl::NotizSetzen(notiz.into()));
    warten(&mut p);
    p
}

fn warten(p: &mut Programm) {
    for _ in 0..5 {
        p.bild(16.0, vec![]);
        texte_nachladen(&p.ctx.clone(), &p.z, &mut p.bilder);
    }
}

fn druecken(p: &mut Programm, key: Key) {
    p.bild(16.0, taste(key, Modifiers::NONE));
    warten(p);
}

fn kennung(teil: &str) -> egui::Id {
    egui::Id::unique(("teil", teil))
}

#[track_caller]
fn lage(p: &Programm, teil: &str) -> Rect {
    let antwort = p.ctx.read_response(kennung(teil));
    antwort.unwrap_or_else(|| panic!("{teil} fehlt")).rect
}

#[track_caller]
fn klick(p: &mut Programm, teil: &str) {
    let ort = lage(p, teil).center();
    p.bild(16.0, vec![Event::PointerMoved(ort)]);
    p.bild(16.0, vec![knopf(ort, true)]);
    p.bild(16.0, vec![knopf(ort, false)]);
    p.bild(16.0, vec![Event::PointerMoved(MITTE)]);
    warten(p);
}

/// Greift ein Teil und zieht es in Schritten. Losgelassen wird erst mit [`loslassen`].
fn ziehen(p: &mut Programm, teil: &str, weg: Vec2, mut dabei: impl FnMut(&Programm)) -> Pos2 {
    let von = lage(p, teil).center();
    p.bild(16.0, vec![Event::PointerMoved(von)]);
    p.bild(16.0, vec![knopf(von, true)]);
    for i in 1..=12 {
        let ort = von + weg * (i as f32 / 12.0);
        p.bild(16.0, vec![Event::PointerMoved(ort)]);
        p.bild(16.0, vec![]);
        dabei(p);
    }
    von + weg
}

fn loslassen(p: &mut Programm, ort: Pos2) {
    p.bild(16.0, vec![knopf(ort, false)]);
    p.bild(16.0, vec![Event::PointerMoved(pos2(20.0, 300.0))]);
    warten(p);
}

fn hat_tastatur(p: &Programm, teil: &str) -> bool {
    p.ctx.memory(|m| m.has_focus(kennung(teil)))
}

/// Mit Tab bis zu einem Bauteil.
#[track_caller]
fn tab_bis(p: &mut Programm, teil: &str) {
    for _ in 0..90 {
        if hat_tastatur(p, teil) {
            return;
        }
        p.bild(16.0, taste(Key::Tab, Modifiers::NONE));
        p.bild(16.0, vec![]);
    }
    panic!("{teil} ist mit Tab nicht zu erreichen");
}

fn stil(p: &Programm) -> &TextStil {
    &p.auswahl().text.stil
}

fn stil_setzen(p: &mut Programm, aendern: impl FnOnce(&mut TextStil)) {
    let mut neu = stil(p).clone();
    aendern(&mut neu);
    p.tun(Befehl::StilSetzen(neu));
    warten(p);
}

fn platz(p: &Programm) -> [f32; 2] {
    p.auswahl().text.platz
}

fn platz_setzen(p: &mut Programm, platz: [f32; 2]) {
    p.tun(Befehl::TextplatzSetzen(platz));
    warten(p);
}

fn bild(p: &Programm) -> Rect {
    karte::lage(&p.ctx).unwrap().foto
}

/// Die Textbox, wie sie in Vorschau und Datei steht, in Punkten auf dem Bildschirm.
fn kasten(p: &Programm) -> Rect {
    let (_, satz) = auf_dem_foto(&p.z, &p.aktuell()).unwrap();
    let [x, y, breite, hoehe] = satz.kasten;
    let bild = bild(p);
    let ecke = bild.min + vec2(x, y) * bild.size();
    Rect::from_min_size(ecke, vec2(breite, hoehe) * bild.size())
}

fn zeilen(p: &Programm) -> Vec<String> {
    let (_, satz) = auf_dem_foto(&p.z, &p.aktuell()).unwrap();
    satz.zeilen().map(String::from).collect()
}

/// Grüne Linien: senkrecht, waagerecht.
fn linien(p: &Programm) -> [bool; 2] {
    ["fl x", "fl y"].map(|teil| p.lage(teil).is_some())
}

fn vorgelesen(p: &mut Programm, teil: &str) -> Option<accesskit::Node> {
    p.ctx.enable_accesskit();
    p.ms += 16.0;
    let eingabe = RawInput {
        screen_rect: Some(GROESSE),
        time: Some(p.ms / 1000.0),
        ..Default::default()
    };
    let (fenster, z, bilder) = (&mut p.fenster, &p.z, &p.bilder);
    let mut aus = p.ctx.run_ui(eingabe, |ui| {
        fenster.zeichnen(ui, z, bilder);
    });
    aus.textures_delta.clear();
    let baum = aus.platform_output.accesskit_update.unwrap();
    let mut knoten = baum.nodes.into_iter().map(|(_, k)| k);
    knoten.find(|k| k.author_id() == Some(teil))
}

// ---- Ziehen ----

#[test]
fn text_frei_ziehen() {
    let mut p = offen();
    let (hier, vorher) = (p.aktuell(), kasten(&p));
    let ende = ziehen(&mut p, "text-ziehen", vec2(140.0, -90.0), |_| {});
    let jetzt = kasten(&p);
    assert!((jetzt.min - vorher.min - vec2(140.0, -90.0)).length() < 0.5);
    assert_eq!(linien(&p), [false; 2]);
    loslassen(&mut p, ende);
    assert_eq!(kasten(&p), jetzt);
    // Das Foto selbst bleibt liegen und unentschieden
    assert_eq!(p.aktuell(), hier);
    assert_eq!(p.auswahl().entscheidung(&hier), None);
    assert_eq!(karte::gewischt(&p.ctx), 0.0);
}

/// Unter neun Punkten rastet er an Rand und Mitte ein, dort steht eine grüne Linie.
#[test]
fn text_rastet_ein() {
    let mut p = offen();
    let frei = bild(&p).size() - kasten(&p).size();
    let weg = vec2(frei.x / 2.0 - 8.0, -frei.y / 2.0 + 8.0);
    let ende = ziehen(&mut p, "text-ziehen", weg, |_| {});
    assert_eq!(platz(&p), [0.5, 0.5]);
    assert_eq!(linien(&p), [true; 2]);
    loslassen(&mut p, ende);
    assert_eq!(platz(&p), [0.5, 0.5]);
    assert_eq!(linien(&p), [false; 2]);

    // Zehn Punkte daneben bleibt er, wo er ist
    let ende = ziehen(&mut p, "text-ziehen", vec2(10.0, 0.0), |_| {});
    assert_eq!(linien(&p), [false, true]);
    assert!((platz(&p)[0] - 0.5 - 10.0 / frei.x).abs() < 1e-3);
    loslassen(&mut p, ende);

    // Weit über den Rand hinaus bleibt er im Bild
    let ende = ziehen(&mut p, "text-ziehen", vec2(900.0, 500.0), |_| {});
    loslassen(&mut p, ende);
    assert_eq!(platz(&p), [1.0, 1.0]);
}

/// Ein Klick auf den Text oder einen Griff ändert nichts und wischt nichts.
#[test]
fn anfassen_allein_aendert_nichts() {
    let mut p = mit_notiz();
    platz_setzen(&mut p, [0.03, 0.97]);
    let vorher = p.auswahl().clone();
    for teil in ["text-ziehen", "text-links", "text-rechts"] {
        klick(&mut p, teil);
        klick(&mut p, teil);
        assert_eq!(p.auswahl().text, vorher.text, "{teil}");
        assert_eq!(p.auswahl().fotos, vorher.fotos, "{teil}");
        assert_eq!(p.z.werkzeug, Some(Werkzeug::Text), "{teil}");
    }
}

/// Abnahme: Die andere Seite steht auf einen halben Punkt genau, in jedem Schritt.
#[test]
fn griff_laesst_die_andere_seite_stehen() {
    for (teil, x, weg) in [
        ("text-rechts", 0.0, -330.0),
        ("text-rechts", 0.0, 60.0),
        ("text-links", 1.0, 330.0),
        ("text-links", 1.0, -60.0),
    ] {
        for (breite, platz_x) in [(100, x), (60, x), (60, 0.5), (45, 0.3), (45, 0.8)] {
            for ausrichtung in [None, Some(Ausrichtung::Block)] {
                let mut p = mit_notiz();
                stil_setzen(&mut p, |s| {
                    s.breite = breite;
                    s.ausrichtung = ausrichtung;
                });
                platz_setzen(&mut p, [platz_x, 0.7]);
                let rechts = teil == "text-rechts";
                let fest = |p: &Programm| {
                    let kasten = kasten(p);
                    if rechts {
                        kasten.left()
                    } else {
                        kasten.right()
                    }
                };
                let vorher = fest(&p);
                let ende = ziehen(&mut p, teil, vec2(weg, 0.0), |p| {
                    let weit = (fest(p) - vorher).abs();
                    assert!(weit <= 0.5, "{teil} {breite} {platz_x} {weg}: {weit}");
                });
                assert!(bild(&p).expand(0.1).contains_rect(kasten(&p)));
                loslassen(&mut p, ende);
                assert!((fest(&p) - vorher).abs() <= 0.5);
            }
        }
    }
}

#[test]
fn griff_bricht_den_text_neu_um() {
    let mut p = mit_notiz();
    assert_eq!(zeilen(&p).len(), 3);
    let rechts = kasten(&p).right();
    let ende = ziehen(&mut p, "text-rechts", vec2(-350.0, 0.0), |_| {});
    loslassen(&mut p, ende);
    let breite = stil(&p).breite;
    assert!((50..=53).contains(&breite), "{breite}");
    assert!(kasten(&p).right() < rechts - 340.0);
    assert_eq!(zeilen(&p).len(), 4, "{:?}", zeilen(&p));

    // „Nur bei Enter“ kennt keine Breite. Wer zieht, will umbrechen.
    stil_setzen(&mut p, |s| s.umbruch = Umbruch::NurBeiEnter);
    assert_eq!(zeilen(&p).len(), 2);
    let ende = ziehen(&mut p, "text-rechts", vec2(-300.0, 0.0), |_| {});
    loslassen(&mut p, ende);
    assert_eq!(stil(&p).umbruch, Umbruch::AnWoertern);
    assert!(zeilen(&p).len() > 2);
}

#[test]
fn griffe_nur_mit_offener_leiste_und_text() {
    let mut p = offen();
    let da = |p: &Programm| p.ctx.read_response(kennung("text-rechts")).is_some();
    assert!(da(&p));
    p.tun(Befehl::TextTeilTippen(TextTeil::Notiz));
    p.tun(Befehl::TextTeilTippen(TextTeil::Datum));
    p.tun(Befehl::TextTeilTippen(TextTeil::Datum));
    warten(&mut p);
    assert!(!da(&p), "kein Text, keine Griffe");
    druecken(&mut p, Key::Escape);
    p.tun(Befehl::TextTeilTippen(TextTeil::Datum));
    p.tun(Befehl::WerkzeugSchliessen);
    warten(&mut p);
    assert_eq!(p.z.werkzeug, None);
    assert!(!da(&p), "Leiste zu, keine Griffe");
}

/// In der Vollansicht liegt das Foto anders, gezogen wird genauso.
#[test]
fn auch_in_der_vollansicht() {
    let mut p = mit_notiz();
    p.tun(Befehl::Vollansicht(true));
    warten(&mut p);
    let vorher = kasten(&p);
    assert!((lage(&p, "text-ziehen").min - vorher.min).length() < 0.1);
    let ende = ziehen(&mut p, "text-rechts", vec2(-200.0, 0.0), |_| {});
    loslassen(&mut p, ende);
    assert!((kasten(&p).left() - vorher.left()).abs() <= 0.5);
    assert!(kasten(&p).right() < vorher.right() - 190.0);
}

/// Hat der Ordner einen eigenen Stil, zeigen und ändern Griffe und Spalte diesen.
#[test]
fn eigener_stil_des_ordners_geht_vor() {
    let mut p = mit_notiz();
    let eigener = TextStil {
        breite: 60,
        ..TextStil::default()
    };
    p.tun(Befehl::StilFuerOrdner(Some(eigener)));
    warten(&mut p);
    let der_auswahl = stil(&p).clone();
    let ende = ziehen(&mut p, "text-rechts", vec2(-100.0, 0.0), |_| {});
    loslassen(&mut p, ende);
    klick(&mut p, "tal:Block");
    let ordner = p.z.ordner_von(&p.aktuell()).unwrap().to_owned();
    let mut alle = p.auswahl().ordner.iter();
    let neu = alle.find(|o| o.pfad == ordner).unwrap().stil.clone();
    let neu = neu.unwrap();
    assert!(neu.breite < 55, "{}", neu.breite);
    assert_eq!(neu.ausrichtung, Some(Ausrichtung::Block));
    assert_eq!(stil(&p), &der_auswahl);
}

/// Neben dem Text lässt sich weiter wischen.
#[test]
fn neben_dem_text_wischt_man_weiter() {
    let mut p = offen();
    let hier = p.aktuell();
    let von = bild(&p).center() - vec2(0.0, 80.0);
    p.bild(16.0, vec![Event::PointerMoved(von)]);
    p.bild(16.0, vec![knopf(von, true)]);
    for i in 1..=10 {
        let ort = von + vec2(26.0 * i as f32, 0.0);
        p.bild(16.0, vec![Event::PointerMoved(ort)]);
    }
    assert!(karte::gewischt(&p.ctx) > 0.5);
    p.bild(16.0, vec![knopf(von + vec2(260.0, 0.0), false)]);
    p.ruhen();
    assert_ne!(p.aktuell(), hier);
}

// ---- Plätze ----

#[test]
fn neun_plaetze_mit_maus_und_tastatur() {
    let mut p = offen();
    for mit_tasten in [false, true] {
        for (teil, soll, name) in PLAETZE {
            if mit_tasten {
                tab_bis(&mut p, teil);
                druecken(&mut p, Key::Enter);
            } else {
                klick(&mut p, teil);
            }
            assert_eq!(platz(&p), soll);
            let knoten = vorgelesen(&mut p, teil).unwrap();
            assert_eq!(knoten.label(), Some(name));
            assert_eq!(knoten.toggled(), Some(accesskit::Toggled::True));
            // Dort steht der Text dann auch
            let (kasten, bild) = (kasten(&p), bild(&p));
            let frei = bild.size() - kasten.size();
            let da = (kasten.min - bild.min) / frei;
            assert!((da - Vec2::from(soll)).length() < 1e-3, "{teil}");
            warten(&mut p);
        }
    }
}

#[test]
fn fuer_alle_fotos_oder_nur_dieses() {
    let mut p = offen();
    let (hier, anderes) = (p.aktuell(), foto(8).id);
    let eigener = |p: &Programm, foto| p.z.bearbeitung(p.auswahl(), foto).textplatz;
    p.z.einstellungen.bedienung.textplatz_fuer = TextplatzFuer::NurDieses;
    klick(&mut p, "tp:1/0");
    assert_eq!(eigener(&p, &hier), Some([1.0, 0.0]));
    assert_eq!(eigener(&p, &anderes), None);
    assert_eq!(platz(&p), [0.0, 1.0]);
    // Ziehen geht vom eigenen Platz aus
    let ende = ziehen(&mut p, "text-ziehen", vec2(-100.0, 60.0), |_| {});
    loslassen(&mut p, ende);
    let [x, y] = eigener(&p, &hier).unwrap();
    assert!(x > 0.7 && x < 0.9 && y > 0.1 && y < 0.3, "{x} {y}");
    assert_eq!(platz(&p), [0.0, 1.0]);

    p.z.einstellungen.bedienung.textplatz_fuer = TextplatzFuer::AlleFotos;
    klick(&mut p, "tp:0.5/0.5");
    assert_eq!(platz(&p), [0.5, 0.5]);
    assert_eq!(eigener(&p, &hier), None);
}

/// Auch ohne Maus lässt sich der Text frei verschieben. Die Pfeile entscheiden dann nichts.
#[test]
fn text_mit_den_pfeiltasten_verschieben() {
    let mut p = offen();
    let hier = p.aktuell();
    platz_setzen(&mut p, [0.3, 0.6]);
    tab_bis(&mut p, "text-ziehen");
    let vorher = kasten(&p);
    druecken(&mut p, Key::ArrowRight);
    druecken(&mut p, Key::ArrowUp);
    p.bild(16.0, taste(Key::ArrowRight, Modifiers::SHIFT));
    warten(&mut p);
    let weg = kasten(&p).min - vorher.min;
    assert!((weg - vec2(11.0, -1.0)).length() < 0.05, "{weg}");
    assert_eq!(p.aktuell(), hier);
}

// ---- Textbox ----

#[test]
fn vier_ausrichtungen() {
    let mut p = mit_notiz();
    // Ohne eigene Wahl richtet sie sich nach dem Platz
    for (x, teil) in [(0.0, "tal:Links"), (0.5, "tal:Mitte"), (1.0, "tal:Rechts")] {
        platz_setzen(&mut p, [x, 1.0]);
        let knoten = vorgelesen(&mut p, teil).unwrap();
        assert_eq!(knoten.toggled(), Some(accesskit::Toggled::True), "{teil}");
    }
    warten(&mut p);
    let alle = [
        (Ausrichtung::Links, "tal:Links", "Linksbündig"),
        (Ausrichtung::Mitte, "tal:Mitte", "Zentriert"),
        (Ausrichtung::Block, "tal:Block", "Blocksatz"),
        (Ausrichtung::Rechts, "tal:Rechts", "Rechtsbündig"),
    ];
    for mit_tasten in [false, true] {
        for (seite, teil, name) in alle {
            if mit_tasten {
                tab_bis(&mut p, teil);
                druecken(&mut p, Key::Enter);
            } else {
                klick(&mut p, teil);
            }
            assert_eq!(stil(&p).ausrichtung, Some(seite));
            let knoten = vorgelesen(&mut p, teil).unwrap();
            assert_eq!(knoten.label(), Some(name));
            warten(&mut p);
        }
    }
}

#[test]
fn drei_arten_von_umbruch() {
    let mut p = mit_notiz();
    stil_setzen(&mut p, |s| s.breite = 40);
    let mut alle = Vec::new();
    for (art, teil) in [
        (Umbruch::MitSilbentrennung, "tum:Mit Silbentrennung"),
        (Umbruch::NurBeiEnter, "tum:Nur bei Enter"),
        (Umbruch::AnWoertern, "tum:An Wörtern"),
    ] {
        klick(&mut p, "pop:tumbr");
        klick(&mut p, teil);
        assert_eq!(stil(&p).umbruch, art);
        alle.push(zeilen(&p));
        // Bei „Nur bei Enter“ zählt die Breite nicht
        let knoten = vorgelesen(&mut p, "tbr").unwrap();
        assert_eq!(knoten.is_disabled(), art == Umbruch::NurBeiEnter);
        warten(&mut p);
    }
    assert!(alle[0].iter().any(|z| z.ends_with('\u{2010}')), "{alle:?}");
    assert_eq!(alle[1].len(), 2);
    assert!(alle[2].len() > 2 && alle[0] != alle[2]);

    tab_bis(&mut p, "pop:tumbr");
    druecken(&mut p, Key::Enter);
    tab_bis(&mut p, "tum:Nur bei Enter");
    druecken(&mut p, Key::Enter);
    assert_eq!(stil(&p).umbruch, Umbruch::NurBeiEnter);
}

#[test]
fn breite_mit_dem_regler() {
    let mut p = mit_notiz();
    tab_bis(&mut p, "tbr");
    druecken(&mut p, Key::ArrowLeft);
    assert_eq!(stil(&p).breite, 99);
    druecken(&mut p, Key::Home);
    assert_eq!(stil(&p).breite, 15);
    klick(&mut p, "tbr:wert");
    p.bild(16.0, taste(Key::A, Modifiers::COMMAND));
    p.bild(16.0, vec![Event::Text("48".into())]);
    druecken(&mut p, Key::Enter);
    assert_eq!(stil(&p).breite, 48);
}

// ---- Für alle ----

#[test]
fn vorleseprogramme_kennen_jeden_namen() {
    let mut p = offen();
    for (teil, name) in [
        ("tbr", "Breite"),
        ("tbr:wert", "Breite eintippen"),
        ("pop:tumbr", "Umbruch"),
        (
            "text-ziehen",
            "Text auf dem Foto, mit den Pfeiltasten verschieben",
        ),
        ("text-links", "Linke Seite der Textbox ziehen"),
        ("text-rechts", "Rechte Seite der Textbox ziehen"),
    ] {
        let knoten = vorgelesen(&mut p, teil).unwrap_or_else(|| panic!("{teil} fehlt"));
        assert_ne!(knoten.role(), accesskit::Role::Unknown, "{teil}");
        assert_eq!(knoten.label(), Some(name), "{teil}");
    }
}

#[test]
fn im_kleinsten_fenster_ist_nichts_abgeschnitten() {
    let mut p = mit_notiz();
    for _ in 0..5 {
        klein(&mut p, vec![]);
    }
    let teile = aufgezeichnet(&p.ctx);
    let leiste = teile.iter().find(|m| m.teil.starts_with("bar unten dock"));
    let leiste = leiste.unwrap().lage;
    let namen = PLAETZE.map(|(teil, ..)| teil).into_iter();
    for teil in namen.chain(["tal:Links", "tal:Block", "tbr", "tbr:wert", "pop:tumbr"]) {
        let hier = lage(&p, teil);
        assert!(leiste.contains_rect(hier), "{teil}: {hier} in {leiste}");
    }
    for teil in ["text-ziehen", "text-links", "text-rechts"] {
        let bild = bild(&p).expand(2.1);
        assert!(bild.contains_rect(lage(&p, teil)), "{teil}");
    }
    let ort = lage(&p, "pop:tumbr").center();
    klein(&mut p, vec![Event::PointerMoved(ort), knopf(ort, true)]);
    klein(&mut p, vec![knopf(ort, false)]);
    for _ in 0..5 {
        klein(&mut p, vec![]);
    }
    let liste = p.lage("pop").unwrap();
    assert!(KLEIN.contains_rect(liste), "{liste}");
}

fn klein(p: &mut Programm, events: Vec<Event>) {
    p.ms += 16.0;
    let eingabe = RawInput {
        screen_rect: Some(KLEIN),
        time: Some(p.ms / 1000.0),
        events,
        ..Default::default()
    };
    let (fenster, z, bilder) = (&mut p.fenster, &p.z, &p.bilder);
    let mut befehle = Vec::new();
    let mut aus = p.ctx.run_ui(eingabe, |ui| {
        befehle.extend(fenster.zeichnen(ui, z, bilder));
    });
    aus.textures_delta.clear();
    for befehl in befehle {
        p.tun(befehl);
    }
}

// ---- Nachtrag zu C32 ----

/// Wer 2 oder 3 länger drückt, schreibt die Ziffer nicht ins Feld. Danach geht sie wieder.
#[test]
fn gehaltene_ziffer_landet_nicht_im_feld() {
    for (key, zeichen, feld) in [(Key::Num2, "2", "text-ort"), (Key::Num3, "3", "text-notiz")] {
        let mut p = offen();
        let hier = p.aktuell();
        let ordner = p.z.ordner_von(&hier).unwrap().to_owned();
        p.tun(Befehl::OrtSetzen {
            ordner: ordner.clone(),
            ort: String::new(),
        });
        warten(&mut p);
        let geschrieben = |p: &Programm| match key {
            Key::Num3 => p.z.bearbeitung(p.auswahl(), &hier).notiz,
            _ => {
                let mut alle = p.auswahl().ordner.iter();
                alle.find(|o| o.pfad == ordner).unwrap().ort.clone()
            }
        };
        let [ab, auf] = <[Event; 2]>::try_from(taste(key, Modifiers::NONE)).unwrap();
        // Beim Halten schickt Windows Taste und Zeichen immer wieder
        for _ in 0..8 {
            p.bild(33.0, vec![ab.clone(), Event::Text(zeichen.into())]);
        }
        assert!(hat_tastatur(&p, feld), "{feld}");
        assert_eq!(geschrieben(&p), "", "{feld}");
        // Wer beim Halten schon weitertippt, verliert nichts
        let mut mehr = taste(Key::A, Modifiers::NONE);
        mehr.insert(1, Event::Text("a".into()));
        p.bild(16.0, mehr);
        p.bild(16.0, vec![auf.clone()]);
        p.bild(16.0, vec![ab, Event::Text(zeichen.into()), auf]);
        warten(&mut p);
        assert_eq!(geschrieben(&p), format!("a{zeichen}"), "{feld}");
    }
}
