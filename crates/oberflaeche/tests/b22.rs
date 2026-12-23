//! Karte mit vier Reitern, Reiter „Auswahl“ und „Rahmen“, mit echten Tasten und Klicks.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod programm;

use egui::{Event, Key, Modifiers, Rect, accesskit};
use kern::{
    anwenden,
    auswahl::{Ablauf, Entscheidung, Rahmen, Sammeln},
    befehl::{Auftrag, Befehl, Hinweis},
    einstellungen::Uebergaenge,
    zustand::{Ansicht, Zeit},
};
use oberflaeche::kennung::aufgezeichnet;
use programm::{GROESSE, MITTE, Programm, knopf, taste};

fn karte() -> Programm {
    let mut p = Programm::neu("ordner-auswahl");
    p.ruhen();
    p
}

fn rahmen() -> Programm {
    let mut p = karte();
    klick(&mut p, "gtab:bild");
    p.ruhen();
    p
}

fn klick(p: &mut Programm, teil: &str) {
    let ort = p.lage(teil).unwrap_or_else(|| panic!("{teil} fehlt"));
    let ort = ort.center();
    p.bild(16.0, vec![Event::PointerMoved(ort)]);
    p.bild(16.0, vec![knopf(ort, true)]);
    p.bild(16.0, vec![knopf(ort, false)]);
    p.bild(16.0, vec![Event::PointerMoved(MITTE)]);
}

/// Kennung dessen, was die Tastatur gerade bedient.
fn gewaehlt(p: &Programm) -> Option<egui::Id> {
    p.ctx.memory(|m| m.focused())
}

fn feld(teil: &str) -> egui::Id {
    egui::Id::unique(("teil", teil))
}

/// Ein Tastendruck, wie Windows ihn meldet, danach zwei Bilder Ruhe. `teil` behält den Fokus.
fn tippen(p: &mut Programm, teil: &str, text: &str) {
    for zeichen in text.chars() {
        let name = zeichen.to_uppercase().to_string();
        let mut ereignisse = match Key::from_name(&name) {
            Some(key) => taste(key, Modifiers::NONE),
            None => vec![],
        };
        ereignisse.insert(ereignisse.len().min(1), Event::Text(zeichen.into()));
        schritt(p, teil, ereignisse, &format!("nach „{zeichen}“"));
    }
}

fn loeschen(p: &mut Programm, teil: &str, anzahl: usize) {
    for _ in 0..anzahl {
        let ereignisse = taste(Key::Backspace, Modifiers::NONE);
        schritt(p, teil, ereignisse, "nach Rücktaste");
    }
}

fn schritt(p: &mut Programm, teil: &str, ereignisse: Vec<Event>, wann: &str) {
    p.bild(16.0, ereignisse);
    for _ in 0..3 {
        assert_eq!(gewaehlt(p), Some(feld(teil)), "{teil} {wann}");
        p.bild(16.0, vec![]);
    }
}

/// Was in einem Feld steht.
fn inhalt(p: &Programm, teil: &str) -> String {
    let knoten = knoten(p);
    let hier = knoten.iter().find(|k| k.author_id() == Some(teil));
    let hier = hier.unwrap_or_else(|| panic!("{teil} fehlt"));
    hier.value().unwrap_or_default().to_owned()
}

/// Alles, was ein Vorleseprogramm vom nächsten Bild erfährt.
fn knoten(p: &Programm) -> Vec<accesskit::Node> {
    p.ctx.enable_accesskit();
    let mut fenster = oberflaeche::rahmen::Fenster::neu(true);
    let eingabe = egui::RawInput {
        screen_rect: Some(GROESSE),
        time: Some(p.ms / 1000.0),
        ..Default::default()
    };
    let mut aus = p.ctx.run_ui(eingabe, |ui| {
        fenster.zeichnen(ui, &p.z, &p.bilder);
    });
    aus.textures_delta.clear();
    let update = aus.platform_output.accesskit_update.unwrap();
    update.nodes.into_iter().map(|(_, k)| k).collect()
}

fn masse(p: &Programm) -> (u32, u32) {
    let rahmen = &p.auswahl().rahmen;
    (rahmen.breite, rahmen.hoehe)
}

fn grund(p: &Programm, teil: &str) -> Option<egui::Color32> {
    let teile = aufgezeichnet(&p.ctx);
    teile.iter().find(|m| m.teil == teil).unwrap().grund
}

