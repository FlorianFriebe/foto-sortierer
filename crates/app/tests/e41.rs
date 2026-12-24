//! Eigene Tasten im ganzen Programm (E41): vergeben, benutzen, tauschen, neu starten, Standard.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen
#![allow(clippy::disallowed_methods)] // ändert nur Dateien in einem Ordner, der danach verschwindet

mod programm;

use std::fs;

use eframe::egui::Key;
use kern::zustand::{Bereich, Werkzeug};
use programm::Test;

trait E41 {
    fn seite(&mut self);
    fn vergeben(&mut self, teil: &str, key: Key);
    fn offen(&self) -> usize;
}

impl E41 for Test {
    fn seite(&mut self) {
        self.taste(Key::F1);
        assert_eq!(self.z().einstellungen_offen, Some(Bereich::Tasten));
        self.schuss("tasten-uebersicht");
        self.klick("tastenaendern");
    }

    fn vergeben(&mut self, teil: &str, key: Key) {
        self.klick(teil);
        assert!(self.sichtbar("Taste drücken …"));
        self.schuss("tasten-warten");
        self.taste(key);
        assert!(!self.sichtbar("Taste drücken …"));
    }

    fn offen(&self) -> usize {
        self.z().zahlen(self.a()).offen
    }
}

#[test]
fn eigene_tasten_wirken_und_ueberstehen_den_neustart() {
    let mut t = Test::mit_messfotos("e41");
    let originale = t.originale();
    t.seite();
    t.schuss("tasten-aendern");

    // Umbelegen, dann eine Taste nehmen, die schon jemand hat
    t.vergeben("tas:ja:1", Key::J);
    t.vergeben("tas:nein:1", Key::V);
    assert!(t.sichtbar("V war bei „Vollansicht“. Dort gilt jetzt ←."));
    t.schuss("tasten-getauscht");
    let tasten = t.z().einstellungen.tasten.clone();
    assert_eq!(tasten["ja"], ["J", "D"]);
    assert_eq!(tasten["nein"], ["V", "A"]);
    assert_eq!(tasten["vollansicht"], ["←"]);
    assert_eq!(
        (t.ja(), t.offen()),
        (0, 3),
        "beim Vergeben geschieht nichts"
    );
    t.taste(Key::Escape);
    assert_eq!(t.z().einstellungen_offen, None);
    t.schuss("neue-tasten-am-knopf");

    // Benutzen: → entscheidet nicht mehr, J und V schon
    t.taste(Key::ArrowRight);
    assert_eq!((t.ja(), t.offen()), (0, 3));
    t.taste(Key::J);
    assert_eq!((t.ja(), t.offen()), (1, 2));
    t.geladen();
    t.taste(Key::V);
    assert_eq!((t.ja(), t.offen()), (1, 1));
    t.geladen();
    t.taste(Key::ArrowLeft);
    assert!(t.z().vollansicht);
    assert!(t.sichtbar("Nur dein Foto. Esc oder ← bringt dich zurück."));
    t.taste(Key::ArrowLeft);
    assert!(!t.z().vollansicht);
    t.taste(Key::Backspace);
    t.taste(Key::Backspace);
    assert_eq!((t.ja(), t.offen()), (0, 3));

    // Neustart
    t.neu_starten();
    assert_eq!(t.z().einstellungen.tasten, tasten);
    t.taste(Key::J);
    assert_eq!((t.ja(), t.offen()), (1, 2));
    t.geladen();

    // Standard gilt sofort und auch nach dem nächsten Neustart
    t.seite();
    t.klick("tastenstandard");
    assert!(t.z().einstellungen.tasten.is_empty());
    t.taste(Key::Escape);
    t.taste(Key::ArrowRight);
    assert_eq!((t.ja(), t.offen()), (2, 1));
    t.geladen();
    t.neu_starten();
    assert!(t.z().einstellungen.tasten.is_empty());
    t.taste(Key::V);
    assert!(t.z().vollansicht);

    // Einstellungen von früher, als es noch keine eigenen Tasten gab
    let ordner = t.ordner.path().join("Programm");
    t.neu_starten_mit(|| {
        let datei = ordner.join("einstellungen.json");
        let mut json: serde_json::Value =
            serde_json::from_slice(&fs::read(&datei).unwrap()).unwrap();
        assert!(json.as_object_mut().unwrap().remove("tasten").is_some());
        fs::write(&datei, serde_json::to_vec(&json).unwrap()).unwrap();
    });
    t.bis("Ordner gelesen", |t| t.sichtbar("2 von 3 entschieden"));
    t.weitermachen("2 von 3 entschieden");
    t.geladen();
    t.taste(Key::Z);
    assert_eq!(t.z().werkzeug, Some(Werkzeug::Zuschnitt));
    assert!(
        t.p()
            .hinweise
            .iter()
            .all(|h| !format!("{h:?}").contains("Fehler"))
    );
    assert_eq!(t.originale(), originale);
}
