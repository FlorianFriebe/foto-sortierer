//! Tasten zeigen und ändern (E41), mit echten Tasten und Klicks.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod programm;

use egui::{Event, Key, Modifiers, PointerButton, Rect};
use kern::{
    befehl::{Befehl, Hinweis},
    einstellungen::Einstellungen,
    zustand::{Ansicht, Bereich, Zustand},
};
use oberflaeche::tasten::{Aktion, Kuerzel, befehl};
use programm::{
    beispiel,
    uebersicht::{KLEIN, OHNE, STRG, Test, UMSCHALT},
};

const KARTE: Rect = Rect {
    min: egui::pos2(190.0, 104.0),
    max: egui::pos2(1090.0, 664.0),
};

trait E41 {
    fn aendern(zustand: &str) -> Test;
    fn tasten(&self, aktion: Aktion) -> Vec<String>;
    fn aufnehmen(&mut self, teil: &str, key: Key, modifiers: Modifiers);
    fn text_von(&self, teil: &str) -> String;
    fn hinweise(&self) -> Vec<String>;
    fn vorgelesen(&mut self, name: &str) -> bool;
}

impl E41 for Test {
    /// Mit F1 und dem Knopf zum Ändern.
    fn aendern(zustand: &str) -> Test {
        let mut t = Test::neu(zustand);
        t.taste(Key::F1, OHNE);
        t.ruhen();
        assert_eq!(t.p.z.einstellungen_offen, Some(Bereich::Tasten));
        t.klick("tastenaendern");
        t
    }

    fn tasten(&self, aktion: Aktion) -> Vec<String> {
        let tasten = aktion.tasten(&self.p.z.einstellungen);
        tasten.into_iter().map(Kuerzel::text).collect()
    }

    fn aufnehmen(&mut self, teil: &str, key: Key, modifiers: Modifiers) {
        self.klick(teil);
        assert_eq!(self.text_von(teil), "Taste drücken …");
        self.taste(key, modifiers);
    }

    /// Was auf einem Knopf steht.
    fn text_von(&self, teil: &str) -> String {
        let lage = self.lage(teil);
        let teile = self.teile();
        let text = teile
            .iter()
            .find(|m| m.teil == "text" && lage.contains(m.lage.center()));
        text.unwrap().text.as_ref().unwrap().text.clone()
    }

    /// Die Tastenhinweise im Fenster.
    fn hinweise(&self) -> Vec<String> {
        let teile = self.teile().into_iter().filter(|m| m.teil == "taste");
        teile.filter_map(|m| Some(m.text?.text)).collect()
    }

    fn vorgelesen(&mut self, name: &str) -> bool {
        self.bild(OHNE, vec![]);
        let baum = self.vorgelesen.as_ref().unwrap();
        baum.nodes
            .iter()
            .any(|(_, k)| k.label() == Some(name) || k.value() == Some(name))
    }
}

/// Jede Handlung dort, wo sie wirkt.
fn wirkt(aktion: Aktion) -> Zustand {
    let zustand = match aktion {
        Aktion::Groesser | Aktion::Kleiner | Aktion::Hilfslinien | Aktion::HilfslinienDrehen => {
            "zuschnitt-quer"
        }
        _ => "aussuchen",
    };
    beispiel::ausgang(zustand).unwrap().zustand
}