#[test]
fn karte_gleitet_zwischen_den_reitern_und_bleibt_im_platz() {
    let mut p = karte();
    let leiste = p.lage("tabs2").unwrap();
    let oben = p.lage("karteR").unwrap();
    assert_eq!(
        (oben.left(), oben.top(), oben.width()),
        (868.0, 76.0, 392.0)
    );
    for teil in [
        "gtab:bild",
        "gtab:quali",
        "gtab:auswahl",
        "gtab:ablage",
        "gtab:bild",
    ] {
        let vorher = p.lage("karteR").unwrap().height();
        klick(&mut p, teil);
        let mut hoehen = vec![vorher, p.lage("karteR").unwrap().height()];
        for _ in 0..40 {
            p.bild(16.0, vec![]);
            assert_eq!(p.lage("tabs2"), Some(leiste), "{teil}: Reiter stehen");
            let karte = p.lage("karteR").unwrap();
            assert_eq!(karte.min, oben.min, "{teil}");
            assert!(karte.bottom() <= GROESSE.bottom() - 112.0, "{teil}");
            hoehen.push(karte.height());
        }
        let ziel = hoehen[hoehen.len() - 1];
        let richtung = (ziel - vorher).signum();
        for paar in hoehen[1..].windows(2) {
            let um = paar[1] - paar[0];
            assert!(um * richtung >= -0.01, "{teil}: zurück um {um}");
        }
        assert!(
            (hoehen[1] - vorher).abs() < (ziel - vorher).abs() * 0.6,
            "{teil}: springt"
        );
    }
}

#[test]
fn schneller_wechsel_springt_nicht() {
    let mut p = karte();
    let mut vorher = p.lage("karteR").unwrap().height();
    let teile = ["gtab:bild", "gtab:ablage", "gtab:auswahl", "gtab:quali"];
    for i in 0..80 {
        let ort = p.lage(teile[i / 4 % 4]).unwrap().center();
        let ereignisse = match i % 4 {
            0 => vec![Event::PointerMoved(ort), knopf(ort, true)],
            1 => vec![knopf(ort, false)],
            _ => vec![],
        };
        p.bild(16.0, ereignisse);
        let jetzt = p.lage("karteR").unwrap().height();
        assert!((jetzt - vorher).abs() < 110.0, "Bild {i}: {vorher} {jetzt}");
        vorher = jetzt;
    }
}

#[test]
fn neue_auswahl_beginnt_beim_ersten_reiter() {
    let mut p = rahmen();
    assert!(p.lage("prf:0").is_some());
    // Kennungen neuer Auswahlen richten sich nach der Uhr, die hier sonst steht
    p.z.jetzt.uhr += std::time::Duration::from_secs(60);
    p.tun(Befehl::NeueAuswahl);
    p.ruhen();
    assert!(p.lage("prf:0").is_none() && p.lage("plauf:zusammen").is_some());
}

#[test]
fn name_wird_getippt_ohne_den_fokus_zu_verlieren() {
    let mut p = karte();
    let feld_lage = p.lage("feld").unwrap();
    let ort = feld_lage.center();
    p.bild(16.0, vec![Event::PointerMoved(ort), knopf(ort, true)]);
    p.bild(16.0, vec![knopf(ort, false)]);
    loeschen(&mut p, "pname", 20);
    p.bild(16.0, taste(Key::End, Modifiers::NONE));
    loeschen(&mut p, "pname", 20);
    assert_eq!(p.auswahl().name, "");
    // Buchstaben, die sonst Tasten sind, und ein Leerzeichen
    tippen(&mut p, "pname", "Jan zu Haus ü");
    assert_eq!(p.auswahl().name, "Jan zu Haus ü");
    tippen(&mut p, "pname", &"x".repeat(40));
    assert_eq!(p.auswahl().name.chars().count(), 40);
    assert_eq!(p.z.ansicht, Ansicht::Ordner);
    // Enter übernimmt nur, gestartet wird nicht
    p.bild(16.0, taste(Key::Enter, Modifiers::NONE));
    p.bild(16.0, vec![]);
    assert_eq!(p.z.ansicht, Ansicht::Ordner);
}

