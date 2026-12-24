//! Befunde aus dem Probelauf H1: gemeinsames Menü, Menütaste, Fokus und Abgeschnittenes.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod programm;

use egui::{Event, Id, Key, Modifiers, PointerButton, Pos2, Rect};
use kern::{
    auswahl::{AuswahlId, Rahmen},
    befehl::Befehl,
    zustand::{Ansicht, OrdnerFehler},
};
use oberflaeche::{
    kennung::{Merkmal, aufgezeichnet},
    schrift::schrift,
};
use programm::{GROESSE, Programm, knopf, taste};

const STARTMENUE: [&str; 3] = [
    "start:menue:umbenennen",
    "start:menue:vorlage",
    "start:menue:entfernen",
];
const KACHELMENUE: [&str; 6] = [
    "ordner-fotos",
    "nur",
    "export",
    "neins",
    "vorn",
    "entfernen",
];

fn programm(zustand: &str) -> Programm {
    let mut p = Programm::neu(zustand);
    p.ruhen();
    p
}

fn feld(teil: &str) -> Id {
    Id::unique(("teil", teil))
}

fn fokus(p: &Programm) -> Option<Id> {
    p.ctx.memory(|m| m.focused())
}

fn waehlen(p: &mut Programm, id: Id) {
    p.ctx.memory_mut(|m| m.request_focus(id));
    p.ruhen();
}

fn druecken(p: &mut Programm, key: Key, modifiers: Modifiers) {
    for ereignis in taste(key, modifiers) {
        p.bild(16.0, vec![ereignis]);
    }
    p.ruhen();
}

fn klick(p: &mut Programm, ort: Pos2, button: PointerButton) {
    p.bild(16.0, vec![Event::PointerMoved(ort)]);
    for pressed in [true, false] {
        p.bild(
            16.0,
            vec![Event::PointerButton {
                pos: ort,
                button,
                pressed,
                modifiers: Modifiers::NONE,
            }],
        );
    }
    p.ruhen();
}

fn klick_auf(p: &mut Programm, teil: &str) {
    let ort = p.lage(teil).unwrap_or_else(|| panic!("{teil} fehlt"));
    klick(p, ort.center(), PointerButton::Primary);
}

/// Texte, die ganz in diesem Teil liegen.
fn texte_in(p: &Programm, lage: Rect) -> Vec<Merkmal> {
    let mut teile = aufgezeichnet(&p.ctx);
    teile.retain(|m| m.text.is_some() && lage.expand(1.0).contains_rect(m.lage));
    teile
}

/// So breit wäre der Text in einer Zeile.
fn ganze_breite(p: &Programm, merkmal: &Merkmal) -> f32 {
    let text = merkmal.text.as_ref().unwrap();
    let art = schrift(text.groesse, text.schnitt);
    p.ctx.fonts_mut(|f| {
        f.layout_no_wrap(text.text.clone(), art, egui::Color32::BLACK)
            .size()
            .x
    })
}

