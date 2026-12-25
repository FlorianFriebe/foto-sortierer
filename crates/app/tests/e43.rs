//! Vorlagen und Vorgaben für neue Auswahlen (E43) mit echten Dateien und Neustart.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen
#![allow(clippy::disallowed_methods)] // ändert nur Dateien in einem Ordner, der danach verschwindet

mod programm;

use std::fs;

use eframe::egui::Key;
use kern::{
    auswahl::{Ablauf, Auswahl, Baustein, Rahmen, TextTeil},
    befehl::Befehl,
    zustand::{Ansicht, Bereich},
};
use programm::Test;

trait E43 {
    fn pfad(&self, name: &str) -> String;
    fn befehl(&mut self, befehl: Befehl);
    fn benannt(&mut self, name: &str);
    fn von(&self, name: &str) -> &Auswahl;
    fn einst(&self) -> &kern::einstellungen::Einstellungen;
}

impl E43 for Test {
    fn pfad(&self, name: &str) -> String {
        let ort = self.ordner.path().join(name);
        ort.to_string_lossy().into_owned()
    }

    fn befehl(&mut self, befehl: Befehl) {
        self.h.state_mut().as_mut().unwrap().befehl(befehl);
        self.ruhen();
    }

    /// Name im offenen Feld eintippen und mit Enter bestätigen
    fn benannt(&mut self, name: &str) {
        self.tippen(name);
        self.taste(Key::Enter);
        self.ruhen();
    }

    fn von(&self, name: &str) -> &Auswahl {
        self.z().auswahlen.iter().find(|a| a.name == name).unwrap()
    }

    fn einst(&self) -> &kern::einstellungen::Einstellungen {
        &self.z().einstellungen
    }
}

/// Einmal für Oma einstellen, merken, neu starten: Die nächste Auswahl ist mit zwei Klicks genauso
/// eingestellt, und ihr fertiges Bild hat Omas Maße und liegt in Omas Ordner.
#[test]
fn vorlage_merken_neu_starten_anwenden_und_fertige_bilder() {
    let mut t = Test::mit_messfotos("e43-vorlage");
    let originale = t.originale();
    let oma = t.pfad("Oma");
    t.befehl(Befehl::NameSetzen("Oma".into()));
    t.befehl(Befehl::TextTeilTippen(TextTeil::Datum));
    t.befehl(Befehl::AnsichtOeffnen(Ansicht::Ordner));
    t.befehl(Befehl::RahmenSetzen(Rahmen::neu("Omas Rahmen", 800, 600)));
    t.befehl(Befehl::ZielordnerSetzen(oma.clone()));
    let mut ablage = t.a().ablage.clone();
    (ablage.qualitaet, ablage.getrennt) = (60, false);
    ablage.name.teile = vec![Baustein::EigenerName, Baustein::Originalname];
    ablage.name.text = "Oma".into();
    t.befehl(Befehl::AblageSetzen(ablage));
    t.befehl(Befehl::ZielmengeSetzen(2));
    t.befehl(Befehl::ZielmengeAn(true));
    t.klick("gtab:auswahl");
    t.klick("pvorl");
    t.schuss_jetzt("merken");
    t.benannt("Für Oma");
    let soll = t.a().clone();
    assert!(soll.text.an);

    t.neu_starten_mit(|| {});
    assert_eq!(t.einst().vorlagen.len(), 1);
    t.bis("Ordner gelesen", |t| t.sichtbar("0 von 3 entschieden"));
    // Ohne „Wie zuletzt“ kommt alles aus der Vorlage
    t.befehl(Befehl::EinstellungenOeffnen(Bereich::NeueAuswahlen));
    t.klick("szul");
    t.klick("stdort");
    t.schuss_jetzt("einstellungen");
    t.taste(Key::Escape);
    t.klick("neu");
    let vorgabe = t.pfad("Bilderrahmen");
    assert_eq!(t.a().ablage.ort, vorgabe);
    assert_eq!(t.a().rahmen, Rahmen::default());
    t.klick("pop:dazu");
    t.gelesen();
    t.klick("Keine");
    t.schuss_jetzt("liste");
    t.klick("vorl:0");
    let neu = t.a();
    assert_eq!(neu.vorgaben(), soll.vorgaben());
    assert_eq!((&neu.text, neu.ziel), (&soll.text, Some(2)));
    assert_ne!(neu.name, soll.name);
    t.schuss_jetzt("angewendet");
    t.klick("los");
    assert_eq!(t.z().ansicht, Ansicht::Aussuchen);
    t.geladen();
    t.taste(Key::ArrowRight);
    let bild = t.ordner.path().join("Oma").join("Oma_IMG_1.jpg");
    t.bis("fertiges Bild", |_| bild.exists());
    let groesse = image::image_dimensions(&bild).unwrap();
    assert_eq!(groesse, (800, 600));
    assert_eq!(t.originale(), originale);
}

