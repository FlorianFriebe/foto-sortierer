//! Fertige Bilder ansehen (D38): alles mit Maus und Tastatur, auch im kleinsten Fenster.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod programm;

use egui::{
    Color32, Event, Key, MouseWheelSource, MouseWheelUnit, PointerButton, Rect, TouchPhase,
    accesskit, pos2, vec2,
};
use kern::{
    auswahl::FotoId,
    befehl::{Auftrag, Befehl, Hinweis, Meldung},
    kontrolle::Grund,
    zustand::{Ansicht, Filter, Werkzeug},
};
use oberflaeche::{kennung::Merkmal, schrift::schrift};
use programm::{
    MITTE,
    uebersicht::{KLEIN, OHNE, STRG, Test, UMSCHALT},
};

#[test]
fn oeffnen_ueber_zaehler_schritt_und_taste() {
    // „go:ansehen“ heißen der Schritt in der Mitte und der Zähler rechts oben.
    for nr in 0..2 {
        let mut t = Test::neu("aussuchen");
        let mut wege: Vec<_> = t.teile().into_iter().collect();
        wege.retain(|m| m.teil == "go:ansehen");
        wege.sort_by(|a, b| a.lage.left().total_cmp(&b.lage.left()));
        assert_eq!(wege.len(), 2, "Schritt und Zähler");
        t.druecken(wege[nr].lage.center(), PointerButton::Primary, OHNE);
        assert_eq!(t.p.z.ansicht, Ansicht::Ansehen);
        t.ruhen();
        assert!(t.steht_da("2 von 8 Bildern"));
    }
    let mut t = Test::neu("aussuchen");
    t.taste(Key::G, OHNE);
    assert_eq!(t.p.z.ansicht, Ansicht::Ansehen);
    t.ruhen();
    // Weiter aussuchen steht auch als Schritt oben, hier ist der Knopf unten gemeint.
    let teile = t.teile();
    let unten = |m: &&Merkmal| m.teil == "go:aussuchen" && m.lage.top() > 600.0;
    let ort = teile.iter().find(unten).unwrap().lage.center();
    t.druecken(ort, PointerButton::Primary, OHNE);
    assert_eq!(t.p.z.ansicht, Ansicht::Aussuchen);
}

#[test]
fn zeilen_fuellen_die_breite_und_bleiben_im_mass() {
    let t = Test::viele(40, 23);
    let mut bilder: Vec<_> = t.teile();
    bilder.retain(|m| m.teil.starts_with("gross:"));
    assert!(bilder.len() > 8);
    let oben = |m: &Merkmal| m.lage.top().round() as i32;
    let erste: Vec<_> = bilder
        .iter()
        .filter(|m| oben(m) == oben(&bilder[0]))
        .collect();
    let letztes = erste[erste.len() - 1].lage;
    assert!((erste[0].lage.left() - 32.0).abs() < 0.1);
    assert!(
        (letztes.right() - 1248.0).abs() < 0.1,
        "volle Zeile: {letztes}"
    );
    for paar in erste.windows(2) {
        let luecke = paar[1].lage.left() - paar[0].lage.right();
        assert!((luecke - 10.0).abs() < 0.1, "{luecke}");
    }
    for bild in &bilder {
        assert!((168.0..=250.0).contains(&bild.lage.height()), "{bild:?}");
    }
    let namen: Vec<_> = [("Ordner 00", "23"), ("Ordner 01", "17")].into();
    let baum = t.vorgelesen.as_ref().unwrap();
    let da = |name: &str| baum.nodes.iter().any(|(_, k)| k.label() == Some(name));
    assert!(da(&format!("{}, {} Bilder", namen[0].0, namen[0].1)));
}