/// Startseite und Ordnerkachel mit dem, was ihr Menü enthält.
fn beide() -> [(Programm, &'static str, Id, &'static [&'static str]); 2] {
    let start = programm("start");
    let ordner = programm("ordner-auswahl");
    let kachel = Id::unique(("kachel", &ordner.auswahl().ordner[0].pfad));
    [
        (start, "weiter:0", feld("weiter:0"), &STARTMENUE),
        (ordner, "ordner:0", kachel, &KACHELMENUE),
    ]
}

#[test]
fn beide_menues_sehen_gleich_aus_und_oeffnen_an_der_maus() {
    for (mut p, teil, _, zeilen) in beide() {
        let ort = p.lage(teil).unwrap().center();
        klick(&mut p, ort, PointerButton::Secondary);
        let feld = p.lage("pop").unwrap();
        assert_eq!(feld.width(), 260.0, "{teil}");
        assert!(GROESSE.contains_rect(feld), "{teil}: {feld:?}");
        assert!((feld.left() - ort.x).abs() < 0.6, "{teil}: {feld:?}");
        let abstand = (feld.top() - ort.y)
            .abs()
            .min((feld.bottom() - ort.y).abs());
        assert!((abstand - 6.0).abs() < 1.0, "{teil}: {feld:?} bei {ort:?}");
        let teile = aufgezeichnet(&p.ctx);
        for zeile in zeilen {
            let lage = p.lage(zeile).unwrap();
            assert!(lage.height() >= 40.0, "{zeile}");
            let hier = |art: &str| {
                let hier = |m: &&Merkmal| m.teil == art && lage.contains_rect(m.lage);
                teile.iter().find(hier).unwrap().lage.left() - lage.left()
            };
            assert!((hier("symbol") - 12.0).abs() < 0.6, "{zeile}");
            assert!((hier("text") - 40.0).abs() < 0.6, "{zeile}");
        }
    }
}

#[test]
fn beide_menues_gehorchen_denselben_tasten() {
    for (mut p, teil, bauteil, zeilen) in beide() {
        let letzte = zeilen[zeilen.len() - 1];
        for oeffner in [(Key::Menu, Modifiers::NONE), (Key::F10, Modifiers::SHIFT)] {
            waehlen(&mut p, bauteil);
            druecken(&mut p, oeffner.0, oeffner.1);
            assert_eq!(
                fokus(&p),
                Some(bauteil.with(zeilen[0])),
                "{teil}: {oeffner:?}"
            );
            let nur = Modifiers::NONE;
            for (key, modifiers, soll) in [
                (Key::ArrowDown, nur, zeilen[1]),
                (Key::ArrowUp, nur, zeilen[0]),
                (Key::ArrowUp, nur, zeilen[0]),
                (Key::End, nur, letzte),
                (Key::ArrowDown, nur, letzte),
                (Key::Home, nur, zeilen[0]),
                (Key::Tab, nur, zeilen[1]),
                (Key::End, nur, letzte),
                (Key::Tab, nur, zeilen[0]),
                (Key::Tab, Modifiers::SHIFT, letzte),
                (Key::ArrowLeft, nur, letzte),
            ] {
                druecken(&mut p, key, modifiers);
                assert_eq!(fokus(&p), Some(bauteil.with(soll)), "{teil}: {key:?}");
            }
            druecken(&mut p, Key::Escape, nur);
            assert!(p.lage(zeilen[0]).is_none(), "{teil}: Esc schließt");
            assert_eq!(fokus(&p), Some(bauteil), "{teil}: Fokus zurück");
        }
    }
}

/// Der Ring zeigt, was die Tastatur bedient. Nach einem Rechtsklick wäre er nur im Weg.
#[test]
fn mit_der_maus_geoeffnet_steht_kein_ring_im_menue() {
    let mit_ring = |p: &mut Programm| {
        let zeile = p.lage(STARTMENUE[0]).unwrap();
        let eingabe = egui::RawInput {
            screen_rect: Some(GROESSE),
            time: Some(p.ms / 1000.0),
            ..Default::default()
        };
        let mut aus = p.ctx.run_ui(eingabe, |ui| {
            drop(p.fenster.zeichnen(ui, &p.z, &p.bilder));
        });
        aus.textures_delta.clear();
        let mut formen: Vec<_> = aus.shapes.into_iter().map(|s| s.shape).collect();
        while let Some(form) = formen.pop() {
            match form {
                egui::Shape::Vec(mehr) => formen.extend(mehr),
                egui::Shape::Rect(r)
                    if r.stroke.width == 2.0
                        && r.rect.width() > 200.0
                        && zeile.contains_rect(r.rect) =>
                {
                    return true;
                }
                _ => {}
            }
        }
        false
    };
    let mut p = programm("start");
    let ort = p.lage("weiter:0").unwrap().center();
    klick(&mut p, ort, PointerButton::Secondary);
    assert!(!mit_ring(&mut p));
    druecken(&mut p, Key::ArrowUp, Modifiers::NONE);
    assert!(mit_ring(&mut p));
}

/// Von einer Karte zur nächsten: Das alte Menü geht noch zu, während das neue aufgeht.
#[test]
fn rechtsklick_nebenan_wechselt_das_menue() {
    for (mut p, _, _, zeilen) in beide() {
        let start = p.z.ansicht == Ansicht::Start;
        let orte = [0, 1, 0].map(|nr| {
            let teil = if start { "weiter" } else { "ordner" };
            let lage = p.lage(&format!("{teil}:{nr}")).unwrap();
            lage.left_top() + egui::vec2(20.0, 60.0)
        });
        for ort in orte {
            klick(&mut p, ort, PointerButton::Secondary);
            let felder = aufgezeichnet(&p.ctx);
            let felder: Vec<_> = felder.iter().filter(|m| m.teil == "pop").collect();
            assert_eq!(felder.len(), 1);
            assert!((felder[0].lage.left() - ort.x).abs() < 0.6);
            assert!(p.lage(zeilen[0]).is_some());
        }
    }
}

#[test]
fn enter_im_menue_waehlt_nur_den_punkt() {
    let mut p = programm("start");
    waehlen(&mut p, feld("weiter:1"));
    druecken(&mut p, Key::Menu, Modifiers::NONE);
    druecken(&mut p, Key::Enter, Modifiers::NONE);
    assert_eq!(fokus(&p), Some(feld("start:eingabe")));
    // Das Feld ist höher als das Menü und trotzdem ganz zu sehen
    let kasten = p.lage("pop").unwrap();
    assert!(kasten.height() < 200.0, "{kasten:?}");
    let innen = kasten.shrink(12.0);
    for teil in ["start:eingabe:abbrechen", "start:eingabe:ok"] {
        assert!(innen.contains_rect(p.lage(teil).unwrap()), "{teil}");
    }
    p.bild(16.0, vec![Event::Text("Flur".into())]);
    druecken(&mut p, Key::Enter, Modifiers::NONE);
    assert_eq!(p.z.auswahlen[1].name, "Flur");
    assert_eq!(p.z.ansicht, Ansicht::Start);
    assert_eq!(fokus(&p), Some(feld("weiter:1")));
}

/// Das Menü schließt, wenn eine andere Auswahl an die Stelle seiner Karte rückt.
#[test]
fn menue_gilt_nie_fuer_eine_andere_auswahl() {
    let mut p = programm("start");
    let ort = p.lage("weiter:0").unwrap().center();
    klick(&mut p, ort, PointerButton::Secondary);
    p.z.auswahlen.swap(0, 1);
    p.ruhen();
    assert!(p.lage(STARTMENUE[0]).is_none());
}

#[test]
fn zaehler_nicht_erreichbarer_auswahlen_ist_ganz_zu_lesen() {
    let mut p = programm("start");
    // Noch nichts entschieden, aber eine Zielmenge: Rechts steht am meisten
    for auswahl in &mut p.z.auswahlen {
        auswahl.ziel = Some(100);
        auswahl.fotos.clear();
    }
    let ordner: Vec<String> = p.z.bestand.keys().cloned().collect();
    p.z.bestand.clear();
    for pfad in ordner {
        let fehler = OrdnerFehler {
            fehlt: false,
            grund: String::new(),
        };
        p.z.nicht_erreichbar.insert(pfad, fehler);
    }
    p.ruhen();
    // Die Menütaste gilt auch auf dem Knopf „Ordner suchen“ in der Karte
    waehlen(&mut p, feld("weiter:0:suchen"));
    druecken(&mut p, Key::Menu, Modifiers::NONE);
    assert!(p.lage(STARTMENUE[0]).is_some());
    druecken(&mut p, Key::Escape, Modifiers::NONE);
    let karte = p.lage("weiter:0").unwrap();
    let texte = texte_in(&p, karte);
    let steht = |t: &str| texte.iter().any(|m| m.text.as_ref().unwrap().text == t);
    assert!(steht("0 Bilder von 100"));
    for merkmal in &texte {
        let ganz = ganze_breite(&p, merkmal);
        assert!(merkmal.lage.width() + 0.6 >= ganz, "{merkmal:?}: {ganz}");
    }
}

/// Startseite mit so vielen Auswahlen.
fn startseite(anzahl: usize) -> Programm {
    let mut p = programm("start");
    let muster = p.z.auswahlen[0].clone();
    p.z.auswahlen = (0..anzahl)
        .map(|nr| {
            let mut auswahl = muster.clone();
            auswahl.id = AuswahlId(format!("a{nr}"));
            auswahl.name = format!("Auswahl {nr}");
            auswahl
        })
        .collect();
    p.ruhen();
    p
}

fn entfernen(p: &mut Programm, nr: usize, mit_maus: bool) {
    let karte = format!("weiter:{nr}");
    if mit_maus {
        let ort = p.lage(&karte).unwrap().center();
        klick(p, ort, PointerButton::Secondary);
        klick_auf(p, "start:menue:entfernen");
    } else {
        waehlen(p, feld(&karte));
        druecken(p, Key::Menu, Modifiers::NONE);
        druecken(p, Key::End, Modifiers::NONE);
        druecken(p, Key::Enter, Modifiers::NONE);
    }
}

#[test]
fn nach_dem_entfernen_liegt_der_fokus_auf_der_naechsten_karte() {
    for mit_maus in [false, true] {
        let mut p = startseite(3);
        entfernen(&mut p, 1, mit_maus);
        assert_eq!(p.z.auswahlen[1].name, "Auswahl 2");
        assert_eq!(fokus(&p), Some(feld("weiter:1")));
        // Hinter der letzten kommt keine mehr, dann ist es die davor
        entfernen(&mut p, 1, mit_maus);
        assert_eq!(fokus(&p), Some(feld("weiter:0")));
        entfernen(&mut p, 0, mit_maus);
        assert!(p.z.auswahlen.is_empty());
        assert_eq!(fokus(&p), Some(feld("neu")));

        for (nr, name) in [(0, "Auswahl 0"), (1, "Auswahl 2"), (1, "Auswahl 1")] {
            druecken(&mut p, Key::Backspace, Modifiers::NONE);
            assert_eq!(p.z.auswahlen[nr].name, name);
            assert_eq!(fokus(&p), Some(feld(&format!("weiter:{nr}"))), "{name}");
        }
        assert_eq!(p.z.ansicht, Ansicht::Start);
    }
}

/// Mit acht Karten klappt die Startseite zu. Die neunte muss trotzdem wieder zu sehen sein.
#[test]
fn zurueckgeholte_neunte_karte_ist_zu_sehen() {
    let mut p = startseite(9);
    waehlen(&mut p, feld("start:alle"));
    druecken(&mut p, Key::Enter, Modifiers::NONE);
    entfernen(&mut p, 8, false);
    assert_eq!(fokus(&p), Some(feld("weiter:7")));
    druecken(&mut p, Key::Backspace, Modifiers::NONE);
    assert_eq!(fokus(&p), Some(feld("weiter:8")));
    assert!(GROESSE.contains_rect(p.lage("weiter:8").unwrap()));
}

#[test]
fn langer_name_eines_eigenen_rahmens_bricht_um() {
    let mut p = programm("ordner-auswahl");
    let ort = p.lage("gtab:bild").unwrap().center();
    p.bild(16.0, vec![Event::PointerMoved(ort)]);
    p.bild(16.0, vec![knopf(ort, true)]);
    p.bild(16.0, vec![knopf(ort, false)]);
    p.ruhen();
    let name = "Bilderrahmen von Oma";
    p.tun(Befehl::RahmenMerken(Rahmen::neu("Bad", 1500, 900)));
    p.ruhen();
    assert_eq!(
        p.lage("prf:5").unwrap().height(),
        56.0,
        "kurz bleibt es flach"
    );
    p.tun(Befehl::RahmenMerken(Rahmen::neu(name, 1500, 1080)));
    p.ruhen();

    let karte = p.lage("prf:6").unwrap();
    let texte = texte_in(&p, karte);
    let hier = texte
        .iter()
        .find(|m| m.text.as_ref().unwrap().text == name)
        .unwrap();
    assert!((hier.lage.height() - 2.0 * 18.2).abs() < 0.6, "{hier:?}");
    assert!(ganze_breite(&p, hier) > hier.lage.width());
    // Das Kreuz selbst beginnt 8 Punkte weiter innen als sein Knopf
    let kreuz = p.lage("rfweg:6").unwrap();
    assert!(hier.lage.right() <= kreuz.left() + 8.0);
    // Die Erklärung steht darunter und noch in der Karte
    let masse = texte
        .iter()
        .find(|m| m.text.as_ref().unwrap().text == "1500 × 1080")
        .unwrap();
    assert!(masse.lage.top() >= hier.lage.bottom() - 0.6);
    assert!(karte.height() > 56.0);
    // „Eigener“ daneben ist gleich hoch
    assert_eq!(p.lage("rfneu").unwrap().height(), karte.height());

    // Kein Wort bricht mitten durch, wenn es ganz in die Zeile passt
    p.tun(Befehl::RahmenMerken(Rahmen::neu(
        "Bilderrahmen",
        1500,
        1200,
    )));
    p.ruhen();
    let ganz = texte_in(&p, p.lage("prf:7").unwrap());
    let ganz = ganz
        .iter()
        .find(|m| m.text.as_ref().unwrap().text == "Bilderrahmen");
    assert!((ganz.unwrap().lage.height() - 18.2).abs() < 0.6);
}
