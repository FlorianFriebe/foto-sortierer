//! Untere Leiste: Knöpfe, Werkzeuge öffnen und wechseln, Bild für Bild geprüft.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod programm;

use egui::{Event, Key, Modifiers, Pos2, Rect, emath::GuiRounding as _};
use kern::{
    auswahl::{Bearbeitung, Entscheidung, Lage},
    zustand::{Werkzeug, Werkzeug::*},
};
use oberflaeche::kennung::{Merkmal, aufgezeichnet};
use programm::{MITTE, Programm, knopf, taste};

const KNOEPFE: [&str; 8] = [
    "undo", "rot:1", "format", "nein", "ja", "crop", "licht", "text",
];

fn teile(p: &Programm) -> Vec<Merkmal> {
    aufgezeichnet(&p.ctx)
}

fn leiste(p: &Programm) -> Rect {
    let teile = teile(p);
    let leiste = teile.iter().find(|m| m.teil.starts_with("bar unten dock"));
    leiste.unwrap().lage
}

/// Mitte jedes Knopfs. Beim Drücken wird er kurz kleiner, bleibt aber, wo er ist.
fn plaetze(p: &Programm) -> Vec<Pos2> {
    // „crop“ und „text“ gibt es auch anderswo
    let (teile, unten) = (teile(p), leiste(p));
    let lage = |name: &str| {
        let hier = teile
            .iter()
            .find(|m| m.teil == name && m.lage.height() > 40.0 && unten.contains_rect(m.lage));
        hier.unwrap_or_else(|| panic!("{name} fehlt"))
            .lage
            .center()
            .round_ui()
    };
    KNOEPFE.map(lage).to_vec()
}

fn druecken(p: &mut Programm, teil: &str) {
    let nr = KNOEPFE.iter().position(|k| *k == teil).unwrap();
    let ort = plaetze(p)[nr];
    p.bild(16.0, vec![Event::PointerMoved(ort)]);
    p.bild(16.0, vec![knopf(ort, true)]);
    p.bild(16.0, vec![knopf(ort, false)]);
    p.bild(16.0, vec![Event::PointerMoved(MITTE)]);
}

fn bearbeitung(p: &Programm) -> Bearbeitung {
    p.z.bearbeitung(p.auswahl(), &p.aktuell())
}

fn hoehe(werkzeug: Option<Werkzeug>) -> f32 {
    match werkzeug {
        None => 70.0,
        Some(Zuschnitt | Anpassen) => 196.0,
        Some(Text) => 254.0,
    }
}

fn name(werkzeug: Werkzeug) -> &'static str {
    match werkzeug {
        Zuschnitt => "crop",
        Anpassen => "licht",
        Text => "text",
    }
}

#[test]
fn oeffnen_und_wechseln_in_jeder_reihenfolge_ohne_sprung() {
    let alle = [None, Some(Zuschnitt), Some(Anpassen), Some(Text)];
    for von in alle {
        for nach in alle.into_iter().filter(|n| *n != von) {
            let weg = format!("{von:?} nach {nach:?}");
            let mut p = Programm::neu("aussuchen");
            if let Some(von) = von {
                druecken(&mut p, name(von));
            }
            p.ruhen();
            assert_eq!(leiste(&p).height(), hoehe(von), "{weg}");
            let fest = plaetze(&p);
            druecken(&mut p, name(nach.or(von).unwrap()));
            assert_eq!(p.z.werkzeug, nach, "{weg}");
            let richtung = (hoehe(nach) - hoehe(von)).signum();
            let mut vorher = leiste(&p);
            for bild in 0..40 {
                p.bild(16.0, vec![]);
                let jetzt = leiste(&p);
                assert_eq!(plaetze(&p), fest, "{weg}, Bild {bild}: Knöpfe stehen");
                assert_eq!((jetzt.left(), jetzt.width()), (188.0, 904.0), "{weg}");
                assert_eq!(jetzt.bottom(), vorher.bottom(), "{weg}");
                let um = jetzt.height() - vorher.height();
                assert!(um * richtung >= 0.0, "{weg}, Bild {bild}: zurück um {um}");
                assert!(um.abs() < 32.0, "{weg}, Bild {bild}: Sprung um {um}");
                vorher = jetzt;
            }
            assert_eq!(leiste(&p).height(), hoehe(nach), "{weg}");
        }
    }
}

#[test]
fn schnelles_umschalten_mitten_in_der_bewegung_springt_nicht() {
    let mut p = Programm::neu("aussuchen");
    p.ruhen();
    let mut vorher = leiste(&p).height();
    for i in 0..60 {
        let ereignisse = match i % 5 {
            0 => taste([Key::Z, Key::T, Key::L][i / 5 % 3], Modifiers::NONE),
            _ => vec![],
        };
        p.bild(16.0, ereignisse);
        let jetzt = leiste(&p).height();
        assert!((jetzt - vorher).abs() < 32.0, "Bild {i}: {vorher} {jetzt}");
        vorher = jetzt;
    }
}

#[test]
fn foto_macht_im_selben_takt_platz() {
    let mut p = Programm::neu("aussuchen");
    p.ruhen();
    druecken(&mut p, "text");
    for bild in 0..40 {
        p.bild(16.0, vec![]);
        let (foto, leiste) = (p.lage("karte").unwrap(), leiste(&p));
        let ueber = foto.bottom() - leiste.top();
        assert!(ueber <= 0.0, "Bild {bild}: {ueber} über der Leiste");
    }
}