#[test]
fn masse_werden_getippt_auch_ueber_ungueltiges_hinweg() {
    for (teil, sonst) in [("rbr", "rho"), ("rho", "rbr")] {
        let mut p = rahmen();
        let hier = |p: &Programm| {
            if teil == "rbr" {
                masse(p).0
            } else {
                masse(p).1
            }
        };
        klick(&mut p, "rfneu");
        assert_eq!(gewaehlt(&p), Some(feld("rbr")), "Breite ist gleich gewählt");
        p.ruhen();
        assert_eq!(gewaehlt(&p), Some(feld("rbr")));
        if teil == "rho" {
            p.bild(16.0, taste(Key::Tab, Modifiers::NONE));
            p.bild(16.0, vec![]);
            loeschen(&mut p, teil, 5);
        }
        // Alles ist markiert, die erste Ziffer ersetzt es
        let alt = hier(&p);
        tippen(&mut p, teil, "1");
        assert_eq!((hier(&p), inhalt(&p, teil).as_str()), (alt, "1"));
        tippen(&mut p, teil, "9");
        assert_eq!((hier(&p), inhalt(&p, teil).as_str()), (alt, "19"));
        tippen(&mut p, teil, "2");
        assert_eq!(hier(&p), 192, "gilt sofort");
        loeschen(&mut p, teil, 1);
        assert_eq!((hier(&p), inhalt(&p, teil).as_str()), (192, "19"));
        loeschen(&mut p, teil, 2);
        assert_eq!((hier(&p), inhalt(&p, teil).as_str()), (192, ""));
        p.ruhen();
        assert_eq!(
            gewaehlt(&p),
            Some(feld(teil)),
            "leer und lange nichts getan"
        );
        assert_eq!(inhalt(&p, teil), "");
        // Zu groß wird begrenzt, steht aber da, wie getippt. Mehr als fünf Ziffern gehen nicht.
        tippen(&mut p, teil, "999999");
        assert_eq!((hier(&p), inhalt(&p, teil).as_str()), (20_000, "99999"));
        // Buchstaben ändern nichts
        loeschen(&mut p, teil, 1);
        tippen(&mut p, teil, "x");
        assert_eq!(hier(&p), 9999);
        // Beim Verlassen steht dort wieder, was gilt
        klick(&mut p, "psamm:quer");
        p.bild(16.0, vec![]);
        assert_ne!(gewaehlt(&p), Some(feld(teil)));
        assert_eq!(inhalt(&p, teil), "9999");
        assert!(!inhalt(&p, sonst).is_empty());
    }
}

#[test]
fn zwischenstand_wie_ein_bekannter_rahmen_schliesst_die_felder_nicht() {
    let mut p = rahmen();
    // Passt zu keinem Rahmen: Die Felder sind offen, ohne dass „Eigener“ gedrückt wurde
    p.tun(Befehl::RahmenSetzen(Rahmen::neu("", 1000, 768)));
    p.ruhen();
    let ort = p
        .ctx
        .read_response(feld("rbr"))
        .map(|r| r.rect.center())
        .unwrap();
    p.bild(16.0, vec![Event::PointerMoved(ort), knopf(ort, true)]);
    p.bild(16.0, vec![knopf(ort, false)]);
    p.bild(16.0, taste(Key::End, Modifiers::NONE));
    loeschen(&mut p, "rbr", 2);
    tippen(&mut p, "rbr", "24");
    assert_eq!(masse(&p), (1024, 768), "wie 8 Zoll");
    p.ruhen();
    assert_eq!(gewaehlt(&p), Some(feld("rbr")));
    tippen(&mut p, "rbr", "0");
    assert_eq!(masse(&p), (10_240, 768));
}

#[test]
fn verhaeltnis_ist_beim_tippen_sofort_zu_sehen() {
    let mut p = rahmen();
    klick(&mut p, "rfneu");
    p.ruhen();
    let steht = |p: &Programm, text: &str| {
        let teile = aufgezeichnet(&p.ctx);
        teile
            .iter()
            .filter_map(|m| m.text.as_ref())
            .any(|t| t.text == text)
    };
    assert!(steht(&p, "16:9"));
    tippen(&mut p, "rbr", "1440");
    assert!(steht(&p, "4:3"));
    loeschen(&mut p, "rbr", 4);
    tippen(&mut p, "rbr", "2000");
    assert!(steht(&p, "1,85:1"));
}

#[test]
fn eigene_masse_rollen_ganz_ins_bild() {
    let mut p = rahmen();
    klick(&mut p, "rfneu");
    p.ruhen();
    let karte = p.lage("karteR").unwrap();
    let merken = p.lage("rfsp").unwrap();
    assert!(merken.bottom() <= karte.bottom() - 16.0, "{merken} {karte}");
    assert!(p.lage("tabs2").unwrap().bottom() < p.lage("prf:4").unwrap().top());
}