/// Abnahme: jede Aktion umbelegt und geprüft, ganz mit der Tastatur.
#[test]
fn jede_handlung_laesst_sich_umbelegen() {
    // 32 Tasten, die noch frei sind
    let frei: Vec<Key> = (2..=10)
        .chain(12..=34)
        .map(|nr| Key::from_name(&format!("F{nr}")).unwrap())
        .collect();
    let mut t = Test::aendern("aussuchen");
    let mut neu = Vec::new();
    for (aktion, key) in t_reihenfolge(&t).into_iter().zip(frei) {
        let teil = format!("tas:{}:1", aktion.schluessel());
        t.tab_bis(&teil);
        t.ruhen();
        assert!(KARTE.contains_rect(t.lage(&teil)), "{teil} rollt mit");
        t.taste(Key::Enter, OHNE);
        t.taste(key, OHNE);
        assert_eq!(t.gewaehlt().0, teil, "die Tastatur bleibt auf dem Feld");
        neu.push((aktion, Kuerzel::nur(key)));
    }
    assert_eq!(neu.len(), Aktion::ALLE.len());

    let vorgabe = Einstellungen::default();
    for (aktion, kuerzel) in neu {
        let alt = aktion.vorgabe()[0];
        let mut z = wirkt(aktion);
        let soll = befehl(&z, alt, false);
        assert!(soll.is_some(), "{aktion:?}");
        z.einstellungen = t.p.z.einstellungen.clone();
        assert_eq!(befehl(&z, kuerzel, false), soll, "{aktion:?}");
        assert_eq!(befehl(&z, alt, false), None, "{aktion:?}: {}", alt.text());
        // Der zweite Platz bleibt, wie er war
        assert_eq!(
            aktion.tasten(&z.einstellungen)[1..],
            aktion.tasten(&vorgabe)[1..],
            "{aktion:?}"
        );
        assert_eq!(aktion.hinweis(&z.einstellungen), Some(kuerzel.text()));
    }
}

/// Die Handlungen in der Reihenfolge, in der sie im Fenster stehen.
fn t_reihenfolge(t: &Test) -> Vec<Aktion> {
    let teile = t.teile();
    let felder = teile.iter().filter_map(|m| {
        let schluessel = m.teil.strip_prefix("tas:")?.strip_suffix(":1")?;
        Aktion::ALLE
            .into_iter()
            .find(|a| a.schluessel() == schluessel)
    });
    felder.collect()
}

#[test]
fn zweite_taste_kommt_dazu_und_wirkt() {
    let mut t = Test::aendern("aussuchen");
    assert_eq!(t.text_von("tas:vollansicht:2"), "Frei");
    t.aufnehmen("tas:vollansicht:2", Key::W, UMSCHALT);
    assert_eq!(t.tasten(Aktion::Vollansicht), ["V", "Umschalt+W"]);
    assert_eq!(t.text_von("tas:vollansicht:2"), "Umschalt+W");
    t.taste(Key::Escape, OHNE);
    assert_eq!(t.p.z.einstellungen_offen, None);
    t.taste(Key::W, UMSCHALT);
    assert!(t.p.z.vollansicht);
}

/// Doppelbelegung wird genannt und getauscht.
#[test]
fn doppelt_wird_getauscht_und_gesagt() {
    let mut t = Test::aendern("aussuchen");
    t.aufnehmen("tas:ja:2", Key::V, OHNE);
    assert_eq!(t.tasten(Aktion::Ja), ["→", "V"]);
    assert_eq!(t.tasten(Aktion::Vollansicht), ["D"]);
    let satz = "V war bei „Vollansicht“. Dort gilt jetzt D.";
    assert!(t.steht_da(satz) && t.vorgelesen(satz));

    // Hier weicht keine Taste, die andere Handlung behält ihre zweite
    t.aufnehmen("tas:ganz:2", Key::A, OHNE);
    assert_eq!(t.tasten(Aktion::Ganz), ["F", "A"]);
    assert_eq!(t.tasten(Aktion::Nein), ["←"]);
    assert!(t.steht_da("A war bei „Nein“. Dort bleibt ←."));

    // Oder verliert ihre einzige
    t.aufnehmen("tas:lage:2", Key::R, OHNE);
    assert_eq!(t.tasten(Aktion::DrehenRechts), [""; 0]);
    assert!(t.steht_da("R war bei „Drehen“. Dort ist jetzt keine Taste mehr."));

    // Innerhalb einer Handlung tauschen die Plätze
    t.aufnehmen("tas:ja:1", Key::V, OHNE);
    assert_eq!(t.tasten(Aktion::Ja), ["V", "→"]);

    // Zurückgetauscht ist es wieder die Vorgabe, dann steht nichts davon in der Datei
    let mut t = Test::aendern("aussuchen");
    t.aufnehmen("tas:ja:2", Key::V, OHNE);
    t.aufnehmen("tas:ja:2", Key::D, OHNE);
    assert!(t.p.z.einstellungen.tasten.is_empty());
}

