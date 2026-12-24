//! Leiste für den Text: Schriftart, Farbauswahl und Stile, mit echten Klicks und Tasten.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod programm;

use egui::{
    Event, FontFamily, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, accesskit, pos2,
    vec2,
};
use kern::{
    auswahl::{
        Ausrichtung, Farbe, FotoId, Hintergrund, OrdnerWahl, Schriftart, TextStil, TextTeil,
    },
    befehl::Befehl,
    einstellungen::{BenannterStil, Uebergaenge, mitgelieferte_stile},
    zustand::Werkzeug,
};
use oberflaeche::kennung::{Merkmal, aufgezeichnet};
use programm::{GROESSE, MITTE, Programm, beispiel, beispiel::foto, knopf, taste};

/// Das kleinste Fenster ohne Titelleiste
const KLEIN: Rect = Rect {
    min: Pos2::ZERO,
    max: pos2(980.0, 588.0),
};
const ARTEN: [(Schriftart, &str); 4] = [
    (Schriftart::Klar, "tart:Klar"),
    (Schriftart::Elegant, "tart:Elegant"),
    (Schriftart::Handschrift, "tart:Handschrift"),
    (Schriftart::Schmal, "tart:Schmal"),
];

/// Die Leiste ist offen, das Datum steht auf dem Foto.
fn offen() -> Programm {
    let mut p = Programm::neu("aussuchen");
    p.z.einstellungen.aussehen.uebergaenge = Uebergaenge::Aus;
    warten(&mut p);
    druecken(&mut p, Key::T);
    p.tun(Befehl::TextTeilTippen(TextTeil::Datum));
    let hier = p.aktuell();
    p.bilder.farben_setzen(&hier, beispiel::FARBEN.to_vec());
    beispiel::texte_nachladen(&p.ctx, &p.z, &mut p.bilder);
    warten(&mut p);
    assert_eq!(p.z.werkzeug, Some(Werkzeug::Text));
    p
}

/// Ein Bild in dieser Fenstergröße. Gibt zurück, was gezeichnet und was gewollt wurde.
fn bild(p: &mut Programm, groesse: Rect, events: Vec<Event>) -> (Vec<Shape>, Vec<Befehl>) {
    p.ms += 16.0;
    let eingabe = RawInput {
        screen_rect: Some(groesse),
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
    for befehl in &befehle {
        p.tun(befehl.clone());
    }
    (aus.shapes.into_iter().map(|s| s.shape).collect(), befehle)
}

fn warten(p: &mut Programm) {
    for _ in 0..5 {
        p.bild(16.0, vec![]);
    }
}

fn druecken(p: &mut Programm, key: Key) {
    p.bild(16.0, taste(key, Modifiers::NONE));
    warten(p);
}

fn schreiben(p: &mut Programm, text: &str) {
    for zeichen in text.chars() {
        p.bild(16.0, vec![Event::Text(zeichen.to_string())]);
    }
    warten(p);
}

fn kennung(teil: &str) -> egui::Id {
    egui::Id::unique(("teil", teil))
}

/// Wo ein Bauteil ist, das sich bedienen lässt.
#[track_caller]
fn ort(p: &Programm, teil: &str) -> Pos2 {
    let lage = p.lage(teil);
    let lage = lage.or_else(|| p.ctx.read_response(kennung(teil)).map(|a| a.rect));
    lage.unwrap_or_else(|| panic!("{teil} fehlt")).center()
}

/// Klick mit dieser Maustaste. Gibt zurück, was dabei gewollt wurde.
fn klick_bei(p: &mut Programm, groesse: Rect, ort: Pos2, button: PointerButton) -> Vec<Befehl> {
    let maus = |pressed| Event::PointerButton {
        pos: ort,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let schritte = [
        vec![Event::PointerMoved(ort)],
        vec![maus(true)],
        vec![maus(false)],
        vec![Event::PointerMoved(MITTE)],
    ];
    let leer = std::iter::repeat_n(vec![], 5);
    let bilder = schritte.into_iter().chain(leer);
    bilder.flat_map(|e| bild(p, groesse, e).1).collect()
}

#[track_caller]
fn klick(p: &mut Programm, teil: &str) -> Vec<Befehl> {
    let ort = ort(p, teil);
    klick_bei(p, GROESSE, ort, PointerButton::Primary)
}

#[track_caller]
fn rechtsklick(p: &mut Programm, teil: &str) {
    let ort = ort(p, teil);
    klick_bei(p, GROESSE, ort, PointerButton::Secondary);
}

/// Dreht das Mausrad über der offenen Liste nach unten.
fn rollen(p: &mut Programm, teil: &str) {
    let ort = ort(p, teil);
    p.bild(16.0, vec![Event::PointerMoved(ort)]);
    for _ in 0..20 {
        let rad = Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -40.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        };
        p.bild(16.0, vec![rad]);
    }
    p.bild(16.0, vec![Event::PointerMoved(MITTE)]);
    warten(p);
}

fn hat_tastatur(p: &Programm, teil: &str) -> bool {
    p.ctx.memory(|m| m.has_focus(kennung(teil)))
}

/// Mit dieser Taste bis zu einem Bauteil.
#[track_caller]
fn wandern_bis(p: &mut Programm, key: Key, teil: &str) {
    for _ in 0..90 {
        if hat_tastatur(p, teil) {
            return;
        }
        p.bild(16.0, taste(key, Modifiers::NONE));
        p.bild(16.0, vec![]);
    }
    panic!("{teil} ist mit {key:?} nicht zu erreichen");
}

/// Name, Rolle und Zustand eines Bauteils für Vorleseprogramme.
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

fn stil(p: &Programm) -> &TextStil {
    &p.auswahl().text.stil
}

fn stile(p: &Programm) -> Vec<&str> {
    let stile = p.z.einstellungen.stile.iter();
    stile.map(|s| s.name.as_str()).collect()
}

fn ordner_von<'a>(p: &'a Programm, foto: &FotoId) -> &'a OrdnerWahl {
    let pfad = p.z.ordner_von(foto).unwrap();
    let mut ordner = p.auswahl().ordner.iter();
    ordner.find(|o| o.pfad == pfad).unwrap()
}

