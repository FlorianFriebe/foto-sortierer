//! Vorlagen in der Karte und die Einstellungen „Neue Auswahlen“ (E43), mit Maus und Tastatur.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod programm;
#[path = "referenz/vorlage.rs"]
mod vorlage;

use egui::{Event, Key, PointerButton, Rect, vec2};
use kern::{
    auswahl::{Ablauf, Rahmen, TextEinst},
    befehl::{Auftrag, Befehl, Hinweis},
    einstellungen::Vorlage,
    zustand::Bereich,
};
use programm::uebersicht::{KLEIN, OHNE, Test, UMSCHALT};

trait E43 {
    fn vorlagen(&self) -> &[Vorlage];
    fn namen(&self) -> Vec<&str>;
    fn tippen(&mut self, text: &str);
    fn merken(&mut self, name: &str);
    fn rechtsklick(&mut self, teil: &str);
    fn gezeigt(&self) -> String;
    fn hinweis(&self) -> Option<&Hinweis>;
    fn neue(&mut self);
}

impl E43 for Test {
    fn vorlagen(&self) -> &[Vorlage] {
        &self.p.z.einstellungen.vorlagen
    }

    fn namen(&self) -> Vec<&str> {
        self.vorlagen().iter().map(|v| v.name.as_str()).collect()
    }

    fn tippen(&mut self, text: &str) {
        self.bild(OHNE, vec![Event::Text(text.into())]);
        self.bild(OHNE, vec![]);
    }

    fn merken(&mut self, name: &str) {
        self.klick("pvorl");
        if !self.vorlagen().is_empty() {
            self.klick("vorl-merken");
        }
        assert_eq!(self.gewaehlt().0, "vorl-feld", "gleich zum Tippen bereit");
        self.tippen(name);
        self.klick("vorl-neu");
    }

    fn rechtsklick(&mut self, teil: &str) {
        let ort = self.lage(teil).center();
        self.druecken(ort, PointerButton::Secondary, OHNE);
        self.ruhen();
    }

    /// Was in der Liste „Vorlage“ steht
    fn gezeigt(&self) -> String {
        let baum = self.vorgelesen.as_ref().unwrap();
        let mut knoten = baum.nodes.iter().map(|(_, k)| k);
        let liste = knoten.find(|k| k.author_id() == Some("pvorl")).unwrap();
        assert_eq!(liste.label(), Some("Vorlage"));
        liste.value().unwrap().to_owned()
    }

    fn hinweis(&self) -> Option<&Hinweis> {
        self.auftraege.iter().rev().find_map(|a| match a {
            Auftrag::Hinweis(h) => Some(h),
            _ => None,
        })
    }

    fn neue(&mut self) {
        self.tun(Befehl::EinstellungenOeffnen(Bereich::NeueAuswahlen));
        self.ruhen();
    }
}

fn oma() -> Rahmen {
    Rahmen::neu("8 Zoll", 1024, 768)
}

/// Eine neue Auswahl, dazu zwei Vorlagen: „Oma“ und „Flur“. Eingestellt ist „Flur“.
fn mit_zweien() -> Test {
    let mut t = Test::neu("ordner-auswahl");
    t.tun(Befehl::RahmenSetzen(oma()));
    t.tun(Befehl::ZielordnerSetzen("E:\\Rahmen\\Oma".into()));
    t.tun(Befehl::ZielmengeAn(true));
    t.ruhen();
    t.merken("Oma");
    t.tun(Befehl::RahmenSetzen(Rahmen::neu("", 1000, 900)));
    t.tun(Befehl::AblaufSetzen(Ablauf::Nacheinander));
    t.tun(Befehl::ZielmengeAn(false));
    t.merken("Flur");
    assert_eq!(t.namen(), ["Oma", "Flur"]);
    t
}