#[test]
fn viermal_drehen_ergibt_den_anfang() {
    let mut p = Programm::neu("aussuchen");
    let anfang = bearbeitung(&p);
    for i in 1..=4 {
        druecken(&mut p, "rot:1");
        assert_eq!(bearbeitung(&p).drehung, i % 4);
    }
    assert_eq!(bearbeitung(&p), anfang);
    p.bild(16.0, taste(Key::R, Modifiers::NONE));
    assert_eq!(bearbeitung(&p).drehung, 1);
    p.bild(16.0, taste(Key::R, Modifiers::SHIFT));
    assert_eq!(bearbeitung(&p), anfang);
}

#[test]
fn knopf_zeigt_die_lage_und_wechselt_sie() {
    let mut p = Programm::neu("aussuchen");
    let steht = |p: &Programm, wort: &str| {
        let hat = |m: &Merkmal| m.text.as_ref().is_some_and(|t| t.text == wort);
        teile(p).iter().any(hat)
    };
    for (lage, wort) in [(Lage::Hochkant, "Hochkant"), (Lage::Quer, "Quer")] {
        druecken(&mut p, "format");
        assert_eq!(bearbeitung(&p).lage, lage);
        assert!(steht(&p, wort));
    }
    p.bild(16.0, taste(Key::F, Modifiers::NONE));
    p.bild(16.0, vec![]);
    assert!(steht(&p, "Ganz"));
}

#[test]
fn nein_ja_und_rueckgaengig_mit_der_maus() {
    let mut p = Programm::neu("aussuchen");
    p.z.auswahlen.iter_mut().for_each(|a| a.verlauf.clear());
    p.bild(16.0, vec![]);
    let foto = p.aktuell();
    druecken(&mut p, "undo");
    assert_eq!(p.aktuell(), foto, "gesperrt, solange es nichts gibt");
    for (teil, soll) in [("nein", Entscheidung::Nein), ("ja", Entscheidung::Ja)] {
        let foto = p.aktuell();
        druecken(&mut p, teil);
        assert_eq!(p.auswahl().entscheidung(&foto), Some(soll));
        druecken(&mut p, "undo");
        assert_eq!(p.auswahl().entscheidung(&foto), None);
        assert_eq!(p.aktuell(), foto);
    }
}

#[test]
fn namen_und_tasten_lassen_sich_abschalten() {
    let mut p = Programm::neu("aussuchen");
    let zaehlen = |p: &Programm| {
        let unten = leiste(p);
        let teile = teile(p);
        let hier = teile.iter().filter(|m| unten.contains_rect(m.lage));
        hier.fold((0, 0), |(namen, tasten), m| match m.teil.as_str() {
            "taste" => (namen, tasten + 1),
            _ if m.text.is_some() => (namen + 1, tasten),
            _ => (namen, tasten),
        })
    };
    assert_eq!(zaehlen(&p), (8, 8));
    p.z.einstellungen.aussehen.namen = false;
    p.bild(16.0, vec![]);
    assert_eq!(zaehlen(&p), (0, 8));
    p.z.einstellungen.aussehen.tasten_zeigen = false;
    p.bild(16.0, vec![]);
    assert_eq!(zaehlen(&p), (0, 0));
    assert_eq!(leiste(&p).size(), egui::vec2(904.0, 70.0));
}

#[test]
fn eigene_taste_steht_am_knopf_und_drueckt_ihn() {
    let mut p = Programm::neu("aussuchen");
    let eigene = &mut p.z.einstellungen.tasten;
    eigene.insert("ja".into(), vec!["J".into()]);
    eigene.insert("text".into(), vec!["Strg+Umschalt+T".into()]);
    p.ruhen();
    let tasten: Vec<_> = teile(&p)
        .iter()
        .filter(|m| m.teil == "taste")
        .filter_map(|m| Some(m.text.as_ref()?.text.clone()))
        .collect();
    assert_eq!(tasten, ["⌫", "R", "H", "J", "Z", "L"], "zu Langes fehlt");

    let ecken = |p: &Programm| teile(p).iter().find(|m| m.teil == "ja").unwrap().ecken;
    assert_eq!(ecken(&p), Some(27.0));
    p.bild(16.0, taste(Key::J, Modifiers::NONE));
    p.bild(16.0, vec![]);
    assert_eq!(ecken(&p), Some(20.0));
    p.bild(140.0, vec![]);
    assert_eq!(ecken(&p), Some(27.0));
}

#[test]
fn vollansicht_zeigt_nur_anpassen_und_text() {
    let mut p = Programm::neu("aussuchen");
    p.bild(16.0, taste(Key::V, Modifiers::NONE));
    p.ruhen();
    let zu_sehen = |p: &Programm| teile(p).iter().any(|m| m.teil.starts_with("bar unten"));
    assert!(!zu_sehen(&p));
    for (key, da) in [(Key::Z, false), (Key::L, true), (Key::T, true)] {
        p.bild(16.0, taste(key, Modifiers::NONE));
        p.ruhen();
        assert_eq!(zu_sehen(&p), da, "{key:?}");
    }
}
