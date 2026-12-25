//! „So geht’s“ und Einführung (E42).
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod programm;

use egui::{Event, Key, Modifiers, Rect, pos2, vec2};
use kern::{
    befehl::Befehl,
    einstellungen::{Doppeltippen, Uebergaenge},
    zustand::{Ansicht, Bereich, Werkzeug},
};
use oberflaeche::{
    ansicht::hilfe::{Geraet, geraet_setzen},
    kennung::aufgezeichnet,
};
use programm::{GROESSE, MITTE, Programm, knopf, taste};

const OHNE: Modifiers = Modifiers::NONE;

trait E42 {
    fn texte(&self) -> Vec<String>;
    fn sieht(&self, text: &str) -> bool;
    fn klick(&mut self, teil: &str);
    fn druecken(&mut self, key: Key);
    fn szenen(&self) -> Vec<(String, Rect)>;
    fn einstellen(&mut self, eine: impl FnOnce(&mut kern::einstellungen::Einstellungen));
}

impl E42 for Programm {
    fn texte(&self) -> Vec<String> {
        let teile = aufgezeichnet(&self.ctx).into_iter();
        teile.filter_map(|m| Some(m.text?.text)).collect()
    }

    fn sieht(&self, text: &str) -> bool {
        self.texte().iter().any(|t| t == text)
    }

    #[track_caller]
    fn klick(&mut self, teil: &str) {
        let Some(lage) = self.lage(teil) else {
            panic!("{teil} fehlt: {:?}", self.texte());
        };
        let ort = lage.center();
        self.bild(16.0, vec![Event::PointerMoved(ort)]);
        self.bild(16.0, vec![knopf(ort, true)]);
        self.bild(16.0, vec![knopf(ort, false)]);
        self.ruhen();
    }

    fn druecken(&mut self, key: Key) {
        self.bild(16.0, taste(key, OHNE));
        self.ruhen();
    }

    /// Alle Szenen und was darin liegt
    fn szenen(&self) -> Vec<(String, Rect)> {
        let teile = aufgezeichnet(&self.ctx).into_iter();
        let innen = |n: &str| n.starts_with("sz ") || ["bi", "ra", "fi1", "fi2"].contains(&n);
        teile
            .filter(|m| innen(&m.teil))
            .map(|m| (m.teil, m.lage))
            .collect()
    }

    fn einstellen(&mut self, eine: impl FnOnce(&mut kern::einstellungen::Einstellungen)) {
        eine(&mut self.z.einstellungen);
        self.ruhen();
    }
}

/// Ein neuer PC beim ersten Foto
fn neuer_pc() -> Programm {
    let mut p = Programm::neu("aussuchen");
    p.einstellen(|e| e.einfuehrung_gesehen = false);
    p
}

/// Titel der vier Handgriffe der Reihe nach, mit Enter bis zum Ende
fn durchgehen(p: &mut Programm) -> Vec<String> {
    let mut titel = vec![];
    for nr in 1..=4 {
        assert!(p.sieht(&format!("{nr} von 4")), "{:?}", p.texte());
        let texte = p.texte();
        let zeile = texte.iter().position(|t| t == "Maus").unwrap();
        titel.push(texte[zeile + 1].clone());
        assert_eq!(p.sieht("Überspringen"), nr < 4);
        assert_eq!(p.sieht("Fertig"), nr == 4);
        p.druecken(Key::Enter);
    }
    titel
}

#[test]
fn einfuehrung_erscheint_genau_einmal() {
    let mut p = Programm::neu("start");
    p.einstellen(|e| e.einfuehrung_gesehen = false);
    assert!(
        !p.sieht("1 von 4"),
        "auf der Startseite gibt es noch nichts zu zeigen"
    );
    let auswahl = p.z.auswahlen[0].id.clone();
    p.tun(Befehl::Weitermachen(auswahl.clone()));
    p.ruhen();
    let foto = p.aktuell();
    assert_eq!(
        durchgehen(&mut p),
        [
            "Zwei Finger nach rechts",
            "Zwei Finger nach links",
            "Doppeltippen und festhalten",
            "Zwei Finger hoch oder runter",
        ]
    );
    assert!(p.z.einstellungen.einfuehrung_gesehen);
    assert_eq!(p.aktuell(), foto, "Enter hat nichts entschieden");

    p.tun(Befehl::Startseite);
    p.ruhen();
    p.tun(Befehl::Weitermachen(auswahl));
    p.ruhen();
    assert!(!p.texte().iter().any(|t| t.ends_with(" von 4")));
    p.druecken(Key::ArrowRight);
    assert_ne!(p.aktuell(), foto, "danach gelten die Tasten wieder");
}