#[test]
fn rahmen_merken_waehlen_und_entfernen() {
    let mut p = rahmen();
    klick(&mut p, "rfneu");
    p.ruhen();
    tippen(&mut p, "rbr", "1366");
    p.bild(16.0, taste(Key::Tab, Modifiers::NONE));
    p.bild(16.0, vec![]);
    loeschen(&mut p, "rho", 4);
    tippen(&mut p, "rho", "768");
    p.bild(16.0, taste(Key::Tab, Modifiers::NONE));
    p.bild(16.0, vec![]);
    tippen(&mut p, "rna", "Rahmen von Oma");
    // Auch der Name bleibt beim Leeren gewählt
    loeschen(&mut p, "rna", 14);
    tippen(&mut p, "rna", "Rahmen von Oma");
    klick(&mut p, "rfsp");
    p.ruhen();
    let oma = Rahmen::neu("Rahmen von Oma", 1366, 768);
    assert_eq!(p.z.einstellungen.rahmen, std::slice::from_ref(&oma));
    assert_eq!(p.auswahl().rahmen, oma);
    assert!(p.lage("rfsp").is_none(), "Felder sind wieder zu");
    let an = grund(&p, "prf:5");
    assert_eq!(an, grund(&p, "psamm:beides"), "der gemerkte ist gewählt");

    klick(&mut p, "prf:1");
    p.ruhen();
    assert_eq!(p.auswahl().rahmen, Rahmen::neu("4K", 3840, 2160));
    klick(&mut p, "prf:5");
    p.ruhen();
    assert_eq!(p.auswahl().rahmen, oma);
    klick(&mut p, "rfweg:5");
    p.ruhen();
    assert!(p.z.einstellungen.rahmen.is_empty());
    assert_eq!(p.auswahl().rahmen, oma, "die Auswahl behält ihn");
    assert_eq!(grund(&p, "rfneu"), an, "gilt jetzt als eigener");
    assert_eq!(inhalt(&p, "rbr"), "1366");
}

#[test]
fn ohne_namen_heisst_ein_rahmen_nach_seinen_massen() {
    let mut p = rahmen();
    klick(&mut p, "rfneu");
    p.ruhen();
    tippen(&mut p, "rbr", "1500");
    klick(&mut p, "rfsp");
    assert_eq!(
        p.z.einstellungen.rahmen,
        [Rahmen::neu("1500 × 1080", 1500, 1080)]
    );
}

#[test]
fn kreuz_zum_entfernen_liegt_nicht_auf_dem_namen() {
    let mut p = rahmen();
    for name in [
        "Bad",
        "Ein ziemlich langer Name",
        "WWWWWWWWWWWWWWWWWWWWWWWW",
    ] {
        p.tun(Befehl::RahmenMerken(Rahmen::neu(name, 1500, 900)));
    }
    p.ruhen();
    for nr in 5..8 {
        let kreuz = p.lage(&format!("rfweg:{nr}")).unwrap();
        let karte = p.lage(&format!("prf:{nr}")).unwrap();
        assert!(karte.contains_rect(kreuz));
        for m in aufgezeichnet(&p.ctx) {
            if m.teil == "text" && karte.contains_rect(m.lage) {
                assert!(!m.lage.intersects(kreuz), "{m:?}");
            }
        }
    }
    // Vorgelesen wird trotzdem der ganze Name
    let namen: Vec<_> = knoten(&p)
        .iter()
        .filter_map(|k| k.label().map(str::to_owned))
        .collect();
    assert!(namen.iter().any(|n| n == "Ein ziemlich langer Name"));
    assert!(
        namen
            .iter()
            .any(|n| n == "Ein ziemlich langer Name entfernen")
    );
}