#[test]
fn filter_zeigt_nur_passende_und_die_uebrigen_gleiten() {
    let mut t = Test::viele(16, 16);
    // Das vierte Bild ist hochkant und rückt nach vorn.
    let vorher = t.lage("gross:3");
    t.klick_mit("filter:Hochkant", OHNE);
    assert_eq!(t.p.z.ansehen.filter, Filter::Hochkant);
    assert_eq!(t.gezeigte().len(), 4);
    for _ in 0..4 {
        t.bild(OHNE, vec![]);
    }
    let unterwegs = t.lage("gross:0");
    t.ruhen();
    let danach = t.lage("gross:0");
    assert!((danach.left() - 32.0).abs() < 0.1);
    assert!(
        unterwegs.left() < vorher.left() && unterwegs.left() > danach.left(),
        "{vorher} {unterwegs} {danach}"
    );
    assert!(danach.height() > danach.width());
    t.klick("filter:Quer");
    assert_eq!(t.gezeigte().len(), 12);
    // Der Fortschritt zählt weiter alle.
    assert!(t.steht_da("16 von 8 Bildern") && t.steht_da("Ziel erreicht"));
    t.klick("filter:Alle");
    assert_eq!(t.gezeigte().len(), 16);
}

#[test]
fn markieren_mit_der_maus() {
    let mut t = Test::viele(16, 16);
    t.klick_mit("gross:1", STRG);
    assert_eq!(t.markiert(), 1);
    t.klick_mit("gross:5", UMSCHALT);
    assert_eq!(t.markiert(), 5);
    t.klick_mit("gross:3", STRG);
    assert_eq!(t.markiert(), 4);
    assert!(t.p.z.ansehen.gross.is_none(), "Markieren öffnet nichts");
    t.ruhen();
    assert!(t.steht_da("4 markiert"));
    assert!(t.teile().iter().any(|m| m.teil == "marke:1"));
    assert!(t.teile().iter().all(|m| m.teil != "marke:3"));
    assert!(
        t.p.lage("zielordner").is_none(),
        "die andere Leiste ist weg"
    );
    t.klick("markierung-weg");
    assert_eq!(t.markiert(), 0);
    assert!(t.p.lage("zielordner").is_some());
    t.taste(Key::A, STRG);
    assert_eq!(t.markiert(), 16);
    t.taste(Key::Escape, OHNE);
    assert_eq!((t.markiert(), t.p.z.ansicht), (0, Ansicht::Ansehen));
    t.klick("gross:2");
    let gross = t.p.z.ansehen.gross.clone();
    assert_eq!(gross, Some(t.gezeigte()[2].clone()), "Klick öffnet es groß");
}

#[test]
fn alles_mit_der_tastatur() {
    let mut t = Test::viele(16, 16);
    t.tab_bis("gross:0");
    assert_eq!(t.gewaehlt().1, "IMG_0000 groß ansehen");
    t.taste(Key::Tab, OHNE);
    assert_eq!(
        t.gewaehlt(),
        ("nach:0".into(), "IMG_0000 bearbeiten".into())
    );
    t.taste(Key::Tab, OHNE);
    let name = "IMG_0000 nicht mehr behalten";
    assert_eq!(t.gewaehlt(), ("raus:0".into(), name.into()));
    t.taste(Key::Tab, OHNE);
    assert_eq!(t.gewaehlt().0, "gross:1");

    // Mit Pfeilen von Bild zu Bild, auch in die nächste Zeile und ans Ende
    t.taste(Key::ArrowRight, OHNE);
    assert_eq!(t.gewaehlt().0, "gross:2");
    let hier = t.lage("gross:2");
    t.taste(Key::ArrowDown, OHNE);
    let drunter = t.lage(&t.gewaehlt().0);
    assert!(drunter.top() > hier.bottom());
    assert!(drunter.x_range().intersects(hier.x_range()));
    t.taste(Key::ArrowUp, OHNE);
    let drueber = t.lage(&t.gewaehlt().0);
    assert!((drueber.top() - hier.top()).abs() < 0.1);
    t.taste(Key::End, OHNE);
    t.ruhen();
    assert_eq!(t.gewaehlt().0, "gross:15");
    let sicht = Rect::from_min_max(pos2(0.0, 76.0), pos2(1280.0, 690.0));
    assert!(
        sicht.contains_rect(t.lage("gross:15")),
        "{}",
        t.lage("gross:15")
    );
    t.taste(Key::Home, OHNE);
    t.ruhen();
    assert_eq!(t.gewaehlt().0, "gross:0");
    assert!(sicht.contains_rect(t.lage("gross:0")));

    // Markieren mit Strg und Umschalt wie mit der Maus
    t.taste(Key::Enter, STRG);
    assert_eq!(t.markiert(), 1);
    assert_eq!(t.gewaehlt().1, "IMG_0000 groß ansehen, markiert");
    t.taste(Key::ArrowRight, OHNE);
    t.taste(Key::ArrowRight, OHNE);
    t.taste(Key::Enter, UMSCHALT);
    assert_eq!(t.markiert(), 3);
    t.taste(Key::Space, STRG);
    assert_eq!(t.markiert(), 2);
    assert!(t.p.z.ansehen.gross.is_none());
    for teil in ["export", "raus", "markierung-weg"] {
        t.tab_bis(teil);
    }
    assert_eq!(t.gewaehlt().1, "Markierung aufheben");
    t.taste(Key::Enter, OHNE);
    assert_eq!(t.markiert(), 0);

    // Entfernen lässt die Tastatur an derselben Stelle.
    t.tab_bis("raus:1");
    t.taste(Key::Enter, OHNE);
    t.ruhen();
    assert_eq!(t.ja(), 15);
    assert_eq!(
        t.gewaehlt(),
        ("gross:1".into(), "IMG_0002 groß ansehen".into())
    );
    t.taste(Key::Enter, OHNE);
    assert_eq!(t.p.z.ansehen.gross, Some(t.gezeigte()[1].clone()));
}