#[test]
fn merken_anwenden_umbenennen_entfernen_mit_der_maus() {
    let mut t = Test::neu("ordner-auswahl");
    assert!(t.steht_da("Als Vorlage merken"));
    t.klick("pvorl");
    assert!(t.steht_da(
        "Merkt alles, was du für diese Auswahl eingestellt hast, nur nicht ihre Ordner."
    ));
    t.taste(Key::Escape, OHNE);
    t.ruhen();
    assert!(t.p.lage("vorl-neu").is_none());
    assert!(t.vorlagen().is_empty());

    let mut t = mit_zweien();
    assert_eq!(t.hinweis(), Some(&Hinweis::Gemerkt("Flur".into())));
    assert_eq!(t.gezeigt(), "Flur");
    let ordner = t.p.auswahl().ordner.clone();
    t.klick("pvorl");
    assert!(t.steht_da("8 Zoll, nach „Oma“"));
    assert!(t.steht_da("1000 × 900, nach „Oma“"));
    t.klick("vorl:0");
    assert_eq!(
        t.hinweis(),
        Some(&Hinweis::VorlageUebernommen("Oma".into()))
    );
    let a = t.p.auswahl();
    assert_eq!((&a.rahmen, a.ablauf), (&oma(), Ablauf::Zusammen));
    assert!(a.ziel.is_some());
    assert_eq!(a.ordner, ordner);
    assert_eq!(t.gezeigt(), "Oma");
    // Die gewählte noch einmal ändert nichts
    let vorher = t.auftraege.len();
    t.klick("pvorl");
    t.klick("vorl:0");
    assert_eq!(t.auftraege.len(), vorher);
    // Weicht etwas ab, gilt keine mehr
    t.klick("plauf:nacheinander");
    assert_eq!(t.gezeigt(), "Keine");

    let a = t.p.auswahl().clone();
    t.klick("pvorl");
    t.rechtsklick("vorl:0");
    t.klick("vorl-umbenennen");
    assert_eq!(t.gewaehlt().0, "vorl-feld");
    t.tippen("Omas Küche");
    t.klick("vorl-name");
    assert_eq!(t.namen(), ["Omas Küche", "Flur"]);
    // Danach steht die Liste wieder da
    t.rechtsklick("vorl:0");
    t.klick("vorl-zurueck");
    t.rechtsklick("vorl:0");
    t.klick("vorl-entfernen");
    assert_eq!(t.namen(), ["Flur"]);
    t.rechtsklick("vorl:0");
    t.klick("vorl-entfernen");
    assert_eq!(t.hinweis(), Some(&Hinweis::VorlageEntfernt("Flur".into())));
    assert!(t.vorlagen().is_empty());
    assert!(t.p.lage("vorl-merken").is_none(), "nichts bleibt offen");
    assert!(t.steht_da("Als Vorlage merken"));
    assert_eq!(*t.p.auswahl(), a, "die Auswahl bleibt, wie sie ist");
}

#[test]
fn gleicher_name_sagt_dass_er_ersetzt() {
    let mut t = mit_zweien();
    t.klick("pvorl");
    t.klick("vorl-merken");
    let knopf = t.lage("vorl-neu");
    t.tippen("Om");
    assert!(t.steht_da("Merken"));
    t.tippen("a");
    assert!(t.steht_da("Ersetzen"));
    assert!(t.steht_da("Die Vorlage gibt es schon, sie wird ersetzt."));
    assert_eq!(t.lage("vorl-neu").top(), knopf.top(), "springt nicht");
    t.taste(Key::Enter, OHNE);
    t.ruhen();
    assert_eq!(t.namen(), ["Oma", "Flur"]);
    assert_eq!(t.vorlagen()[0].vorgaben, t.vorlagen()[1].vorgaben);
}