#[test]
fn zielmenge_in_schritten_und_getippt() {
    let mut p = karte();
    assert_eq!(p.auswahl().ziel, None);
    klick(&mut p, "pziel");
    p.ruhen();
    assert_eq!(p.auswahl().ziel, Some(10));
    klick(&mut p, "pzahl:1");
    klick(&mut p, "pzahl:1");
    klick(&mut p, "pzahl:-1");
    assert_eq!(p.auswahl().ziel, Some(11));
    let wert = "pzahl:wert";
    for (text, ziel) in [("25", 25), ("0", 1), ("99999", 9999), ("", 9999), ("7", 7)] {
        let ort = p
            .ctx
            .read_response(feld(wert))
            .map(|r| r.rect.center())
            .unwrap();
        p.bild(16.0, vec![Event::PointerMoved(ort), knopf(ort, true)]);
        p.bild(16.0, vec![knopf(ort, false)]);
        p.bild(16.0, taste(Key::A, Modifiers::COMMAND));
        loeschen(&mut p, wert, 1);
        tippen(&mut p, wert, text);
        p.bild(16.0, taste(Key::Enter, Modifiers::NONE));
        p.bild(16.0, vec![]);
        assert_eq!(p.auswahl().ziel, Some(ziel), "{text:?}");
    }
    // Aus und wieder an: Die Zahl ist noch da
    klick(&mut p, "pziel");
    p.ruhen();
    assert_eq!(p.auswahl().ziel, None);
    assert!(p.lage("pzahl:1").is_none());
    klick(&mut p, "pziel");
    assert_eq!(p.auswahl().ziel, Some(7));
}

#[test]
fn erreichte_zielmenge_wird_gemeldet() {
    let mut p = karte();
    klick(&mut p, "pziel");
    p.ruhen();
    for _ in 0..8 {
        klick(&mut p, "pzahl:-1");
    }
    assert_eq!(p.auswahl().ziel, Some(2));
    p.tun(Befehl::Starten);
    p.ruhen();
    let satz = "Ziel erreicht: 2 Bilder. Du kannst weiter aussuchen oder sie ansehen.";
    let mut zu_sehen = Vec::new();
    for _ in 0..3 {
        let zeit = Zeit {
            ms: p.ms as u64,
            ..p.z.jetzt
        };
        let auftraege = anwenden(&mut p.z, Befehl::Entscheiden(Entscheidung::Ja), zeit);
        let hinweise: Vec<Hinweis> = auftraege
            .into_iter()
            .filter_map(|a| match a {
                Auftrag::Hinweis(h) => Some(h),
                _ => None,
            })
            .collect();
        zu_sehen.push(hinweise.contains(&Hinweis::ZielErreicht(2)));
        p.fenster.melden(hinweise);
        p.bild(400.0, vec![]);
        p.bild(400.0, vec![]);
        if zu_sehen.len() == 2 {
            let teile = aufgezeichnet(&p.ctx);
            let texte: Vec<_> = teile.iter().filter_map(|m| m.text.as_ref()).collect();
            assert!(texte.iter().any(|t| t.text == satz));
        }
    }
    assert_eq!(zu_sehen, [false, true, false], "genau einmal");
}

#[test]
fn ablauf_sammeln_und_volle_aufloesung_mit_der_maus() {
    let mut p = karte();
    klick(&mut p, "plauf:nacheinander");
    assert_eq!(p.auswahl().ablauf, Ablauf::Nacheinander);
    klick(&mut p, "plauf:zusammen");
    assert_eq!(p.auswahl().ablauf, Ablauf::Zusammen);
    klick(&mut p, "gtab:bild");
    p.ruhen();
    for (teil, art) in [
        ("psamm:quer", Sammeln::Quer),
        ("psamm:hoch", Sammeln::Hochkant),
        ("psamm:beides", Sammeln::Beides),
    ] {
        klick(&mut p, teil);
        assert_eq!(p.auswahl().sammeln, art);
    }
    for (nr, (name, breite, hoehe)) in kern::auswahl::RAHMEN.into_iter().enumerate().rev() {
        klick(&mut p, &format!("prf:{nr}"));
        assert_eq!(p.auswahl().rahmen, Rahmen::neu(name, breite, hoehe));
    }
    klick(&mut p, "pvoll");
    assert!(p.auswahl().volle_aufloesung);
    klick(&mut p, "pvoll");
    assert!(!p.auswahl().volle_aufloesung);
}

/// Geht mit Tab weiter, bis `teil` gewählt ist, und merkt sich den Weg.
fn mit_tab(p: &mut Programm, teil: &str) {
    for _ in 0..40 {
        if gewaehlt(p) == Some(feld(teil)) {
            return;
        }
        p.bild(16.0, taste(Key::Tab, Modifiers::NONE));
        p.bild(16.0, vec![]);
    }
    panic!("{teil} ist mit Tab nicht zu erreichen");
}