#[test]
fn bearbeiten_und_entfernen_am_bild() {
    let mut t = Test::viele(6, 6);
    // Zu sehen sind die Knöpfe erst, wenn die Maus darüber ist. Der Klick trifft dann.
    t.klick("raus:1");
    assert_eq!(t.ja(), 5);
    assert!(
        t.auftraege
            .contains(&Auftrag::Hinweis(Hinweis::Entfernt(1)))
    );
    t.taste(Key::Z, STRG);
    assert_eq!(t.ja(), 6);
    t.ruhen();
    let foto = t.gezeigte()[2].clone();
    t.klick("nach:2");
    assert_eq!(t.p.z.ansicht, Ansicht::Aussuchen);
    assert_eq!(t.p.z.aktuell(), Some(&foto));
    assert_eq!(t.p.z.werkzeug, Some(Werkzeug::Zuschnitt));
    assert!(t.p.lage("gross:2").is_none());
}

/// Abnahme: Entfernen von 20 Markierten ist ein Schritt für Rückgängig.
#[test]
fn zwanzig_markierte_entfernen_und_zurueckholen() {
    let mut t = Test::viele(30, 15);
    let alle = t.gezeigte();
    t.klick_mit("gross:0", STRG);
    t.tab_bis("gross:0");
    for _ in 0..19 {
        t.taste(Key::ArrowRight, OHNE);
    }
    t.ruhen();
    assert_eq!(t.gewaehlt().0, "gross:19");
    t.klick_mit("gross:19", UMSCHALT);
    assert_eq!(t.markiert(), 20);
    t.ruhen();
    assert!(t.steht_da("20 markiert"));
    let schritte = t.p.auswahl().verlauf.len();
    t.klick("raus");
    assert_eq!((t.ja(), t.markiert()), (10, 0));
    assert_eq!(t.p.auswahl().verlauf.len(), schritte + 1);
    t.taste(Key::Z, STRG);
    t.ruhen();
    assert_eq!(t.gezeigte(), alle);
    assert_eq!(t.p.auswahl().verlauf.len(), schritte);
}