/// Abnahme: Esc, Enter und Strg+Z sind geschützt, dazu Tab.
#[test]
fn feste_tasten_bleiben() {
    let mut t = Test::aendern("aussuchen");
    let vorher = t.p.z.einstellungen.clone();
    t.klick("tas:ja:1");
    for (key, modifiers, name) in [
        (Key::Enter, OHNE, "Enter"),
        (Key::Z, STRG, "Strg+Z"),
        (Key::Tab, OHNE, "Tab"),
        (Key::Tab, UMSCHALT, "Umschalt+Tab"),
    ] {
        t.taste(key, modifiers);
        let satz = format!("{name} ist fest vergeben. Nimm eine andere Taste.");
        assert!(t.steht_da(&satz), "{satz}");
        assert_eq!(t.text_von("tas:ja:1"), "Taste drücken …", "wartet weiter");
        assert_eq!(t.gewaehlt().0, "tas:ja:1");
    }
    t.bild(STRG, vec![Event::Copy]);
    t.ruhen();
    assert!(t.steht_da("Kopieren und Einfügen bleiben, wie sie sind. Nimm eine andere Taste."));
    // Esc bricht nur das Warten ab, erst danach schließt es
    t.taste(Key::Escape, OHNE);
    assert_eq!(t.text_von("tas:ja:1"), "→");
    assert_eq!(t.p.z.einstellungen_offen, Some(Bereich::Tasten));
    assert_eq!(t.p.z.einstellungen, vorher);

    // Strg+Z steht bei „Rückgängig“ fest da
    t.klick("tas:rueckgaengig:2");
    assert_eq!(t.text_von("tas:rueckgaengig:2"), "Strg+Z");
    t.aufnehmen("tas:rueckgaengig:1", Key::U, OHNE);
    assert_eq!(t.tasten(Aktion::Rueckgaengig), ["U", "Strg+Z"]);

    // Auch eine geänderte Datei nimmt sie nicht weg
    let mut z = beispiel::ausgang("aussuchen").unwrap().zustand;
    let datei = &mut z.einstellungen.tasten;
    datei.insert("ja".into(), ["Esc", "Enter"].map(str::to_owned).into());
    datei.insert("nein".into(), vec!["Strg+Z".into()]);
    datei.insert("rueckgaengig".into(), vec!["Q".into(), "W".into()]);
    let druecken = |taste| befehl(&z, Kuerzel::lesen(taste).unwrap(), false);
    assert_eq!(druecken("Esc"), Some(Befehl::Schliessen));
    assert_eq!(druecken("Enter"), None);
    assert_eq!(druecken("Strg+Z"), Some(Befehl::Rueckgaengig));
    assert_eq!(druecken("Q"), Some(Befehl::Rueckgaengig));
    assert_eq!(druecken("W"), None);
}

/// Beim Warten wirkt nichts anderes, und jede andere Bedienung bricht es ab.
#[test]
fn warten_haelt_alle_tasten_fest() {
    let mut t = Test::aendern("aussuchen");
    // F11, Leertaste und Pfeile gehören dem Feld
    for (key, name) in [
        (Key::F11, "F11"),
        (Key::Space, "Leertaste"),
        (Key::ArrowDown, "↓"),
    ] {
        t.aufnehmen("tas:ganz:1", key, OHNE);
        assert_eq!(t.tasten(Aktion::Ganz), [name]);
        assert_eq!(t.text_von("tas:ganz:1"), name, "wartet nicht gleich wieder");
    }
    assert!(!t.p.z.vollbild);

    // Noch einmal klicken, woanders klicken, Fenster verlassen
    t.klick("tas:ja:1");
    t.klick("tas:ja:1");
    assert_eq!(t.text_von("tas:ja:1"), "→");
    t.klick("tas:ja:1");
    t.klick("tas:nein:1");
    assert_eq!(t.text_von("tas:ja:1"), "→");
    assert_eq!(t.text_von("tas:nein:1"), "Taste drücken …");
    t.bild(OHNE, vec![Event::WindowFocused(false)]);
    t.ruhen();
    assert_eq!(t.text_von("tas:nein:1"), "←");

    // Wer die Seite verlässt, findet wieder die Übersicht
    t.klick("tas:ja:1");
    t.klick("ek:aussehen");
    t.taste(Key::K, OHNE);
    t.klick("ek:tasten");
    t.lage("tastenaendern");
    assert_eq!(t.tasten(Aktion::Ja), ["→", "D"]);
}