fn druecken(p: &mut Programm, teil: &str, key: Key) {
    mit_tab(p, teil);
    p.bild(16.0, taste(key, Modifiers::NONE));
    p.bild(16.0, vec![]);
}

#[test]
fn alles_geht_mit_der_tastatur() {
    let mut p = karte();
    druecken(&mut p, "plauf:nacheinander", Key::Space);
    assert_eq!(p.auswahl().ablauf, Ablauf::Nacheinander);
    druecken(&mut p, "pziel", Key::Enter);
    assert_eq!(p.auswahl().ziel, Some(10));
    druecken(&mut p, "pzahl:1", Key::Enter);
    assert_eq!(p.auswahl().ziel, Some(11));
    druecken(&mut p, "gtab:bild", Key::Enter);
    p.ruhen();
    assert_eq!(gewaehlt(&p), Some(feld("gtab:bild")), "bleibt beim Reiter");
    druecken(&mut p, "psamm:hoch", Key::Space);
    assert_eq!(p.auswahl().sammeln, Sammeln::Hochkant);
    druecken(&mut p, "prf:3", Key::Enter);
    assert_eq!(masse(&p), (1024, 768));
    druecken(&mut p, "rfneu", Key::Enter);
    p.ruhen();
    assert_eq!(gewaehlt(&p), Some(feld("rbr")));
    tippen(&mut p, "rbr", "800");
    druecken(&mut p, "rfsp", Key::Enter);
    assert_eq!(gewaehlt(&p), Some(feld("rfneu")), "nicht verloren");
    p.ruhen();
    assert_eq!(p.z.einstellungen.rahmen.len(), 1);
    druecken(&mut p, "rfweg:5", Key::Space);
    assert!(p.z.einstellungen.rahmen.is_empty());
    p.ruhen();
    assert_eq!(gewaehlt(&p), Some(feld("rfneu")), "nicht verloren");
    assert_eq!(masse(&p), (800, 768));
    druecken(&mut p, "pvoll", Key::Space);
    assert!(p.auswahl().volle_aufloesung);
    assert_eq!(p.z.ansicht, Ansicht::Ordner, "Enter hat nie gestartet");
    // Was gewählt ist, liegt im sichtbaren Teil der Karte
    let karte = p.lage("karteR").unwrap();
    p.ruhen();
    let sichtbar = Rect::from_min_max(p.lage("tabs2").unwrap().left_bottom(), karte.max);
    assert!(sichtbar.contains_rect(p.lage("pvoll").unwrap()));
}

#[test]
fn vorleseprogramme_kennen_jeden_namen() {
    let mut p = karte();
    klick(&mut p, "pziel");
    p.ruhen();
    let namen = |p: &Programm, soll: &[(&str, &str)]| {
        let alle = knoten(p);
        for (teil, name) in soll {
            let hier = alle.iter().find(|k| k.author_id() == Some(teil));
            let hier = hier.unwrap_or_else(|| panic!("{teil} fehlt"));
            assert_eq!(hier.label(), Some(*name), "{teil}");
        }
    };
    namen(
        &p,
        &[
            ("gtab:auswahl", "Auswahl"),
            ("gtab:bild", "Rahmen"),
            ("gtab:ablage", "Ablage"),
            ("gtab:quali", "Qualität"),
            ("pname", "Name der Auswahl"),
            ("plauf:zusammen", "In einem Durchgang"),
            ("plauf:nacheinander", "Nacheinander"),
            ("pziel", "Zielmenge"),
            ("pzahl:-1", "Eins weniger"),
            ("pzahl:wert", "Anzahl eintippen"),
            ("pzahl:1", "Eins mehr"),
        ],
    );
    klick(&mut p, "gtab:bild");
    p.ruhen();
    p.tun(Befehl::RahmenMerken(Rahmen::neu("Oma", 1366, 768)));
    p.ruhen();
    klick(&mut p, "rfneu");
    p.ruhen();
    namen(
        &p,
        &[
            ("psamm:beides", "Beide"),
            ("psamm:quer", "Nur quer"),
            ("psamm:hoch", "Nur hochkant"),
            ("prf:0", "Full HD"),
            ("prf:1", "4K"),
            ("prf:5", "Oma"),
            ("rfweg:5", "Oma entfernen"),
            ("rfneu", "Eigener"),
            ("rbr", "Breite"),
            ("rho", "Höhe"),
            ("rna", "Name"),
            ("rfsp", "Merken"),
            ("pvoll", "Volle Auflösung behalten"),
        ],
    );
}