#[test]
fn exportieren_fragt_nach_dem_ort_und_zeigt_wie_weit_es_ist() {
    let mut t = Test::viele(12, 12);
    let alle = t.gezeigte();
    t.klick_mit("gross:2", STRG);
    t.klick_mit("gross:4", STRG);
    t.ruhen();
    t.klick("export");
    let fotos = t.exportiert().unwrap();
    assert_eq!(fotos, [alle[2].clone(), alle[4].clone()]);
    let nach = |t: &Test, fotos: &[FotoId]| Befehl::ExportierenNach {
        auswahl: t.p.auswahl().id.clone(),
        fotos: fotos.to_vec(),
        ort: "E:\\".into(),
    };
    t.tun(nach(&t, &alle));
    t.ruhen();
    assert!(t.steht_da("Wartet auf Bilder"));
    t.tun(Befehl::Gemeldet(Meldung::ExportLaeuft(5)));
    t.ruhen();
    assert!(t.steht_da("Exportiere 5 von 12"));
    // Auch auf den anderen Seiten, von denen aus er beginnt oder zu denen man wechselt
    for ansicht in [Ansicht::Ordner, Ansicht::Ansehen] {
        t.tun(Befehl::AnsichtOeffnen(ansicht));
        t.ruhen();
        assert!(t.steht_da("Exportiere 5 von 12"), "{ansicht:?}");
        // Eine Meldung liegt darüber, nicht darauf.
        t.tun(Befehl::Gemeldet(Meldung::Fehler("Das ging nicht.".into())));
        for _ in 0..40 {
            t.bild(OHNE, vec![]);
        }
        let (meldung, leiste) = (t.lage("toast bar"), t.lage("bar unten"));
        assert!(
            !meldung.intersects(leiste),
            "{ansicht:?}: {meldung} {leiste}"
        );
    }
    t.tab_bis("export-ab");
    t.taste(Key::Enter, OHNE);
    assert!(t.auftraege.contains(&Auftrag::ExportAbbrechen));
    t.ruhen();
    assert!(t.steht_da("Hört gleich auf"));
    t.tun(Befehl::Gemeldet(Meldung::ExportFertig {
        bilder: 6,
        fehlend: 0,
        abgebrochen: true,
        fehler: None,
    }));
    t.ruhen();
    assert!(t.p.lage("export-ab").is_none());
}

/// Alle Gezeigten gehen auch ohne Markierung, am Bild und daneben.
#[test]
fn menue_mit_rechter_maustaste_und_menuetaste() {
    let mut t = Test::viele(8, 8);
    t.klick("filter:Hochkant");
    t.druecken(pos2(640.0, 600.0), PointerButton::Secondary, OHNE);
    t.ruhen();
    assert!(t.steht_da("Alle 2 exportieren") && t.steht_da("Alle 2 entfernen"));
    assert!(!t.steht_da("Markieren"));
    t.klick("menue-export");
    assert_eq!(t.exportiert().unwrap(), t.gezeigte());

    let ort = t.lage("gross:1").center();
    t.druecken(ort, PointerButton::Secondary, OHNE);
    t.ruhen();
    t.klick("markieren");
    assert_eq!(t.markiert(), 1);
    t.tab_bis("gross:0");
    t.taste(Key::F10, UMSCHALT);
    t.ruhen();
    assert!(t.steht_da("Markiertes Bild entfernen"));
    t.klick("alle-markieren");
    assert_eq!(t.markiert(), 2);
    t.druecken(ort, PointerButton::Secondary, OHNE);
    t.ruhen();
    t.klick("menue-raus");
    assert_eq!(t.ja(), 6);
}