#[test]
fn dahinter_geschieht_nichts() {
    let mut p = neuer_pc();
    let (foto, vorher) = (p.aktuell(), p.auswahl().clone());
    for key in [
        Key::ArrowRight,
        Key::A,
        Key::Z,
        Key::T,
        Key::V,
        Key::Backspace,
        Key::R,
    ] {
        p.druecken(key);
    }
    // Ziehen, Rad und Klicks auf Knöpfe daneben
    let neben = pos2(200.0, 250.0);
    p.bild(16.0, vec![Event::PointerMoved(neben)]);
    p.bild(16.0, vec![knopf(neben, true)]);
    p.bild(16.0, vec![Event::PointerMoved(neben + vec2(300.0, 0.0))]);
    p.bild(16.0, vec![knopf(neben + vec2(300.0, 0.0), false)]);
    for teil in ["ja", "heim", "undo", "einst"] {
        p.klick(teil);
    }
    let rad = Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: vec2(-9.0, 0.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: OHNE,
    };
    for _ in 0..10 {
        p.bild(16.0, vec![rad.clone()]);
    }
    p.ruhen();
    assert_eq!((p.aktuell(), p.z.ansicht), (foto, Ansicht::Aussuchen));
    assert_eq!(*p.auswahl(), vorher);
    assert_eq!((p.z.werkzeug, p.z.vollansicht), (None, false));
    assert!(p.sieht("1 von 4"), "ein Klick daneben schließt sie nicht");

    // Die Einstellungen gehen auch jetzt auf, danach geht es an derselben Stelle weiter
    p.druecken(Key::Enter);
    p.druecken(Key::F1);
    assert_eq!(p.z.einstellungen_offen, Some(Bereich::Tasten));
    assert!(!p.sieht("2 von 4"));
    p.druecken(Key::Escape);
    assert!(p.sieht("2 von 4"));
}

#[test]
fn ueberspringen_mit_maus_und_esc() {
    let mut p = neuer_pc();
    p.klick("einf:weiter");
    assert!(p.sieht("2 von 4"));
    p.klick("einf:weg");
    assert!(p.z.einstellungen.einfuehrung_gesehen && !p.sieht("2 von 4"));

    let mut p = neuer_pc();
    p.tun(Befehl::WerkzeugOeffnen(Werkzeug::Zuschnitt));
    p.ruhen();
    p.druecken(Key::Escape);
    assert!(p.z.einstellungen.einfuehrung_gesehen);
    assert_eq!(
        p.z.werkzeug,
        Some(Werkzeug::Zuschnitt),
        "Esc schließt nur das Oberste"
    );
    p.druecken(Key::Escape);
    assert_eq!(p.z.werkzeug, None);
}

#[test]
fn passt_zu_touchpad_oder_maus() {
    let mut p = neuer_pc();
    p.klick("einf:Maus");
    assert!(p.sieht("Foto nach rechts ziehen") && p.sieht("1 von 4"));
    p.klick("einf:Touchpad");
    assert!(p.sieht("Zwei Finger nach rechts"));

    let mut p = Programm::neu("aussuchen");
    geraet_setzen(&p.ctx, Geraet::Maus);
    p.einstellen(|e| e.einfuehrung_gesehen = false);
    assert_eq!(
        durchgehen(&mut p),
        [
            "Foto nach rechts ziehen",
            "Foto nach links ziehen",
            "Doppelklicken und festhalten",
            "Mausrad im Zuschnitt",
        ]
    );
    p.tun(Befehl::EinstellungenOeffnen(Bereich::SoGehts));
    p.ruhen();
    assert!(
        p.sieht("Foto nach rechts ziehen"),
        "auch „So geht’s“ beginnt dort"
    );
}

#[test]
fn laesst_sich_ueberall_noch_einmal_zeigen() {
    for zustand in ["start", "aussuchen", "ansehen", "ordner-auswahl"] {
        let mut p = Programm::neu(zustand);
        p.tun(Befehl::EinstellungenOeffnen(Bereich::SoGehts));
        p.ruhen();
        // Der Knopf steht unter den Handgriffen
        let zeiger = pos2(750.0, 400.0);
        p.bild(16.0, vec![Event::PointerMoved(zeiger)]);
        let rad = Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -900.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: OHNE,
        };
        p.bild(16.0, vec![rad]);
        p.ruhen();
        for mal in 0..2 {
            if mal == 1 {
                p.tun(Befehl::EinstellungenOeffnen(Bereich::SoGehts));
                p.ruhen();
            }
            p.klick("einfuehrung");
            assert_eq!(p.z.einstellungen_offen, None, "{zustand}");
            assert_eq!(durchgehen(&mut p).len(), 4, "{zustand}: von vorn");
            assert!(p.z.einstellungen.einfuehrung_gesehen);
            assert!(!p.sieht("1 von 4"));
        }
    }
}