#[test]
fn ruht_wenn_sich_nichts_bewegt() {
    let mut p = rahmen();
    klick(&mut p, "rfneu");
    p.ruhen();
    p.bild(16.0, taste(Key::Escape, Modifiers::NONE));
    p.ruhen();
    assert!(
        !p.ctx.has_requested_repaint(),
        "zeichnet ohne Anlass weiter"
    );
}

/// Der blinkende Schreibstrich verlangt sonst immer wieder ein Bild.
fn ohne_blinken(p: &Programm) {
    p.ctx
        .all_styles_mut(|s| s.visuals.text_cursor.blink = false);
}

/// Zeichnet wie das echte Fenster nur weiter, solange es jemand verlangt.
fn bis_ruhe(p: &mut Programm) {
    for _ in 0..200 {
        if !p.ctx.has_requested_repaint() {
            return;
        }
        ohne_blinken(p);
        p.bild(16.0, vec![]);
    }
    panic!("kommt nicht zur Ruhe");
}

/// Antippen: Drücken und Loslassen kommen im selben Bild an.
fn tippen_auf(p: &mut Programm, teil: &str) {
    let ort = p.lage(teil).unwrap_or_else(|| panic!("{teil} fehlt"));
    let ort = ort.center();
    ohne_blinken(p);
    p.bild(
        16.0,
        vec![
            Event::PointerMoved(ort),
            knopf(ort, true),
            knopf(ort, false),
        ],
    );
}

fn antippen(p: &mut Programm, teil: &str) {
    tippen_auf(p, teil);
    bis_ruhe(p);
}

/// Was im Feld zu sehen ist, ohne dafür noch einmal zu zeichnen.
fn zu_sehen(p: &Programm, teil: &str) -> String {
    let ort = p.ctx.read_response(feld(teil)).unwrap().rect.center();
    let teile = aufgezeichnet(&p.ctx);
    let hier = teile
        .iter()
        .find(|m| m.teil == "feld" && m.lage.contains(ort));
    let text = hier.unwrap_or_else(|| panic!("{teil} fehlt")).text.clone();
    text.map(|t| t.text).unwrap_or_default()
}

fn in_feld(p: &mut Programm, teil: &str) {
    let ort = p.ctx.read_response(feld(teil)).unwrap().rect.center();
    p.bild(16.0, vec![Event::PointerMoved(ort), knopf(ort, true)]);
    p.bild(16.0, vec![knopf(ort, false)]);
    p.bild(16.0, taste(Key::A, Modifiers::COMMAND));
    assert_eq!(gewaehlt(p), Some(feld(teil)));
}

/// Über die Startseite zu einer neuen Auswahl.
fn andere_auswahl(p: &mut Programm) {
    antippen(p, "heim");
    assert_eq!(p.z.ansicht, Ansicht::Start);
    p.z.jetzt.uhr += std::time::Duration::from_secs(60);
    p.tun(Befehl::NeueAuswahl);
    p.bild(16.0, vec![]);
    bis_ruhe(p);
}

fn mit_uebergaengen(p: &mut Programm, art: Uebergaenge) {
    p.z.einstellungen.aussehen.uebergaenge = art;
    p.ruhen();
}

const UEBERGAENGE: [Uebergaenge; 2] = [Uebergaenge::Aus, Uebergaenge::Weich];

#[test]
fn ungemerkter_name_bleibt_bei_seiner_auswahl() {
    for art in UEBERGAENGE {
        let mut p = rahmen();
        mit_uebergaengen(&mut p, art);
        antippen(&mut p, "rfneu");
        in_feld(&mut p, "rna");
        tippen(&mut p, "rna", "Oma");
        assert_eq!(zu_sehen(&p, "rna"), "Oma");
        andere_auswahl(&mut p);
        antippen(&mut p, "gtab:bild");
        antippen(&mut p, "rfneu");
        assert_eq!(zu_sehen(&p, "rna"), "", "{art:?}");
    }
}