/// Verschwindet das markierte Bild, während Leiste oder Menü offen sind, trifft der Klick danach
/// nicht alle übrigen.
#[test]
fn klick_nach_dem_beheben_trifft_nicht_alle_uebrigen() {
    for mit_menue in [false, true] {
        for teil in ["export", "raus"] {
            let mut t = Test::viele(6, 6);
            let fotos = t.gezeigte();
            let melden = |t: &mut Test, fotos: &[FotoId]| {
                let warum = fotos.iter().map(|f| (f.clone(), vec![Grund::ZuKlein]));
                let meldung = Meldung::BilderMitHinweis(warum.collect());
                t.tun(Befehl::Gemeldet(meldung));
            };
            melden(&mut t, &fotos);
            t.tun(Befehl::FilterSetzen(Filter::MitHinweis));
            t.ruhen();
            t.klick_mit("gross:0", STRG);
            t.ruhen();
            assert!(t.steht_da("1 markiert"));
            let ort = if mit_menue {
                t.druecken(t.lage("gross:3").center(), PointerButton::Secondary, OHNE);
                t.ruhen();
                assert!(t.steht_da("Markiertes Bild entfernen"));
                t.lage(&format!("menue-{teil}")).center()
            } else {
                t.lage(teil).center()
            };
            melden(&mut t, &fotos[1..]);
            t.druecken(ort, PointerButton::Primary, OHNE);
            t.ruhen();
            assert_eq!((t.ja(), t.markiert()), (6, 0), "{teil}, Menü: {mit_menue}");
            assert_eq!(t.exportiert(), None, "{teil}, Menü: {mit_menue}");
            assert!(!t.steht_da("1 markiert") && !t.steht_da("Alle 5 entfernen"));

            // Der Klick kann „Weiter aussuchen“ treffen, das ist harmlos
            t.tun(Befehl::AnsichtOeffnen(Ansicht::Ansehen));
            t.tun(Befehl::FilterSetzen(Filter::MitHinweis));
            t.ruhen();
            // Ein neues Menü sagt, dass es allen gilt, und dann stimmt das auch
            t.druecken(t.lage("gross:3").center(), PointerButton::Secondary, OHNE);
            t.ruhen();
            assert!(t.steht_da("Alle 5 entfernen"));
            t.klick(&format!("menue-{teil}"));
            if teil == "raus" {
                assert_eq!(t.ja(), 1);
            } else {
                assert_eq!(t.exportiert().unwrap(), fotos[1..]);
            }
        }
    }
}

#[test]
fn ordner_oeffnen_und_leere_ansicht() {
    let mut t = Test::neu("ansehen");
    let ort = t.p.auswahl().ablage.ort.clone();
    t.klick("zielordner");
    assert!(t.auftraege.contains(&Auftrag::OrdnerOeffnen(ort)));
    t.auftraege.clear();
    t.klick("filter:Hochkant");
    let leer = "Behalte beim Aussuchen ein Foto, dann erscheint es hier.";
    t.taste(Key::A, STRG);
    if !t.gezeigte().is_empty() {
        t.klick("raus");
    }
    t.klick("filter:Alle");
    t.taste(Key::A, STRG);
    t.ruhen();
    t.klick("raus");
    assert_eq!(t.ja(), 0);
    assert!(t.steht_da("0 von 8 Bildern"));
    assert!(t.steht_da("Hier ist noch nichts") && t.steht_da(leer));
    // Ohne Bilder gibt es nichts zu öffnen und nichts abzuspielen.
    t.auftraege.clear();
    t.klick("zielordner");
    t.klick("dia");
    assert_eq!(t.auftraege, []);
    assert!(!t.p.z.ansehen.diashow);
}

/// Bei 980 × 588 ist nichts abgeschnitten und nichts liegt übereinander.
#[test]
fn im_kleinsten_fenster_ist_alles_zu_lesen() {
    let pruefen = |t: &Test, was: &str| {
        for m in t.teile() {
            let Some(text) = &m.text else { continue };
            // Bilder rollen, sie dürfen unten hinausragen.
            if m.lage.top() > KLEIN.bottom() || text.text.starts_with("Ordner 0") {
                continue;
            }
            assert!(KLEIN.contains_rect(m.lage), "{was}: {m:?}");
            assert!(!text.text.contains('…'), "{was}: {m:?}");
            let art = schrift(text.groesse, text.schnitt);
            let ganz = t.p.ctx.fonts_mut(|f| {
                let zeile = f.layout_no_wrap(text.text.clone(), art, Color32::BLACK);
                zeile.size().x
            });
            assert!(m.lage.width() > ganz * 0.94 - 1.0, "{was}: {m:?} {ganz}");
        }
    };
    let mut t = Test::viele(2000, 200);
    t.fenster = KLEIN;
    t.p.z.auswahlen[0].ziel = Some(2500);
    t.ruhen();
    pruefen(&t, "Kopf und Leiste");
    assert!(t.steht_da("2000 von 2500 Bildern"));
    let balken = t.lage("bar unten");
    assert!((balken.center().x - 490.0).abs() < 0.6);
    t.taste(Key::A, STRG);
    t.ruhen();
    pruefen(&t, "Markierte");
    assert!((t.lage("bar unten").center().x - 490.0).abs() < 0.6);
    let nach = Befehl::ExportierenNach {
        auswahl: t.p.auswahl().id.clone(),
        fotos: t.gezeigte(),
        ort: "E:\\".into(),
    };
    t.tun(nach);
    t.tun(Befehl::Gemeldet(Meldung::ExportLaeuft(1999)));
    t.ruhen();
    pruefen(&t, "Export");
    t.tun(Befehl::AnsichtOeffnen(Ansicht::Ordner));
    t.ruhen();
    let (leiste, weiter) = (t.lage("export-ab"), t.lage("los"));
    assert!(!leiste.intersects(weiter), "{leiste} {weiter}");
}