#[test]
fn alles_geht_mit_der_tastatur() {
    let mut t = Test::neu("ordner-auswahl");
    t.tab_bis("pvorl");
    assert_eq!(t.gewaehlt().1, "Als Vorlage merken");
    t.taste(Key::Enter, OHNE);
    t.ruhen();
    t.tippen("Oma");
    t.taste(Key::Enter, OHNE);
    t.ruhen();
    assert_eq!(t.namen(), ["Oma"]);
    assert_eq!(t.gewaehlt().0, "pvorl", "die Tastatur bleibt hier");
    t.tun(Befehl::RahmenSetzen(oma()));
    t.ruhen();
    // Zeile mit der Vorlage, darunter „Als Vorlage merken“
    t.taste(Key::Enter, OHNE);
    t.ruhen();
    assert_eq!(t.gewaehlt(), ("vorl:0".into(), "Oma".into()));
    t.taste(Key::ArrowDown, OHNE);
    assert_eq!(t.gewaehlt().0, "vorl-merken");
    t.taste(Key::ArrowUp, OHNE);
    t.taste(Key::Enter, OHNE);
    t.ruhen();
    assert_eq!(t.p.auswahl().rahmen, Rahmen::default());
    assert_eq!(t.gewaehlt().0, "pvorl");

    t.taste(Key::Enter, OHNE);
    t.ruhen();
    t.taste(Key::F10, UMSCHALT);
    t.ruhen();
    assert_eq!(t.gewaehlt().0, "vorl-umbenennen");
    t.taste(Key::Enter, OHNE);
    t.ruhen();
    t.tippen("Flur");
    t.taste(Key::Enter, OHNE);
    t.ruhen();
    assert_eq!(t.namen(), ["Flur"]);
    assert_eq!(t.gewaehlt().0, "vorl:0");
    t.taste(Key::F10, UMSCHALT);
    t.ruhen();
    t.taste(Key::ArrowDown, OHNE);
    assert_eq!(t.gewaehlt().0, "vorl-entfernen");
    t.taste(Key::Enter, OHNE);
    t.ruhen();
    assert!(t.vorlagen().is_empty());
    assert_eq!(t.gewaehlt().0, "pvorl");
    assert!(
        t.p.z.entwurf.is_some(),
        "nichts davon hat das Aussuchen gestartet"
    );
}

/// Die Zeile für die Vorlage schiebt nur nach unten, was unter dem Namen steht. Deshalb darf die
/// Lage in `ausnahmen/e43.toml` abweichen, und hier steht, um wie viel genau.
#[test]
fn unter_dem_namen_rueckt_alles_um_genau_eine_zeile() {
    const UM: f32 = 34.0 + 20.0;
    let mut t = Test::neu("ordner-auswahl");
    let soll = vorlage::lesen("ordner-auswahl", "hell").unwrap();
    let soll = |teil: &str| soll.teile.iter().find(|m| m.teil == teil).unwrap().lage;
    let nah = |ist: Rect, soll: Rect, teil: &str| {
        let weg = (ist.min - soll.min).abs().max((ist.max - soll.max).abs());
        assert!(weg.max_elem() <= 2.0, "{teil}: {ist:?} statt {soll:?}");
    };
    for teil in ["tabs2", "pname"] {
        nah(t.lage(teil), soll(teil), teil);
    }
    for teil in ["plauf:zusammen", "plauf:nacheinander", "pziel", "los"] {
        nah(t.lage(teil), soll(teil).translate(vec2(0.0, UM)), teil);
    }
    let mut karte = soll("karteR");
    karte.max.y += UM;
    nah(t.lage("karteR"), karte, "karteR");
    let (name, feld) = (t.lage("pname"), t.lage("pvorl"));
    assert_eq!((feld.top() - name.bottom(), feld.height()), (20.0, 34.0));
    assert_eq!(feld.right(), name.right());

    // Auch im kleinen Fenster und mit einem langen Namen bleibt alles in der Karte
    t.fenster = KLEIN;
    t.ruhen();
    t.merken(&"Der große Bilderrahmen im Wohnzimmer ".repeat(2));
    let (karte, feld) = (t.lage("karteR"), t.lage("pvorl"));
    assert!(karte.contains_rect(feld));
    assert!(KLEIN.contains_rect(karte));
    t.klick("pvorl");
    assert!(KLEIN.contains_rect(t.lage("vorl:0")));
    assert!(KLEIN.contains_rect(t.lage("vorl-merken")));
}

/// Aus der Liste ragt nichts heraus, auch die letzte von vielen ist mit Tasten zu erreichen.
#[test]
fn viele_vorlagen_lassen_sich_rollen() {
    let mut t = mit_zweien();
    let muster = t.vorlagen()[0].clone();
    for nr in 0..30 {
        let name = format!("Rahmen {nr}");
        let v = Vorlage {
            name,
            ..muster.clone()
        };
        t.p.z.einstellungen.vorlagen.push(v);
    }
    t.tab_bis("pvorl");
    t.taste(Key::Enter, OHNE);
    t.ruhen();
    t.taste(Key::End, OHNE);
    t.ruhen();
    assert_eq!(t.gewaehlt().0, "vorl-merken");
    assert!(t.fenster.contains_rect(t.lage("vorl-merken")));
}