fn zu(p: &Programm) -> bool {
    p.lage("pop").is_none()
}

fn texte(formen: &[Shape]) -> Vec<(String, Rect, bool, FontFamily)> {
    fn sammeln(form: &Shape, aus: &mut Vec<(String, Rect, bool, FontFamily)>) {
        match form {
            Shape::Text(t) => {
                let lage = Rect::from_min_size(t.pos, t.galley.size());
                let Some(teil) = t.galley.job.sections.first() else {
                    return;
                };
                let familie = teil.format.font_id.family.clone();
                aus.push((t.galley.text().to_owned(), lage, t.galley.elided, familie));
            }
            Shape::Vec(formen) => formen.iter().for_each(|f| sammeln(f, aus)),
            _ => {}
        }
    }
    let mut aus = Vec::new();
    formen.iter().for_each(|f| sammeln(f, &mut aus));
    aus
}

// ---- Schriftart ----

#[test]
fn schriftart_mit_maus_und_tastatur() {
    let mut p = offen();
    for (art, teil) in ARTEN {
        klick(&mut p, "pop:schriftart");
        klick(&mut p, teil);
        assert_eq!(stil(&p).schriftart, art);
        assert!(zu(&p), "Liste ist zu");
    }
    wandern_bis(&mut p, Key::Tab, "pop:schriftart");
    druecken(&mut p, Key::Enter);
    assert!(hat_tastatur(&p, "tart:Schmal"), "beginnt bei der gewählten");
    wandern_bis(&mut p, Key::ArrowUp, "tart:Elegant");
    druecken(&mut p, Key::Enter);
    assert_eq!(stil(&p).schriftart, Schriftart::Elegant);
    assert!(zu(&p));
    assert!(hat_tastatur(&p, "pop:schriftart"));
}

#[test]
fn jede_schrift_steht_in_ihrer_schrift_da() {
    let mut p = offen();
    klick(&mut p, "pop:schriftart");
    let pop = p.lage("pop").unwrap();
    let (formen, _) = bild(&mut p, GROESSE, vec![]);
    let mut familien = Vec::new();
    for (_, teil) in ARTEN {
        let name = teil.trim_start_matches("tart:");
        let texte = texte(&formen);
        let mut zeilen = texte.iter().filter(|t| pop.contains(t.1.center()));
        let zeile = zeilen.find(|t| t.0 == name).unwrap();
        assert!(!familien.contains(&zeile.3), "{name}");
        familien.push(zeile.3.clone());
    }
}

