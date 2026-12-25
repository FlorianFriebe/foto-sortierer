//! Vorlagen in der Karte und die Einstellungen „Neue Auswahlen“ (E43), mit Maus und Tastatur.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod programm;
#[path = "referenz/vergleich.rs"]
#[allow(
    dead_code,
    reason = "Ausnahmen und Lesen aus Bildern braucht nur die Referenzprüfung"
)]
mod vergleich;
#[path = "referenz/vorlage.rs"]
#[allow(
    dead_code,
    reason = "Ausnahmen und Lesen aus Bildern braucht nur die Referenzprüfung"
)]
mod vorlage;

use egui::{
    Event, Key, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, Rect, TouchPhase, pos2, vec2,
};
use kern::{
    auswahl::{Ablauf, Rahmen, TextEinst},
    befehl::{Auftrag, Befehl, Hinweis},
    einstellungen::Vorlage,
    zustand::Bereich,
};
use programm::uebersicht::{FREI, KLEIN, OHNE, Test, UMSCHALT};
use vergleich::{Art, vergleichen};

trait E43 {
    fn vorlagen(&self) -> &[Vorlage];
    fn namen(&self) -> Vec<&str>;
    fn tippen(&mut self, text: &str);
    fn merken(&mut self, name: &str);
    fn rechtsklick(&mut self, teil: &str);
    fn gezeigt(&self) -> String;
    fn hinweis(&self) -> Option<&Hinweis>;
    fn neue(&mut self);
    fn platz(&self, teil: &str) -> Rect;
    fn vorlage(&mut self);
    fn rollen(&mut self, ort: Pos2, um: f32);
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
        self.vorlage();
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

    /// Aus dem, was vorgelesen wird: In der Maßliste heißen Listen und Namensfelder alle gleich.
    fn platz(&self, teil: &str) -> Rect {
        let baum = self.vorgelesen.as_ref().unwrap();
        let mut knoten = baum.nodes.iter().map(|(_, k)| k);
        let knoten = knoten.find(|k| k.author_id() == Some(teil));
        let b = knoten.unwrap_or_else(|| panic!("{teil} fehlt")).bounds();
        let [x0, y0, x1, y1] = b.map(|b| [b.x0, b.y0, b.x1, b.y1]).unwrap();
        let punkt = self.p.ctx.pixels_per_point();
        let [x0, y0, x1, y1] = [x0, y0, x1, y1].map(|z| z as f32 / punkt);
        Rect::from_min_max(pos2(x0, y0), pos2(x1, y1))
    }

    fn rollen(&mut self, ort: Pos2, um: f32) {
        let rad = Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, -um),
            phase: TouchPhase::Move,
            source: MouseWheelSource::Unknown,
            modifiers: OHNE,
        };
        self.maus(ort);
        self.bild(OHNE, vec![rad]);
        self.ruhen();
        self.maus(FREI);
        self.ruhen();
    }

    /// Öffnet das Feld „Vorlage“
    fn vorlage(&mut self) {
        let ort = self.platz("pvorl").center();
        self.druecken(ort, PointerButton::Primary, OHNE);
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
    t.vorlage();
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
    t.vorlage();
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
    t.vorlage();
    t.klick("vorl:0");
    assert_eq!(t.auftraege.len(), vorher);
    // Weicht etwas ab, gilt keine mehr
    t.klick("plauf:nacheinander");
    assert_eq!(t.gezeigt(), "Keine");

    let a = t.p.auswahl().clone();
    t.vorlage();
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
    t.vorlage();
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

/// Die Zeile für die Vorlage steht nicht im Prototyp und schiebt alles unter dem Namen nach unten.
/// Deshalb darf in `ausnahmen/e43.toml` dort die Lage abweichen. Damit sich dahinter nichts
/// versteckt, wird hier mit der Maßliste verglichen, in der alles um genau diese Zeile tiefer liegt.
#[test]
fn unter_dem_namen_rueckt_alles_um_genau_eine_zeile() {
    const UM: f32 = 34.0 + 20.0;
    for (zustand, art) in [
        ("ordner-auswahl", "hell"),
        ("ordner-auswahl", "klein"),
        ("ordner-leer", "hell"),
    ] {
        let mut soll = vorlage::lesen(zustand, art).unwrap();
        let mut t = Test::neu(zustand);
        t.fenster = Rect::from_min_size(Pos2::ZERO, soll.fenster);
        t.ruhen();
        if art == "klein" {
            // In der Vorlage ist die Seite links ein Stück gerollt
            t.rollen(pos2(200.0, 300.0), 50.0);
        }
        if zustand == "ordner-leer" {
            // Dort steht der Zeiger auf der Fläche für den ersten Ordner
            t.maus(pos2(200.0, 300.0));
            t.ruhen();
        }
        let lage = |teil: &str| soll.teile.iter().find(|m| m.teil == teil).unwrap().lage;
        let karte = lage("karteR");
        // Das erste Feld in der Karte ist der Name
        let name = soll.teile.iter().map(|m| (&m.teil, m.lage));
        let mut name = name.filter(|(teil, lage)| *teil == "feld" && karte.contains_rect(*lage));
        let name = name.next().unwrap().1;
        // Im kleinen Fenster ist die Karte schon so hoch, wie sie sein darf
        let waechst = if art == "klein" { 0.0 } else { UM };
        // Erst kommt alles in der Karte, dann beginnt an ihrem linken Rand, was darunter steht
        let (mut in_karte, mut darunter) = (false, false);
        for m in &mut soll.teile {
            if m.teil == "karteR" {
                in_karte = true;
                m.lage.max.y += waechst;
                continue;
            }
            darunter |= in_karte && m.lage.left() == karte.left();
            if darunter && m.lage.left() >= karte.left() && m.lage.top() > name.bottom() {
                m.lage = m.lage.translate(vec2(0.0, waechst));
            } else if in_karte && !darunter && m.lage.top() > name.bottom() {
                m.lage = m.lage.translate(vec2(0.0, UM));
            }
        }
        let ist: Vec<_> = t.teile();
        let ist: Vec<_> = ist
            .into_iter()
            .filter(|m| m.lage.intersects(t.fenster))
            .collect();
        let anders = vergleichen(&soll.teile, &ist);
        let anders: Vec<_> = anders
            .iter()
            .filter(|a| a.art != Art::Ueberzaehlig)
            .map(ToString::to_string)
            .collect();
        assert!(anders.is_empty(), "{zustand}-{art}: {anders:#?}");
        let feld = t.platz("pvorl");
        // Der Browser misst auf Bruchteile eines Punkts
        assert!(
            (feld.top() - name.bottom() - 20.0).abs() < 0.1,
            "{feld} {name}"
        );
        assert!((feld.right() - name.right()).abs() < 0.1, "{feld} {name}");
        assert_eq!(feld.height(), 34.0);
    }
}

/// Auch im kleinen Fenster und mit einem langen Namen bleibt alles in der Karte.
#[test]
fn passt_auch_ins_kleine_fenster() {
    let mut t = Test::neu("ordner-auswahl");
    t.fenster = KLEIN;
    t.ruhen();
    t.merken(&"Der große Bilderrahmen im Wohnzimmer ".repeat(2));
    let (karte, feld) = (t.lage("karteR"), t.platz("pvorl"));
    assert!(karte.contains_rect(feld));
    assert!(KLEIN.contains_rect(karte));
    t.vorlage();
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
    t.vorlage();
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