#[test]
fn zwischenstand_der_masse_endet_mit_dem_reiter() {
    for art in UEBERGAENGE {
        for (teil, gilt) in [("rbr", "1920"), ("rho", "1080")] {
            for text in ["19", ""] {
                let mut p = rahmen();
                mit_uebergaengen(&mut p, art);
                antippen(&mut p, "rfneu");
                in_feld(&mut p, teil);
                loeschen(&mut p, teil, 1);
                tippen(&mut p, teil, text);
                antippen(&mut p, "gtab:auswahl");
                tippen_auf(&mut p, "gtab:bild");
                // Auch nicht für ein einziges Bild
                for bild in 0..4 {
                    if p.lage("rfsp").is_some() {
                        let steht = zu_sehen(&p, teil);
                        assert_eq!(steht, gilt, "{teil} „{text}“ {art:?}, Bild {bild}");
                    }
                    p.bild(16.0, vec![]);
                }
                assert!(p.lage("rfsp").is_some());
            }
        }
    }
}

#[test]
fn zwischenstand_der_masse_geht_nicht_in_eine_andere_auswahl() {
    for art in UEBERGAENGE {
        for text in ["19", ""] {
            let mut p = rahmen();
            mit_uebergaengen(&mut p, art);
            antippen(&mut p, "rfneu");
            in_feld(&mut p, "rho");
            loeschen(&mut p, "rho", 1);
            tippen(&mut p, "rho", text);
            // Ohne Umweg, als bliebe das Feld dabei gewählt
            p.z.jetzt.uhr += std::time::Duration::from_secs(60);
            p.tun(Befehl::NeueAuswahl);
            p.tun(Befehl::RahmenSetzen(Rahmen::neu("", 1500, 900)));
            p.bild(16.0, vec![]);
            bis_ruhe(&mut p);
            tippen_auf(&mut p, "gtab:bild");
            for bild in 0..4 {
                if p.lage("rfsp").is_some() {
                    let steht = zu_sehen(&p, "rho");
                    assert_eq!(steht, "900", "„{text}“ {art:?}, Bild {bild}");
                }
                p.bild(16.0, vec![]);
            }
            assert!(p.lage("rfsp").is_some());
        }
    }
}

#[test]
fn getippte_zielmenge_gilt_auch_wenn_das_feld_verschwindet() {
    for art in UEBERGAENGE {
        for weg in ["gtab:bild", "heim", "pziel"] {
            let mut p = karte();
            // Eine begonnene Auswahl, denn die Startseite verwirft Entwürfe
            let begonnen = p.z.entwurf.take().unwrap();
            p.z.offen = Some(begonnen.id.clone());
            p.z.auswahlen.insert(0, begonnen);
            mit_uebergaengen(&mut p, art);
            antippen(&mut p, "pziel");
            in_feld(&mut p, "pzahl:wert");
            tippen(&mut p, "pzahl:wert", "25");
            antippen(&mut p, weg);
            assert_eq!(p.z.auswahlen[0].ziel_zuletzt, 25, "{weg} {art:?}");
        }
    }
}

#[test]
fn rueckgaengig_im_feld_holt_nichts_aus_einer_anderen_auswahl() {
    for teil in ["pname", "rna"] {
        let mut p = karte();
        let oeffnen = |p: &mut Programm| {
            if teil == "rna" {
                antippen(p, "gtab:bild");
                antippen(p, "rfneu");
            }
        };
        oeffnen(&mut p);
        in_feld(&mut p, teil);
        tippen(&mut p, teil, "Oma");
        p.ruhen();
        andere_auswahl(&mut p);
        oeffnen(&mut p);
        let vorher = zu_sehen(&p, teil);
        in_feld(&mut p, teil);
        p.bild(16.0, taste(Key::Z, Modifiers::COMMAND));
        bis_ruhe(&mut p);
        assert_eq!(zu_sehen(&p, teil), vorher, "{teil}");
    }
}

#[test]
fn zwischenstand_der_masse_endet_beim_verlassen_des_felds() {
    for art in UEBERGAENGE {
        for (teil, gilt) in [("rbr", "1920"), ("rho", "1080")] {
            for text in ["19", ""] {
                let mut p = rahmen();
                mit_uebergaengen(&mut p, art);
                antippen(&mut p, "rfneu");
                in_feld(&mut p, teil);
                loeschen(&mut p, teil, 1);
                tippen(&mut p, teil, text);
                // Schon gewählt, das ändert also nichts und fordert auch nichts an
                antippen(&mut p, "psamm:beides");
                assert_eq!(zu_sehen(&p, teil), gilt, "{teil} „{text}“ {art:?}");
            }
        }
    }
}