#[test]
fn grossbuchstaben_unten_in_der_schriftliste() {
    let mut p = offen();
    klick(&mut p, "pop:schriftart");
    assert!(p.lage("tgross").is_none(), "erst nach dem Rollen zu sehen");
    rollen(&mut p, "tart:Handschrift");
    let schalter = p.lage("tgross").unwrap();
    assert!(p.lage("pop").unwrap().contains_rect(schalter));
    klick(&mut p, "tgross");
    assert!(stil(&p).grossbuchstaben);
    assert!(!zu(&p), "bleibt offen, damit das Foto zu vergleichen ist");
    druecken(&mut p, Key::Escape);

    wandern_bis(&mut p, Key::Tab, "pop:schriftart");
    druecken(&mut p, Key::Enter);
    wandern_bis(&mut p, Key::ArrowDown, "tgross");
    p.ruhen();
    assert!(p.lage("tgross").is_some(), "rollt mit");
    druecken(&mut p, Key::Space);
    assert!(!stil(&p).grossbuchstaben);
}

#[test]
fn groesse_und_die_drei_farben() {
    let mut p = offen();
    wandern_bis(&mut p, Key::Tab, "tg");
    druecken(&mut p, Key::ArrowRight);
    assert_eq!(stil(&p).groesse, 105);
    druecken(&mut p, Key::End);
    assert_eq!(stil(&p).groesse, 300);
    for (teil, farbe) in [
        ("tf:#ffe3a3", [0xff, 0xe3, 0xa3]),
        ("tf:#141414", [0x14; 3]),
        ("tf:#ffffff", [0xff; 3]),
    ] {
        klick(&mut p, teil);
        assert_eq!(stil(&p).farbe, farbe);
        let knoten = vorgelesen(&mut p, teil).unwrap();
        assert_eq!(knoten.toggled(), Some(accesskit::Toggled::True));
        warten(&mut p);
    }
}

// ---- Farbauswahl ----

/// Abnahme: Wo der Text auch steht, die Farbauswahl liegt daneben.
#[test]
fn farbauswahl_verdeckt_den_text_nicht() {
    for groesse in [GROESSE, KLEIN] {
        let mut p = offen();
        let mut neu = stil(&p).clone();
        neu.hintergrund = Hintergrund::Kasten;
        p.tun(Befehl::StilSetzen(neu));
        for x in [0.0, 0.5, 1.0] {
            for y in [0.0, 0.5, 1.0] {
                p.tun(Befehl::TextplatzSetzen([x, y]));
                for knopf in ["pop:farbe_tf", "pop:farbe_tbf"] {
                    for _ in 0..5 {
                        bild(&mut p, groesse, vec![]);
                    }
                    let hier = ort(&p, knopf);
                    klick_bei(&mut p, groesse, hier, PointerButton::Primary);
                    let teile: Vec<Merkmal> = aufgezeichnet(&p.ctx);
                    let pop = p.lage("pop").unwrap();
                    assert!(groesse.contains_rect(pop), "{pop} in {groesse}");
                    let leiste = teile.iter().find(|m| m.teil.starts_with("bar unten dock"));
                    let leiste = leiste.unwrap().lage;
                    let text = teile.iter().find(|m| {
                        let datum = m
                            .text
                            .as_ref()
                            .is_some_and(|t| t.text == "4. September 2025");
                        datum && !leiste.contains(m.lage.center())
                    });
                    let text = text.unwrap().lage;
                    assert!(!pop.intersects(text), "{knopf} {x} {y}: {pop} über {text}");
                    bild(&mut p, groesse, taste(Key::Escape, Modifiers::NONE));
                }
            }
        }
    }
}

#[test]
fn farben_aus_dem_foto_stehen_zuerst() {
    let mut p = offen();
    klick(&mut p, "pop:farbe_tf");
    let oben = |p: &Programm, teil: &str| p.lage(teil).unwrap().top();
    assert!(oben(&p, "fw:#ae8c93") < oben(&p, "fsv"));
    assert!(oben(&p, "fsv") < oben(&p, "fhue"));
    assert!(oben(&p, "fhue") < oben(&p, "fw:#18744a"));
    klick(&mut p, "fw:#ae8c93");
    assert_eq!(stil(&p).farbe, beispiel::FARBEN[0]);
    assert!(!zu(&p), "bleibt offen");
    klick(&mut p, "fw:#18744a");
    assert_eq!(stil(&p).farbe, [0x18, 0x74, 0x4a]);

    // Zu einem Foto, dessen Farben noch nicht da sind, fehlt nur diese Reihe
    druecken(&mut p, Key::Escape);
    p.tun(Befehl::FotoZeigen(foto(8).id));
    warten(&mut p);
    klick(&mut p, "pop:farbe_tf");
    assert!(p.lage("fw:#ae8c93").is_none());
    assert!(p.lage("fsv").is_some());
}