#[test]
fn rechtsklick_leert_und_standard_stellt_alles_her() {
    let mut t = Test::aendern("aussuchen");
    let ort = t.lage("tas:ja:1").center();
    t.druecken(ort, PointerButton::Secondary, OHNE);
    t.ruhen();
    t.klick("tas:weg");
    assert_eq!(t.tasten(Aktion::Ja), ["D"]);
    assert_eq!(t.text_von("tas:ja:2"), "Frei");

    // Mit der Tastatur über das Menü, auch eine neue Taste
    t.tab_bis("tas:nein:2");
    t.taste(Key::F10, UMSCHALT);
    t.ruhen();
    t.taste(Key::Escape, OHNE);
    assert_eq!(t.p.z.einstellungen_offen, Some(Bereich::Tasten));
    t.ruhen();
    t.taste(Key::F10, UMSCHALT);
    t.ruhen();
    t.taste(Key::Enter, OHNE);
    t.ruhen();
    assert_eq!(t.text_von("tas:nein:2"), "Taste drücken …");
    t.taste(Key::N, OHNE);
    assert_eq!(t.tasten(Aktion::Nein), ["←", "N"]);

    t.klick("tastenstandard");
    assert!(t.p.z.einstellungen.tasten.is_empty());
    assert_eq!(t.tasten(Aktion::Ja), ["→", "D"]);
}

/// Hinweise auf den Knöpfen und in Meldungen ziehen mit.
#[test]
fn hinweise_ziehen_mit() {
    let mut t = Test::aendern("aussuchen");
    for (teil, key) in [
        ("tas:ja:1", Key::J),
        ("tas:vollansicht:1", Key::Y),
        ("tas:zuschnitt:1", Key::K),
        ("tas:rueckgaengig:1", Key::U),
    ] {
        t.tab_bis(teil);
        t.taste(Key::Enter, OHNE);
        t.taste(key, OHNE);
        // Gleich noch einmal geöffnet, beginnt es wieder mit der Übersicht
        t.taste(Key::Escape, OHNE);
        t.taste(Key::F1, OHNE);
        t.ruhen();
        t.klick("tastenaendern");
    }
    t.klick("tastenuebersicht");
    let da = t.hinweise();
    // Gezeichnet wird von rechts nach links
    assert!(da.windows(2).any(|w| w == ["D", "J"]), "{da:?}");
    assert!(t.vorgelesen("Ja: J oder D"));
    t.taste(Key::Escape, OHNE);
    t.ruhen();
    let hinweise = t.hinweise();
    for taste in ["J", "K", "U"] {
        assert!(hinweise.iter().any(|h| h == taste), "{taste}: {hinweise:?}");
    }
    assert!(t.vorgelesen("Vollansicht (Y)"));

    t.taste(Key::Y, OHNE);
    t.bild(OHNE, vec![]);
    assert!(t.steht_da("Nur dein Foto. Esc oder Y bringt dich zurück."));
    t.taste(Key::Y, OHNE);
    assert!(!t.p.z.vollansicht);
}

