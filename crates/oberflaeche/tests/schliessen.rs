//! Nachfrage, wenn sich der letzte Stand beim Schließen nicht sichern lässt (H1, Befund 3).
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod programm;

use egui::{Id, Key, Modifiers, Pos2, pos2};
use oberflaeche::{
    kennung::aufgezeichnet,
    schliessen::{Anlass, Antwort},
};
use programm::{Programm, knopf, taste};

const GRUND: &str = "Der Stand lässt sich nicht sichern: Zugriff verweigert";

fn gefragt() -> Programm {
    let mut p = Programm::neu("aussuchen");
    p.ruhen();
    p.fenster.schliessen_nachfragen(Anlass::Stand(GRUND.into()));
    p.bild(16.0, vec![]);
    p.bild(16.0, vec![]);
    p
}

fn druecken(p: &mut Programm, key: Key) {
    for ereignis in taste(key, Modifiers::NONE) {
        p.bild(16.0, vec![ereignis]);
    }
}

fn klick(p: &mut Programm, ort: Pos2) {
    p.bild(16.0, vec![egui::Event::PointerMoved(ort)]);
    p.bild(16.0, vec![knopf(ort, true)]);
    p.bild(16.0, vec![knopf(ort, false)]);
}

#[test]
fn nachfrage_nennt_grund_und_beide_wege() {
    let mut p = gefragt();
    let texte: Vec<_> = aufgezeichnet(&p.ctx)
        .into_iter()
        .map(|m| format!("{m:?}"))
        .collect();
    for text in [
        "nicht gesichert",
        GRUND,
        "Noch einmal",
        "Trotzdem schließen",
    ] {
        assert!(texte.iter().any(|t| t.contains(text)), "{text}");
    }
    for (teil, antwort) in [
        ("schliessen:nochmal", Antwort::NochEinmal),
        ("schliessen:trotzdem", Antwort::TrotzdemSchliessen),
    ] {
        let ort = p.lage(teil).unwrap().center();
        klick(&mut p, ort);
        assert_eq!(p.fenster.schliessen_antwort(), Some(antwort));
        assert_eq!(p.fenster.schliessen_antwort(), None, "nur einmal");
        p.bild(16.0, vec![]);
        assert!(p.lage(teil).is_none());
        p.fenster.schliessen_nachfragen(Anlass::Stand(GRUND.into()));
        p.bild(16.0, vec![]);
        p.bild(16.0, vec![]);
    }
}

#[test]
fn tasten_wirken_nur_auf_die_nachfrage() {
    let mut p = gefragt();
    let (vorher, foto) = (p.entschieden(), p.aktuell());
    for key in [Key::D, Key::A, Key::ArrowRight, Key::ArrowLeft, Key::V] {
        druecken(&mut p, key);
    }
    klick(&mut p, pos2(640.0, 700.0));
    assert_eq!((p.entschieden(), p.aktuell()), (vorher, foto));
    assert!(!p.z.vollansicht);
    // Daneben geklickt heißt: Das Fenster bleibt offen, und alles geht wieder.
    assert_eq!(p.fenster.schliessen_antwort(), None);
    p.bild(16.0, vec![]);
    assert!(p.lage("schliessen").is_none());
    druecken(&mut p, Key::D);
    assert_eq!(p.entschieden().len(), 1);
}

#[test]
fn eingabetaste_versucht_es_noch_einmal_und_esc_bleibt() {
    let mut p = gefragt();
    let fokus = p.ctx.memory(|m| m.focused());
    assert_eq!(fokus, Some(Id::unique(("teil", "schliessen:nochmal"))));
    druecken(&mut p, Key::Enter);
    assert_eq!(p.fenster.schliessen_antwort(), Some(Antwort::NochEinmal));

    let mut p = gefragt();
    druecken(&mut p, Key::Escape);
    assert_eq!(p.fenster.schliessen_antwort(), None);
    p.bild(16.0, vec![]);
    assert!(p.lage("schliessen").is_none());
}

/// Gegenprüfung zu #116: Dieselbe Nachfrage, solange noch Bilder kopiert werden.
#[test]
fn laufender_export_fragt_nach_und_nur_solange_er_laeuft() {
    let export = |p: &Programm| kern::zustand::Export {
        auswahl: p.z.aktiv().unwrap().id.clone(),
        fotos: vec![p.aktuell(); 3],
        ort: "D:\\Rahmen".into(),
        fertig: 1,
        wartet: false,
        bricht_ab: false,
    };
    let fragen = |p: &mut Programm| {
        p.fenster.schliessen_nachfragen(Anlass::Export);
        p.bild(16.0, vec![]);
        p.bild(16.0, vec![]);
    };
    let mut p = Programm::neu("aussuchen");
    p.ruhen();
    p.z.export = Some(export(&p));
    fragen(&mut p);
    let texte = format!("{:?}", aufgezeichnet(&p.ctx));
    for text in [
        "Der Export läuft noch",
        "Weiter exportieren",
        "Trotzdem schließen",
    ] {
        assert!(texte.contains(text), "{text}");
    }
    // Die Eingabetaste nimmt den Weg, bei dem nichts fehlt.
    druecken(&mut p, Key::Enter);
    assert_eq!(
        p.fenster.schliessen_antwort(),
        Some(Antwort::WeiterExportieren)
    );
    fragen(&mut p);
    let ort = p.lage("schliessen:trotzdem").unwrap().center();
    klick(&mut p, ort);
    assert_eq!(
        p.fenster.schliessen_antwort(),
        Some(Antwort::ExportAbbrechen)
    );
    // Inzwischen ist alles kopiert.
    fragen(&mut p);
    assert!(p.lage("schliessen").is_some());
    p.z.export = None;
    p.bild(16.0, vec![]);
    p.bild(16.0, vec![]);
    assert!(p.lage("schliessen").is_none());
    assert_eq!(p.fenster.schliessen_antwort(), None);
}