#[test]
fn flaeche_und_farbton_mit_der_maus() {
    let mut p = offen();
    klick(&mut p, "pop:farbe_tf");
    let zeigen = |p: &mut Programm, teil: &str, x: f32, y: f32| {
        let lage = p.lage(teil).unwrap();
        let ort = lage.lerp_inside(vec2(x, y));
        klick_bei(p, GROESSE, ort, PointerButton::Primary);
    };
    // Bei Weiß ändert der Farbton nichts, gilt aber für den nächsten Griff in die Fläche
    zeigen(&mut p, "fhue", 1.0 / 3.0, 0.5);
    assert_eq!(stil(&p).farbe, [255; 3]);
    zeigen(&mut p, "fsv", 0.999, 0.001);
    let [r, g, b] = stil(&p).farbe;
    assert!(r < 4 && g > 250 && b < 4, "grün, nicht {r} {g} {b}");
    // Ziehen über den Rand hinaus endet an der Ecke
    let lage = p.lage("fsv").unwrap();
    let weit = pos2(lage.left() - 60.0, lage.bottom() + 60.0);
    p.bild(16.0, vec![Event::PointerMoved(lage.center())]);
    p.bild(16.0, vec![knopf(lage.center(), true)]);
    p.bild(16.0, vec![Event::PointerMoved(weit)]);
    p.bild(16.0, vec![knopf(weit, false)]);
    warten(&mut p);
    assert_eq!(stil(&p).farbe, [0; 3]);
    assert!(!zu(&p));
}

/// Abnahme: alles auch mit den Pfeiltasten. Tab geht von Teil zu Teil und bleibt im Feld.
#[test]
fn farbauswahl_mit_der_tastatur() {
    let mut p = offen();
    let hier = p.aktuell();
    wandern_bis(&mut p, Key::Tab, "pop:farbe_tf");
    druecken(&mut p, Key::Enter);
    let punkt = |p: &Programm, reihe: &str, nr: usize| {
        let kennung = egui::Id::unique((reihe, nr));
        p.ctx.memory(|m| m.has_focus(kennung))
    };
    assert!(punkt(&p, "Aus dem Foto", 0));
    druecken(&mut p, Key::ArrowRight);
    assert!(punkt(&p, "Aus dem Foto", 1));
    druecken(&mut p, Key::Enter);
    assert_eq!(stil(&p).farbe, beispiel::FARBEN[1]);

    druecken(&mut p, Key::Tab);
    assert!(hat_tastatur(&p, "fsv"));
    for key in [Key::ArrowUp, Key::ArrowRight] {
        for _ in 0..40 {
            p.bild(16.0, taste(key, Modifiers::NONE));
        }
    }
    warten(&mut p);
    let summe = |f: Farbe| (f.iter().max().copied(), f.iter().min().copied());
    assert_eq!(summe(stil(&p).farbe), (Some(255), Some(0)), "satt und hell");
    druecken(&mut p, Key::Tab);
    assert!(hat_tastatur(&p, "fhue"));
    let vorher = stil(&p).farbe;
    druecken(&mut p, Key::ArrowLeft);
    assert_ne!(stil(&p).farbe, vorher);
    druecken(&mut p, Key::Tab);
    assert!(punkt(&p, "Zuletzt und Standard", 0));
    druecken(&mut p, Key::End);
    assert!(punkt(&p, "Zuletzt und Standard", 6));

    druecken(&mut p, Key::Tab);
    assert!(hat_tastatur(&p, "fhex"));
    schreiben(&mut p, "#18744A");
    assert_eq!(stil(&p).farbe, [0x18, 0x74, 0x4a], "alles war markiert");
    druecken(&mut p, Key::Tab);
    assert!(punkt(&p, "Aus dem Foto", 0), "im Kreis");
    p.bild(16.0, taste(Key::Tab, Modifiers::SHIFT));
    warten(&mut p);
    assert!(hat_tastatur(&p, "fhex"));
    druecken(&mut p, Key::Escape);
    if !zu(&p) {
        druecken(&mut p, Key::Escape);
    }
    assert!(zu(&p));
    assert!(hat_tastatur(&p, "pop:farbe_tf"));
    assert_eq!(p.aktuell(), hier, "die Pfeile blättern dabei nicht");
}