/// Nichts davon steht in einer Vorlage von früher. Dann bleibt der Text der Auswahl.
#[test]
fn vorlage_von_frueher_ist_zu_erkennen() {
    let mut t = mit_zweien();
    let alt = &mut t.p.z.einstellungen.vorlagen[1];
    (alt.text, alt.ziel, alt.ziel_zuletzt) = (None, None, None);
    let text = TextEinst {
        an: true,
        ..Default::default()
    };
    t.p.z.entwurf.as_mut().unwrap().text = text.clone();
    t.ruhen();
    assert_eq!(t.gezeigt(), "Flur");
    t.tun(Befehl::RahmenSetzen(oma()));
    t.klick("pvorl");
    t.klick("vorl:1");
    assert_eq!(t.p.auswahl().text, text);
    assert_eq!(t.p.auswahl().rahmen.breite, 1000);
}

#[test]
fn vorgaben_fuer_neue_auswahlen_mit_der_maus() {
    let mut t = Test::neu("start");
    t.neue();
    assert!(!t.steht_da("Kommt noch"));
    assert!(t.steht_da("C:\\Bilder\\Bilderrahmen"));
    assert!(t.steht_da("Noch keine"));
    t.klick("szul");
    assert!(!t.p.z.einstellungen.wie_zuletzt);
    assert!(t.auftraege.contains(&Auftrag::EinstellungenSichern));
    t.klick("stdort");
    assert!(t.auftraege.contains(&Auftrag::VorgabeZielordnerSuchen));
    t.tun(Befehl::VorgabeZielordnerSetzen("E:\\Bilder".into()));
    t.ruhen();
    assert!(t.steht_da("E:\\Bilder"));
    t.tun(Befehl::VorgabeZielordnerSetzen(String::new()));
    t.ruhen();
    assert!(t.steht_da("Noch kein Ordner gewählt"));

    t.klick("sheetzu");
    t.tun(Befehl::VorgabeZielordnerSetzen("E:\\Bilder".into()));
    t.klick("neu");
    let a = t.p.auswahl();
    assert_eq!(a.ablage.ort, "E:\\Bilder");
    assert_eq!(a.rahmen, Rahmen::default());
}

/// Dahinter liegt die Karte mit denselben Rahmen. Entfernt wird trotzdem genau der richtige.
#[test]
fn eigene_rahmen_entfernen_auch_mit_der_tastatur() {
    let mut t = Test::neu("ordner-auswahl");
    for (name, breite) in [("Flur", 1000), ("Oma", 1024), ("Bad", 1920)] {
        t.tun(Befehl::RahmenMerken(Rahmen::neu(name, breite, 768)));
    }
    t.ruhen();
    t.klick("gtab:bild");
    let rahmen = t.p.auswahl().rahmen.clone();
    t.neue();
    assert!(!t.steht_da("Eigene Bilderrahmen") && !t.steht_da("Noch keine"));
    assert!(t.steht_da("1024 × 768, 4:3"));
    t.klick("erfweg:1");
    let uebrig = |t: &Test| -> Vec<String> {
        let rahmen = t.p.z.einstellungen.rahmen.iter();
        rahmen.map(|r| r.name.clone()).collect()
    };
    assert_eq!(uebrig(&t), ["Flur", "Bad"]);
    assert_eq!(t.hinweis(), Some(&Hinweis::RahmenEntfernt("Oma".into())));
    t.tab_bis("erfweg:1");
    assert_eq!(t.gewaehlt().1, "Bad entfernen");
    t.taste(Key::Enter, OHNE);
    t.ruhen();
    assert_eq!(uebrig(&t), ["Flur"]);
    assert_eq!(t.gewaehlt().1, "Flur entfernen");
    t.taste(Key::Enter, OHNE);
    t.ruhen();
    assert!(uebrig(&t).is_empty());
    assert_eq!(t.gewaehlt().0, "stdort");
    assert!(t.steht_da("Eigene Bilderrahmen"));
    assert_eq!(t.p.auswahl().rahmen, rahmen, "die Auswahl behält ihren");
}