/// Alle Meldungen, die eine Taste nennen.
#[test]
fn meldungen_nennen_die_eingestellte_taste() {
    let mut t = Test::neu("aussuchen");
    let sagt = |t: &mut Test, tasten: &[&str], hinweis: &Hinweis, satz: &str| {
        for name in ["vollansicht", "horizont"] {
            let tasten = tasten.iter().map(|t| (*t).to_owned()).collect();
            t.p.z.einstellungen.tasten.insert(name.into(), tasten);
        }
        t.p.fenster.melden(vec![hinweis.clone()]);
        t.ruhen();
        assert!(t.steht_da(satz), "{satz}");
    };
    let (voll, horizont) = (Hinweis::Vollansicht, Hinweis::KeinHorizont);
    let taste = ["Rücktaste"];
    sagt(
        &mut t,
        &taste,
        &voll,
        "Nur dein Foto. Esc oder Rücktaste bringt dich zurück.",
    );
    sagt(
        &mut t,
        &taste,
        &horizont,
        "Kein Horizont gefunden. Mit Rücktaste zeichnest du ihn selbst.",
    );
    sagt(&mut t, &[], &voll, "Nur dein Foto. Esc bringt dich zurück.");
    let ohne = "Kein Horizont gefunden. Du kannst ihn selbst zeichnen.";
    sagt(&mut t, &[], &horizont, ohne);
}

/// Lange Namen laufen nirgends hinaus, auch nicht im kleinsten Fenster.
#[test]
fn lange_tasten_bleiben_in_ihrer_spalte() {
    let mut t = Test::neu("start");
    let lang = ["Strg+Umschalt+Bild auf", "Strg+Umschalt+Leertaste"].map(str::to_owned);
    for aktion in [Aktion::Automatisch, Aktion::Ja, Aktion::Datum] {
        let tasten = &mut t.p.z.einstellungen.tasten;
        tasten.insert(aktion.schluessel().into(), lang.to_vec());
    }
    t.fenster = KLEIN;
    t.taste(Key::Questionmark, UMSCHALT);
    t.ruhen();
    let karte = t.lage("sh");
    // Davor steht, was hinter den Einstellungen liegt
    let mut teile = t.teile();
    let ab = teile.iter().position(|m| m.teil == "sh").unwrap();
    teile.drain(..ab);
    let texte: Vec<_> = teile.iter().filter(|m| m.teil == "text").collect();
    let tasten: Vec<_> = teile.iter().filter(|m| m.teil == "taste").collect();
    assert!(tasten.len() > 20);
    for taste in &tasten {
        assert!(taste.lage.right() <= karte.right() - 14.0, "{taste:?}");
        for text in &texte {
            let frei = !text.lage.intersects(taste.lage);
            assert!(frei || taste.lage.top() < 100.0, "{text:?} {taste:?}");
        }
    }
    // Was fehlt, steht im Hinweis und wird vorgelesen
    assert!(t.hinweise().iter().any(|h| h == "…"));
    assert!(t.vorgelesen(&format!("Automatisch verbessern: {}", lang.join(" oder "))));

    t.tab_bis("tastenaendern");
    t.taste(Key::Enter, OHNE);
    t.ruhen();
    assert_eq!(t.gewaehlt().0, "tastenuebersicht", "die Tastatur geht mit");
    let karte = t.lage("sh");
    for teil in ["tastenuebersicht", "tas:ja:1", "tas:ja:2"] {
        assert!(karte.contains_rect(t.lage(teil)), "{teil}");
    }
}

/// Alte Einstellungen gelten weiter, und Neues löst eine Vorgabe ab.
#[test]
fn einstellungen_aus_einer_datei() {
    let mut e: Einstellungen = serde_json::from_str("{}").unwrap();
    for aktion in Aktion::ALLE {
        assert_eq!(aktion.tasten(&e), aktion.vorgabe());
    }
    e = serde_json::from_str(
        r#"{"tasten": {"ja": ["V", "V", "Quatsch"], "gibt-es-nicht": ["R"]}}"#,
    )
    .unwrap();
    let text = |aktion: Aktion| aktion.hinweis(&e);
    assert_eq!(Aktion::Ja.tasten(&e).len(), 1);
    assert_eq!(text(Aktion::Vollansicht), None, "V gehört jetzt zu Ja");
    assert_eq!(text(Aktion::DrehenRechts), Some("R".into()));
    let mut z = beispiel::ausgang("aussuchen").unwrap().zustand;
    z.einstellungen = e;
    assert_eq!(z.ansicht, Ansicht::Aussuchen);
    let v = befehl(&z, Kuerzel::nur(Key::V), false);
    assert!(matches!(v, Some(Befehl::Entscheiden(_))));
}