#[test]
fn halbe_farbwerte_gelten_nicht() {
    let mut p = offen();
    klick(&mut p, "pop:farbe_tf");
    klick(&mut p, "fhex");
    schreiben(&mut p, "#1874");
    assert_eq!(stil(&p).farbe, [255; 3]);
    schreiben(&mut p, "zz");
    assert_eq!(stil(&p).farbe, [255; 3]);
    klick(&mut p, "fw:#ffe3a3");
    let feld = aufgezeichnet(&p.ctx).into_iter().filter_map(|m| m.text);
    assert!(feld.into_iter().any(|t| t.text == "#FFE3A3"));
}

/// Nur was am Ende eingestellt ist, wird gemerkt, nicht jede Farbe auf dem Weg dorthin.
#[test]
fn zuletzt_genutzte_farben() {
    let mut p = offen();
    klick(&mut p, "pop:farbe_tf");
    klick(&mut p, "fw:#ae8c93");
    klick(&mut p, "fw:#131a2d");
    assert!(p.z.einstellungen.farben_zuletzt.is_empty());
    druecken(&mut p, Key::Escape);
    assert_eq!(p.z.einstellungen.farben_zuletzt, [beispiel::FARBEN[1]]);
    // Wer nur hineinsieht, ändert nichts
    klick(&mut p, "pop:farbe_tf");
    druecken(&mut p, Key::Escape);
    assert_eq!(p.z.einstellungen.farben_zuletzt.len(), 1);

    // Beim Hintergrund steht sie vorn
    let mut neu = stil(&p).clone();
    neu.hintergrund = Hintergrund::Kasten;
    p.tun(Befehl::StilSetzen(neu));
    warten(&mut p);
    klick(&mut p, "pop:farbe_tbf");
    let teile = aufgezeichnet(&p.ctx);
    let untere: Vec<_> = teile.iter().filter(|m| m.teil.starts_with("fw:")).collect();
    assert_eq!(untere[4].teil, "fw:#131a2d");
    klick(&mut p, "fw:#1f5fa8");
    assert_eq!(stil(&p).hintergrundfarbe, [0x1f, 0x5f, 0xa8]);
    assert_eq!(stil(&p).farbe, beispiel::FARBEN[1]);
}

// ---- Stile ----

/// Abnahme: mit zwei Klicks gemerkt und mit zwei Klicks wieder da.
#[test]
fn zwei_klicks_zum_merken_und_zwei_zurueck() {
    let mut p = offen();
    let eigener = TextStil {
        schriftart: Schriftart::Schmal,
        groesse: 150,
        farbe: [1, 2, 3],
        ausrichtung: Some(Ausrichtung::Rechts),
        breite: 60,
        ..TextStil::default()
    };
    p.tun(Befehl::StilSetzen(eigener.clone()));
    warten(&mut p);
    klick(&mut p, "pop:stile");
    klick(&mut p, "stilneu");
    assert_eq!(stile(&p), ["Mein Stil 1"]);
    assert!(zu(&p));
    p.tun(Befehl::StilSetzen(TextStil::default()));
    warten(&mut p);
    klick(&mut p, "pop:stile");
    klick(&mut p, "stil:eigen:0");
    assert_eq!(stil(&p), &eigener);
    assert!(zu(&p));
}

#[test]
fn mitgelieferte_stile_anwenden() {
    let mut p = offen();
    let mut vorher = stil(&p).clone();
    (vorher.breite, vorher.ausrichtung) = (55, Some(Ausrichtung::Mitte));
    p.tun(Befehl::StilSetzen(vorher));
    let feste = mitgelieferte_stile();
    assert_eq!(feste.len(), 7);
    for (nr, fest) in feste.iter().enumerate() {
        warten(&mut p);
        wandern_bis(&mut p, Key::Tab, "pop:stile");
        druecken(&mut p, Key::Enter);
        let teil = format!("stil:{nr}");
        wandern_bis(&mut p, Key::ArrowDown, &teil);
        p.ruhen();
        assert!(p.lage(&teil).is_some(), "{teil} rollt ins Bild");
        druecken(&mut p, Key::Enter);
        let soll = TextStil {
            breite: 55,
            ausrichtung: Some(Ausrichtung::Mitte),
            ..fest.stil.clone()
        };
        assert_eq!(stil(&p), &soll, "{}", fest.name);
    }
}