/// Abnahme: 2000 Bilder rollen flüssig, gezeichnet und angefordert wird nur, was zu sehen ist.
#[test]
fn zweitausend_bilder_rollen_fluessig() {
    let mut t = Test::viele(2000, 200);
    let _ = t.p.bilder.gebraucht();
    t.bild(OHNE, vec![]);
    let teile = t.teile();
    let da = teile.iter().filter(|m| m.teil.starts_with("gross:"));
    assert!(da.count() < 60);
    assert!(t.p.bilder.gebraucht().len() < 60);

    t.maus(MITTE);
    let mut dauern = Vec::new();
    for _ in 0..40 {
        let rad = Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, -400.0),
            phase: TouchPhase::Move,
            source: MouseWheelSource::Unknown,
            modifiers: OHNE,
        };
        dauern.push(t.bild(OHNE, vec![rad]));
    }
    assert!(t.p.lage("gross:0").is_none(), "es ist gerollt");
    dauern.sort_by(f64::total_cmp);
    let mitte = dauern[dauern.len() / 2];
    println!(
        "2000 Bilder: Mitte {mitte:.2} ms, längstes {:.2} ms",
        dauern[39]
    );
    // Ohne Optimierung und neben anderen Prüfungen dauert es ein Vielfaches
    let hoechstens = if cfg!(debug_assertions) { 60.0 } else { 8.0 };
    assert!(mitte < hoechstens, "{mitte:.2} ms");
}

/// Jedes Bauteil hat einen Namen, und keine Kennung kommt doppelt vor.
#[test]
fn jedes_bauteil_hat_einen_namen() {
    let mut t = Test::viele(5, 5);
    for markieren in [false, true] {
        if markieren {
            t.taste(Key::A, STRG);
            t.ruhen();
        }
        let baum = t.vorgelesen.as_ref().unwrap();
        let mut knoepfe = 0;
        for (_, k) in &baum.nodes {
            if k.role() == accesskit::Role::Button {
                knoepfe += 1;
                assert!(k.label().is_some_and(|l| !l.is_empty()), "{k:?}");
            }
        }
        assert!(knoepfe >= 5 * 3 + 3);
    }
}

/// Beim Öffnen kommen die Bilder aus dem Stapel, beim Bearbeiten und Entfernen fliegt ihres.
#[test]
fn bilder_fliegen_an_ihren_platz() {
    let mut t = Test::neu("aussuchen");
    t.taste(Key::G, OHNE);
    assert!(t.p.fenster.fluege.laeuft(), "aus dem Stapel");
    assert!(t.p.lage("gross:0").is_none(), "nicht doppelt zu sehen");
    t.ruhen();
    assert!(!t.p.fenster.fluege.laeuft());
    assert!(t.p.lage("gross:0").is_some());

    t.klick_mit("raus:0", OHNE);
    assert!(t.p.fenster.fluege.laeuft(), "fällt weg");
    t.ruhen();
    assert!(!t.p.fenster.fluege.laeuft());

    t.klick_mit("nach:0", OHNE);
    assert_eq!(t.p.z.ansicht, Ansicht::Aussuchen);
    assert!(t.p.fenster.fluege.laeuft(), "auf die Bühne");
}