#[test]
fn reiter_zeigen_je_fuenf_handgriffe() {
    let mut p = Programm::neu("einstellungen-hilfe");
    for (reiter, erster, letzter) in [
        (
            "hg:Maus",
            "Foto nach rechts ziehen",
            "Am Strich über den kleinen Bildern ziehen",
        ),
        ("hg:Werkzeuge", "Horizont zeichnen", "Rückgängig"),
        (
            "hg:Touchpad",
            "Zwei Finger nach rechts",
            "In der Vorschauleiste wischen",
        ),
    ] {
        p.klick(reiter);
        let szenen = p.szenen();
        let anzahl = szenen.iter().filter(|(n, _)| n.starts_with("sz ")).count();
        assert_eq!(anzahl, 5, "{reiter}");
        assert!(
            p.sieht(erster) && p.sieht(letzter),
            "{reiter}: {:?}",
            p.texte()
        );
    }
}

/// Texte nennen die Tasten, die gerade gelten, und was das zweite Tippen wirklich tut.
#[test]
fn texte_folgen_den_einstellungen() {
    let mut p = Programm::neu("einstellungen-hilfe");
    p.klick("hg:Werkzeuge");
    let horizont = "eine Linie entlang des Horizonts. Das Foto dreht sich gerade.";
    assert!(p.sieht(&format!("Drück X und zieh {horizont}")));
    assert!(p.sieht("Mit O schaltest du zwischen dem Original und deiner Fassung um."));
    assert!(p.sieht("Die Rücktaste holt das letzte Foto zurück, so oft du willst."));
    p.einstellen(|e| {
        e.tasten.insert("vorher".into(), vec!["Umschalt+K".into()]);
        e.tasten.insert("rueckgaengig".into(), vec!["U".into()]);
    });
    assert!(p.sieht("Mit Umschalt+K schaltest du zwischen dem Original und deiner Fassung um."));
    assert!(p.sieht("Mit U holst du das letzte Foto zurück, so oft du willst."));
    p.einstellen(|e| {
        e.tasten.insert("vorher".into(), vec![]);
        e.tasten.insert("horizont".into(), vec![]);
        e.tasten.insert("rueckgaengig".into(), vec![]);
    });
    let ohne = "Unter „Anpassen“ schaltest du zwischen dem Original und deiner Fassung um.";
    assert!(p.sieht(ohne));
    let ohne = format!("Schalte im Zuschnitt „Horizont zeichnen“ ein und zieh {horizont}");
    assert!(p.sieht(&ohne), "{:?}", p.texte());
    assert!(p.sieht("Mit Strg+Z holst du das letzte Foto zurück, so oft du willst."));

    p.einstellen(|e| e.bedienung.doppeltippen = Doppeltippen::Vollansicht);
    for (reiter, titel) in [
        ("hg:Touchpad", "Doppeltippen"),
        ("hg:Maus", "Doppelklicken"),
    ] {
        p.klick(reiter);
        assert!(p.sieht(titel));
        assert!(p.sieht("Zeigt nur dein Foto. Noch einmal bringt dich zurück."));
    }
}

/// Bewegt sich nur, was zu sehen ist. Sonst ruht das Fenster.
#[test]
fn szenen_bewegen_sich_nur_im_blick() {
    let mut p = Programm::neu("einstellungen-hilfe");
    p.ruhen();
    let bewegt = |p: &mut Programm| {
        let vorher = p.szenen();
        p.bild(700.0, vec![]);
        let bewegt: Vec<bool> = p
            .szenen()
            .iter()
            .zip(&vorher)
            .map(|(a, b)| a != b)
            .collect();
        let mut nr = 0;
        let mut je = [false; 5];
        for ((name, _), bewegt) in vorher.iter().zip(bewegt) {
            nr += usize::from(name.starts_with("sz "));
            je[nr - 1] |= bewegt;
        }
        je
    };
    let (mut gesehen, mut still) = ([false; 5], true);
    for _ in 0..4 {
        let je = bewegt(&mut p);
        still &= !je[4];
        for i in 0..5 {
            gesehen[i] |= je[i];
        }
    }
    assert_eq!(gesehen, [true, true, true, true, false]);
    assert!(still, "die fünfte liegt unter dem Rand");
    assert!(p.ctx.has_requested_repaint());

    p.einstellen(|e| e.aussehen.uebergaenge = Uebergaenge::Aus);
    assert_eq!(bewegt(&mut p), [false; 5]);
    assert!(
        !p.ctx.has_requested_repaint(),
        "zeichnet ohne Bewegung weiter"
    );

    // Zu heißt: nichts zeichnet mehr
    p.einstellen(|e| e.aussehen.uebergaenge = Uebergaenge::Weich);
    p.tun(Befehl::Schliessen);
    p.ruhen();
    assert!(p.szenen().is_empty());
    assert!(!p.ctx.has_requested_repaint());
}