#[test]
fn mit_namen_merken_umbenennen_und_loeschen() {
    let mut p = offen();
    wandern_bis(&mut p, Key::Tab, "pop:stile");
    druecken(&mut p, Key::Enter);
    druecken(&mut p, Key::Tab);
    assert!(hat_tastatur(&p, "stn"));
    schreiben(&mut p, "Meer");
    druecken(&mut p, Key::Enter);
    assert_eq!(stile(&p), ["Meer"]);
    assert!(zu(&p));

    // Mit der Tastatur: Menütaste, Umbenennen
    wandern_bis(&mut p, Key::Tab, "pop:stile");
    druecken(&mut p, Key::Enter);
    assert!(hat_tastatur(&p, "stil:eigen:0"), "eigene stehen oben");
    p.bild(16.0, taste(Key::F10, Modifiers::SHIFT));
    warten(&mut p);
    let menue = |teil: &str| egui::Id::unique("textstile").with(teil);
    let auf_ordner = p.ctx.memory(|m| m.has_focus(menue("stil-ordner")));
    assert!(auf_ordner);
    druecken(&mut p, Key::ArrowDown);
    druecken(&mut p, Key::Enter);
    assert!(hat_tastatur(&p, "stn"));
    schreiben(&mut p, "Strand");
    druecken(&mut p, Key::Enter);
    assert_eq!(stile(&p), ["Strand"], "der alte Name war markiert");
    assert!(!zu(&p), "zurück in der Liste");

    // Mit der Maus: Rechtsklick, Löschen
    rechtsklick(&mut p, "stil:eigen:0");
    klick(&mut p, "stil-loeschen");
    assert!(stile(&p).is_empty());
    assert!(p.lage("stil:0").is_some());
    // Mitgelieferte lassen sich nicht löschen
    rechtsklick(&mut p, "stil:0");
    assert!(p.lage("stil-ordner").is_some());
    assert!(p.lage("stil-loeschen").is_none());
    klick(&mut p, "stil-zurueck");
    assert!(p.lage("stil:0").is_some());
    // Beim nächsten Öffnen steht wieder die Liste da
    rechtsklick(&mut p, "stil:0");
    druecken(&mut p, Key::Escape);
    klick(&mut p, "pop:stile");
    assert!(p.lage("stil:0").is_some());
}

#[test]
fn stil_nur_fuer_diesen_ordner() {
    let mut p = offen();
    let (hier, fremd) = (p.aktuell(), foto(0).id);
    klick(&mut p, "pop:stile");
    rechtsklick(&mut p, "stil:1");
    klick(&mut p, "stil-ordner");
    assert!(zu(&p));
    let eigener = ordner_von(&p, &hier).stil.as_ref().unwrap();
    assert_eq!(eigener.schriftart, Schriftart::Elegant);
    assert_eq!(ordner_von(&p, &fremd).stil, None);
    assert_eq!(stil(&p).schriftart, Schriftart::Klar);
    // Die Spalte zeigt und ändert den Stil des Ordners
    klick(&mut p, "tf:#141414");
    assert_eq!(
        ordner_von(&p, &hier).stil.as_ref().unwrap().farbe,
        [0x14; 3]
    );
    assert_eq!(stil(&p).farbe, [0xff; 3]);
    klick(&mut p, "pop:stile");
    klick(&mut p, "stil:auswahl");
    assert_eq!(ordner_von(&p, &hier).stil, None);
}

#[test]
fn ausgeben_und_einlesen_fragen_nach_der_datei() {
    let mut p = offen();
    for name in ["Eins", "Zwei"] {
        p.tun(Befehl::StilMerken(name.into()));
    }
    warten(&mut p);
    klick(&mut p, "pop:stile");
    let zeilen = ["stil:eigen:1", "stil:eigen:0", "stil:0"].map(|t| p.lage(t).unwrap().top());
    assert!(zeilen.is_sorted(), "neueste zuerst");
    rechtsklick(&mut p, "stil:eigen:1");
    assert_eq!(klick(&mut p, "stil-ausgeben"), [Befehl::StilAusgeben(1)]);
    klick(&mut p, "pop:stile");
    assert!(p.lage("stil-einlesen").is_none(), "erst nach dem Rollen");
    rollen(&mut p, "stil:eigen:1");
    assert_eq!(klick(&mut p, "stil-einlesen"), [Befehl::StilEinlesen]);
    assert!(zu(&p));
}