/// Umbenennen, ersetzen, entfernen: Was mit der Vorlage begonnen ist, bleibt auch auf der Platte.
#[test]
fn bestehende_auswahlen_bleiben_auch_nach_dem_neustart() {
    let mut t = Test::mit_messfotos("e43-ruhe");
    t.befehl(Befehl::NameSetzen("Eins".into()));
    t.befehl(Befehl::AnsichtOeffnen(Ansicht::Ordner));
    t.befehl(Befehl::RahmenSetzen(Rahmen::neu("", 1000, 700)));
    t.klick("gtab:auswahl");
    t.klick("pvorl");
    t.benannt("Oma");
    t.neu_starten_mit(|| {});
    let stand = |t: &Test| {
        let datei = format!("{}.json", t.von("Eins").id.0);
        let ordner = t.ordner.path().join("Programm").join("auswahlen");
        fs::read(ordner.join(datei)).unwrap()
    };
    let eins = (t.von("Eins").vorgaben(), stand(&t));

    t.klick("neu");
    t.befehl(Befehl::RahmenSetzen(Rahmen::neu("4K", 3840, 2160)));
    t.befehl(Befehl::AblaufSetzen(Ablauf::Nacheinander));
    t.klick("Keine");
    t.klick("vorl-merken");
    t.benannt("Oma");
    assert_eq!(t.einst().vorlagen[0].vorgaben.rahmen.breite, 3840);
    t.befehl(Befehl::VorlageUmbenennen(0, "Groß".into()));
    t.neu_starten_mit(|| {});
    let v = &t.einst().vorlagen;
    assert_eq!((v.len(), v[0].name.as_str()), (1, "Groß"));
    assert_eq!(v[0].vorgaben.ablauf, Ablauf::Nacheinander);
    assert_eq!((t.von("Eins").vorgaben(), stand(&t)), eins);
    t.befehl(Befehl::VorlageEntfernen(0));
    t.neu_starten_mit(|| {});
    assert!(t.einst().vorlagen.is_empty());
    assert_eq!((t.von("Eins").vorgaben(), stand(&t)), eins);
}

/// Schalter, Zielordner und eigene Rahmen sind nach dem Neustart noch da. Eine Datei von früher
/// kennt davon nichts und lädt trotzdem.
#[test]
fn vorgaben_ueberstehen_den_neustart_und_alte_dateien_laden() {
    let mut t = Test::mit_messfotos("e43-vorgaben");
    t.befehl(Befehl::NeueAuswahl);
    for (name, breite) in [("Oma", 1024), ("Flur", 1000)] {
        t.befehl(Befehl::RahmenMerken(Rahmen::neu(name, breite, 768)));
    }
    t.befehl(Befehl::VorlageMerken(None, "Flur".into()));
    t.befehl(Befehl::Startseite);
    t.befehl(Befehl::EinstellungenOeffnen(Bereich::NeueAuswahlen));
    for teil in ["szul", "stdort", "erfweg:0"] {
        t.tab(teil);
    }
    t.schuss_jetzt("geaendert");
    t.neu_starten_mit(|| {});
    let e = t.einst();
    assert!(!e.wie_zuletzt);
    assert_eq!(e.zielordner, t.pfad("Bilderrahmen"));
    assert_eq!(e.rahmen, [Rahmen::neu("Flur", 1000, 768)]);

    let datei = t.ordner.path().join("Programm").join("einstellungen.json");
    t.neu_starten_mit(|| {
        let text = fs::read(&datei).unwrap();
        let mut json: serde_json::Value = serde_json::from_slice(&text).unwrap();
        for feld in ["wie_zuletzt", "zielordner", "rahmen"] {
            json.as_object_mut().unwrap().remove(feld).unwrap();
        }
        let vorlage = json["vorlagen"][0].as_object_mut().unwrap();
        for feld in ["text", "ziel", "ziel_zuletzt"] {
            vorlage.remove(feld).unwrap();
        }
        fs::write(&datei, serde_json::to_vec(&json).unwrap()).unwrap();
    });
    let e = t.einst();
    assert!(e.wie_zuletzt && e.zielordner.is_empty() && e.rahmen.is_empty());
    assert_eq!(e.vorlagen[0].name, "Flur");
    assert_eq!(e.vorlagen[0].vorgaben.rahmen.breite, 1000);
    assert_eq!(e.vorlagen[0].text, None);
    let hinweise = format!("{:?}", t.p().hinweise);
    assert!(!hinweise.contains("Fehler"), "{hinweise}");
}