/// Eigene Tasten auf allem, was in den Ansichten fest ist
fn feste_belegen(t: &mut Test) {
    for (handlung, taste) in [
        ("vollbild", "Leertaste"),
        ("einstellungen", "→"),
        ("schrift-groesser", "←"),
        ("tasten", "1"),
    ] {
        let tasten = &mut t.p.z.einstellungen.tasten;
        tasten.insert(handlung.into(), vec![taste.into()]);
    }
}

/// Pfeile und Leertaste sind groß und in der Diashow fest. Eigene Tasten gehen erst wieder vor, wenn
/// die Einstellungen darüber liegen.
#[test]
fn feste_tasten_gehen_gross_und_in_der_diashow_vor() {
    let mut t = Test::viele(6, 6);
    feste_belegen(&mut t);
    let fotos = t.gezeigte();
    let gross = |t: &Test| t.p.z.ansehen.gross.clone().unwrap();
    t.klick("gross:1");
    t.taste(Key::ArrowRight, OHNE);
    assert_eq!(gross(&t), fotos[2]);
    t.taste(Key::ArrowLeft, OHNE);
    assert_eq!(gross(&t), fotos[1]);
    t.taste(Key::Space, OHNE);
    assert!(t.p.z.ansehen.diashow);
    t.taste(Key::Space, OHNE);
    assert!(t.p.z.ansehen.angehalten);
    t.taste(Key::ArrowRight, OHNE);
    assert_eq!(gross(&t), fotos[2]);
    assert_eq!(t.p.z.einstellungen_offen, None);
    // Gehalten blättern nur die Pfeile weiter, auch die eigene Belegung springt nicht ein
    let gehalten = |t: &Test, taste| befehl(&t.p.z, Kuerzel::nur(taste), true);
    assert_eq!(gehalten(&t, Key::Space), None);
    let zurueck = Some(Befehl::GrossBlaettern(-1));
    assert_eq!(gehalten(&t, Key::ArrowLeft), zurueck);
    t.tun(Befehl::EinstellungenOeffnen(Bereich::Aussehen));
    let druck = befehl(&t.p.z, Kuerzel::nur(Key::Space), false);
    assert_eq!(druck, Some(Befehl::VollbildUmschalten));
}

/// Beim Vergleichen ebenso, dort auch die Ziffern.
#[test]
fn feste_tasten_gehen_beim_vergleichen_vor() {
    let mut t = Test::neu("aehnliche-gross");
    feste_belegen(&mut t);
    let v = |t: &Test| t.p.z.vergleich.clone().unwrap();
    let hier = v(&t).gross.unwrap();
    let ist_ja = |t: &Test, foto| v(t).gewaehlt.contains(foto);
    let vorher = t.p.z.einstellungen.clone();
    let mut falsch = Vec::new();
    t.taste(Key::ArrowRight, OHNE);
    if v(&t).gross.as_ref() == Some(&hier) {
        falsch.push("→");
        t.tun(Befehl::Schliessen);
    }
    t.tun(Befehl::VergleichGross(Some(hier.clone())));
    t.taste(Key::ArrowLeft, OHNE);
    if v(&t).gross.as_ref() == Some(&hier) {
        falsch.push("←");
    }
    t.tun(Befehl::VergleichGross(Some(hier.clone())));
    let ja = ist_ja(&t, &hier);
    t.taste(Key::Space, OHNE);
    if ist_ja(&t, &hier) == ja {
        falsch.push("Leertaste");
    }
    t.tun(Befehl::VergleichGross(None));
    let erstes = v(&t).fotos[0].clone();
    let ja = ist_ja(&t, &erstes);
    t.taste(Key::Num1, OHNE);
    if ist_ja(&t, &erstes) == ja {
        falsch.push("1");
    }
    assert!(falsch.is_empty(), "wirken nicht: {falsch:?}");
    assert_eq!(t.p.z.einstellungen_offen, None);
    assert_eq!(t.p.z.einstellungen, vorher);
}