// ---- Für alle ----

#[test]
fn vorleseprogramme_kennen_jeden_namen() {
    for (auf, teile) in [
        (
            "",
            &[
                ("pop:stile", "Stile"),
                ("pop:schriftart", "Schriftart"),
                ("tg", "Größe"),
                ("tf:#ffffff", "Weiß"),
                ("tf:#ffe3a3", "Warm"),
                ("tf:#141414", "Schwarz"),
                ("pop:farbe_tf", "Eigene Farbe wählen"),
            ][..],
        ),
        (
            "pop:schriftart",
            &[("tart:Schmal", "Schmal"), ("tgross", "Großbuchstaben")],
        ),
        (
            "pop:farbe_tf",
            &[
                ("fw:#ae8c93", "Farbe #ae8c93"),
                ("fsv", "Sättigung und Helligkeit"),
                ("fhue", "Farbton"),
                ("fhex", "Farbwert"),
            ],
        ),
        (
            "pop:stile",
            &[
                ("stil:eigen:0", "Meer"),
                ("stil:6", "Plakat"),
                ("stil-einlesen", "Einlesen …"),
                ("stn", "Name für den Stil"),
                ("stilneu", "Merken"),
            ],
        ),
    ] {
        let mut p = offen();
        p.tun(Befehl::StilMerken("Meer".into()));
        warten(&mut p);
        if !auf.is_empty() {
            klick(&mut p, auf);
        }
        for (teil, name) in teile {
            // Auch was erst nach dem Rollen zu sehen ist
            let knoten = vorgelesen(&mut p, teil).unwrap_or_else(|| panic!("{teil} fehlt"));
            assert_ne!(knoten.role(), accesskit::Role::Unknown, "{teil}");
            assert_eq!(knoten.label(), Some(*name), "{teil}");
        }
        if auf == "pop:farbe_tf" {
            let wert = |p: &mut Programm, teil| {
                let knoten = vorgelesen(p, teil).unwrap();
                knoten.value().map(str::to_owned)
            };
            let flaeche = wert(&mut p, "fsv");
            assert_eq!(flaeche.as_deref(), Some("Sättigung 0 %, Helligkeit 100 %"));
            assert_eq!(wert(&mut p, "fhue").as_deref(), Some("0°"));
        }
    }
}

#[test]
fn im_kleinsten_fenster_ist_nichts_abgeschnitten() {
    let mut p = offen();
    let lang = BenannterStil {
        name: "W".repeat(30),
        stil: TextStil::default(),
    };
    p.z.einstellungen.stile = vec![lang];
    for auf in ["pop:schriftart", "pop:farbe_tf", "pop:stile"] {
        for _ in 0..5 {
            bild(&mut p, KLEIN, vec![]);
        }
        let teile = aufgezeichnet(&p.ctx);
        let leiste = teile.iter().find(|m| m.teil.starts_with("bar unten dock"));
        let leiste = leiste.unwrap().lage;
        for teil in [
            "pop:stile",
            "pop:schriftart",
            "tg",
            "tf:#ffffff",
            "pop:farbe_tf",
        ] {
            let lage = Rect::from_center_size(ort(&p, teil), vec2(20.0, 16.0));
            assert!(leiste.contains_rect(lage), "{teil}: {lage} in {leiste}");
        }
        let hier = ort(&p, auf);
        klick_bei(&mut p, KLEIN, hier, PointerButton::Primary);
        let pop = p.lage("pop").unwrap();
        assert!(KLEIN.contains_rect(pop), "{pop}");
        let (formen, _) = bild(&mut p, KLEIN, vec![]);
        for (text, lage, gekuerzt, _) in texte(&formen) {
            if pop.contains(lage.center()) && lage.center().y > pop.top() {
                // Nur ein selbst vergebener, zu langer Name wird gekürzt
                assert!(!gekuerzt || text.starts_with("WW"), "„{text}“ ist gekürzt");
            }
        }
        bild(&mut p, KLEIN, taste(Key::Escape, Modifiers::NONE));
    }
}