/// Ohne Bewegung zeigt jede Szene, wohin es geht: Nichts steht nur an seinem Anfang.
#[test]
fn standbild_erklaert_den_handgriff() {
    let mut p = Programm::neu("einstellungen-hilfe");
    p.einstellen(|e| e.aussehen.uebergaenge = Uebergaenge::Aus);
    let in_szene = |p: &Programm, szene: &str, teil: &str| {
        let teile = p.szenen();
        let ab = teile.iter().position(|(n, _)| n == szene).unwrap();
        let lage = teile[ab + 1..].iter().find(|(n, _)| n == teil).unwrap().1;
        lage.translate(-teile[ab].1.min.to_vec2())
    };
    let anfang = Rect::from_min_size(pos2(31.0, 18.0), vec2(70.0, 48.0));
    assert!(in_szene(&p, "sz s-rechts", "bi").left() > anfang.left() + 40.0);
    assert!(in_szene(&p, "sz s-links", "bi").left() < anfang.left() - 40.0);
    assert!(in_szene(&p, "sz s-zoom", "ra").width() < 45.0);
    let (rahmen, finger) = (
        in_szene(&p, "sz s-doppel", "ra"),
        in_szene(&p, "sz s-doppel", "fi1"),
    );
    assert!(rahmen.contains_rect(finger));
    p.klick("hg:Werkzeuge");
    assert!(
        in_szene(&p, "sz s-linie", "ra").width() > 55.0,
        "die Linie ist gezogen"
    );
    assert!(
        in_szene(&p, "sz s-halten", "bi").width() > 90.0,
        "das Foto ist groß"
    );
    let text = in_szene(&p, "sz s-text", "ra");
    assert!(text.top() < 30.0, "die Schrift ist verschoben: {text:?}");
    let zurueck = in_szene(&p, "sz s-zurueck", "bi").left() - anfang.left();
    assert!(
        (15.0..50.0).contains(&zurueck),
        "auf dem Rückweg: {zurueck}"
    );
}

/// Im kleinsten Fenster und bei großer Schrift liegt die Karte ganz im Fenster, nichts ist gekürzt.
#[test]
fn karte_passt_in_jedes_fenster() {
    use egui_kittest::Harness;
    use oberflaeche::{kennung::aufzeichnen, rahmen::Fenster};

    for (groesse, schrift) in [(vec2(980.0, 588.0), 100), (vec2(1280.0, 768.0), 140)] {
        let mut z = programm::beispiel::ausgang("aussuchen").unwrap().zustand;
        z.einstellungen.einfuehrung_gesehen = false;
        z.einstellungen.aussehen.schriftgroesse = schrift;
        let bilder = oberflaeche::bilder::Bilder::default();
        let mut fenster = Fenster::neu(false);
        let mut h = Harness::builder()
            .with_size(groesse)
            .with_context_setup(|ctx| {
                oberflaeche::einrichten(ctx, Default::default());
                aufzeichnen(ctx);
            })
            .build_ui(move |ui| {
                fenster.zeichnen(ui, &z, &bilder);
            });
        for _ in 0..5 {
            h.step();
        }
        let teile = aufgezeichnet(&h.ctx);
        let karte = teile.iter().find(|m| m.teil == "einfuehrung").unwrap().lage;
        assert!(h.ctx.content_rect().contains_rect(karte), "{karte:?}");
        for teil in ["hz", "einf:weiter", "einf:weg", "einf:Maus"] {
            let lage = teile.iter().find(|m| m.teil == teil).unwrap().lage;
            assert!(karte.contains_rect(lage), "{teil}: {lage:?} in {karte:?}");
        }
    }
    assert!(GROESSE.contains(MITTE));
}

/// Enter ist vom Starten noch unten und wiederholt sich. Weiter geht es erst mit einem neuen Druck.
#[test]
fn gehaltene_tasten_blaettern_die_einfuehrung_nicht_weiter() {
    for key in [Key::Enter, Key::Space] {
        let mut p = neuer_pc();
        let druck = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: OHNE,
        };
        for nr in 1..=4 {
            assert!(p.sieht(&format!("{nr} von 4")), "{key:?}: {:?}", p.texte());
            // Ohne Loslassen dazwischen meldet egui jeden weiteren Druck als Wiederholung
            for _ in 0..12 {
                p.bild(30.0, vec![druck(true)]);
            }
            p.bild(16.0, vec![druck(false)]);
            p.ruhen();
        }
        assert!(p.z.einstellungen.einfuehrung_gesehen);
        assert!(p.auswahl().verlauf.is_empty() && p.z.werkzeug.is_none());
    }
}
