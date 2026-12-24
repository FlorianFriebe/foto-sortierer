//! Leiste für den Text: Inhalt und Hintergrund, mit echten Klicks und Tasten.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod programm;

use egui::{Event, Key, Modifiers, Pos2, RawInput, Rect, accesskit, pos2};
use kern::{
    auswahl::{Datumsformat, FotoId, Hintergrund, OrdnerWahl, TextStil, TextTeil},
    befehl::Befehl,
    einstellungen::Uebergaenge,
    zustand::Werkzeug,
};
use oberflaeche::kennung::{Merkmal, aufgezeichnet};
use programm::{GROESSE, MITTE, Programm, beispiel::foto, knopf, taste};

/// Das kleinste Fenster ohne Titelleiste
const KLEIN: Rect = Rect {
    min: Pos2::ZERO,
    max: pos2(980.0, 588.0),
};
const TEILE: [TextTeil; 3] = [TextTeil::Datum, TextTeil::Ort, TextTeil::Notiz];
const CHIPS: [&str; 3] = ["chip:datum", "chip:ort", "chip:notiz"];
const ARTEN: [(Hintergrund, &str); 5] = [
    (Hintergrund::Ohne, "tbg:Ohne"),
    (Hintergrund::Schatten, "tbg:Schatten"),
    (Hintergrund::Verlauf, "tbg:Verlauf"),
    (Hintergrund::Unschaerfe, "tbg:Unschärfe"),
    (Hintergrund::Kasten, "tbg:Kasten"),
];

fn aussuchen() -> Programm {
    let mut p = Programm::neu("aussuchen");
    p.z.einstellungen.aussehen.uebergaenge = Uebergaenge::Aus;
    warten(&mut p);
    p
}

/// Die Leiste ist offen, auf den Fotos steht noch nichts.
fn offen() -> Programm {
    let mut p = aussuchen();
    druecken(&mut p, Key::T);
    assert_eq!(p.z.werkzeug, Some(Werkzeug::Text));
    p
}

fn warten(p: &mut Programm) {
    for _ in 0..5 {
        p.bild(16.0, vec![]);
    }
}

fn druecken(p: &mut Programm, key: Key) {
    p.bild(16.0, taste(key, Modifiers::NONE));
    warten(p);
}

/// Ein Zeichen, wie es von der Tastatur kommt: als Taste und als Text im selben Bild.
fn anschlagen(p: &mut Programm, zeichen: char) {
    let mut ereignisse = Vec::new();
    let name = zeichen.to_uppercase().to_string();
    if let Some(key) = Key::from_name(&name) {
        ereignisse = taste(key, Modifiers::NONE);
    }
    ereignisse.insert(ereignisse.len().min(1), Event::Text(zeichen.to_string()));
    p.bild(16.0, ereignisse);
}

fn schreiben(p: &mut Programm, text: &str) {
    for zeichen in text.chars() {
        anschlagen(p, zeichen);
    }
    warten(p);
}

fn teile(p: &Programm) -> Vec<Merkmal> {
    aufgezeichnet(&p.ctx)
}

fn leiste(p: &Programm) -> Rect {
    let teile = teile(p);
    let leiste = teile.iter().find(|m| m.teil.starts_with("bar unten dock"));
    leiste.unwrap().lage
}

/// Wo ein Bauteil ist, das sich bedienen lässt.
#[track_caller]
fn ort(p: &Programm, teil: &str) -> Pos2 {
    let antwort = p.ctx.read_response(kennung(teil)).map(|a| a.rect);
    let lage = antwort.or_else(|| p.lage(teil));
    lage.unwrap_or_else(|| panic!("{teil} fehlt")).center()
}

fn kennung(teil: &str) -> egui::Id {
    egui::Id::unique(("teil", teil))
}

#[track_caller]
fn klick(p: &mut Programm, teil: &str) {
    let ort = ort(p, teil);
    p.bild(16.0, vec![Event::PointerMoved(ort)]);
    p.bild(16.0, vec![knopf(ort, true)]);
    p.bild(16.0, vec![knopf(ort, false)]);
    p.bild(16.0, vec![Event::PointerMoved(MITTE)]);
    warten(p);
}

fn hat_tastatur(p: &Programm, teil: &str) -> bool {
    p.ctx.memory(|m| m.has_focus(kennung(teil)))
}

/// Mit Tab bis zu einem Bauteil.
#[track_caller]
fn tab_bis(p: &mut Programm, teil: &str) {
    for _ in 0..90 {
        if hat_tastatur(p, teil) {
            return;
        }
        p.bild(16.0, taste(Key::Tab, Modifiers::NONE));
        p.bild(16.0, vec![]);
    }
    panic!("{teil} ist mit Tab nicht zu erreichen");
}

/// Name, Rolle und Zustand eines Bauteils für Vorleseprogramme.
fn vorgelesen(p: &mut Programm, teil: &str) -> Option<accesskit::Node> {
    p.ctx.enable_accesskit();
    p.ms += 16.0;
    let eingabe = RawInput {
        screen_rect: Some(GROESSE),
        time: Some(p.ms / 1000.0),
        ..Default::default()
    };
    let (fenster, z, bilder) = (&mut p.fenster, &p.z, &p.bilder);
    let mut aus = p.ctx.run_ui(eingabe, |ui| {
        fenster.zeichnen(ui, z, bilder);
    });
    aus.textures_delta.clear();
    let baum = aus.platform_output.accesskit_update.unwrap();
    let mut knoten = baum.nodes.into_iter().map(|(_, k)| k);
    knoten.find(|k| k.author_id() == Some(teil))
}

#[track_caller]
fn gesperrt(p: &mut Programm, teil: &str) -> bool {
    let knoten = vorgelesen(p, teil).unwrap_or_else(|| panic!("{teil} fehlt"));
    knoten.is_disabled()
}

fn stil(p: &Programm) -> &TextStil {
    &p.auswahl().text.stil
}

fn notiz(p: &Programm, foto: &FotoId) -> String {
    p.z.bearbeitung(p.auswahl(), foto).notiz
}

fn ordner_von<'a>(p: &'a Programm, foto: &FotoId) -> &'a OrdnerWahl {
    let pfad = p.z.ordner_von(foto).unwrap();
    let mut ordner = p.auswahl().ordner.iter();
    ordner.find(|o| o.pfad == pfad).unwrap()
}

/// Welche Wörter auf den Fotos stehen.
fn eingeschaltet(p: &Programm) -> [bool; 3] {
    let text = &p.auswahl().text;
    TEILE.map(|teil| text.an && text.hat(teil))
}

/// Welches Feld zu sehen ist. Es muss immer genau eines sein.
fn feld(p: &Programm) -> TextTeil {
    let da = |teil: &str| p.lage(teil).is_some();
    let leiste = leiste(p);
    // Die Notiz hat keinen eigenen Namen in der Vorlage, sie ist das Feld mit 108 Punkten
    let notiz = teile(p)
        .into_iter()
        .any(|m| m.teil == "feld" && m.lage.height() == 108.0 && leiste.contains_rect(m.lage));
    let zu_sehen = [da("tfe dfs"), da("tfe ofe"), notiz];
    assert_eq!(zu_sehen.iter().filter(|z| **z).count(), 1, "{zu_sehen:?}");
    TEILE[zu_sehen.iter().position(|z| *z).unwrap()]
}

// ---- Öffnen ----

/// Alles, was ein Bild ausmacht.
fn auf_den_bildern(p: &Programm) -> impl PartialEq + std::fmt::Debug + use<> {
    let auswahl = p.auswahl().clone();
    (auswahl.text, auswahl.fotos, auswahl.ordner, auswahl.rahmen)
}

/// Fehler im Vorgänger: Schon das Öffnen setzte ein Datum auf alle Bilder.
#[test]
fn leiste_oeffnen_aendert_kein_bild() {
    for mit_text in [false, true] {
        let mut p = aussuchen();
        if mit_text {
            p.tun(Befehl::TextTeilTippen(TextTeil::Notiz));
            p.tun(Befehl::NotizSetzen("Am Strand".into()));
            warten(&mut p);
        }
        let vorher = auf_den_bildern(&p);
        let ort = teile(&p).into_iter();
        let ort = ort
            .filter(|m| m.teil == "text" && leiste(&p).contains_rect(m.lage))
            .max_by(|a, b| a.lage.height().total_cmp(&b.lage.height()));
        let ort = ort.unwrap().lage.center();
        for _ in 0..2 {
            p.bild(16.0, vec![Event::PointerMoved(ort), knopf(ort, true)]);
            p.bild(16.0, vec![knopf(ort, false)]);
            warten(&mut p);
            assert_eq!(p.z.werkzeug, Some(Werkzeug::Text));
            assert_eq!(auf_den_bildern(&p), vorher);
            druecken(&mut p, Key::T);
            assert_eq!(p.z.werkzeug, None);
            assert_eq!(auf_den_bildern(&p), vorher);
        }
        // Auch wer durch die Leiste geht und das Foto wechselt, ändert nichts
        druecken(&mut p, Key::T);
        for _ in 0..40 {
            p.bild(16.0, taste(Key::Tab, Modifiers::NONE));
        }
        p.tun(Befehl::FotoZeigen(foto(4).id));
        warten(&mut p);
        assert_eq!(auf_den_bildern(&p), vorher);
    }
}

#[test]
fn leiste_ist_in_jedem_zustand_gleich_hoch() {
    let mut p = offen();
    let hoch = leiste(&p);
    assert_eq!(hoch.height(), 254.0);
    let fest = |p: &Programm| {
        [
            "chip:datum",
            "chip:ort",
            "chip:notiz",
            "pop:tgrund",
            "tst",
            "tho",
        ]
        .map(|t| ort(p, t))
    };
    let stellen = fest(&p);
    for (art, _) in ARTEN {
        let mut neu = stil(&p).clone();
        neu.hintergrund = art;
        p.tun(Befehl::StilSetzen(neu));
        for teil in TEILE {
            for _ in 0..2 {
                p.tun(Befehl::TextTeilTippen(teil));
                warten(&mut p);
                assert_eq!(leiste(&p), hoch, "{art:?} {teil:?}");
                assert_eq!(fest(&p), stellen, "{art:?} {teil:?}");
                assert_eq!(feld(&p), teil);
            }
        }
    }
}

// ---- Inhalt ----

/// Erster Klick zeigt das Feld, zweiter schaltet aus. Dasselbe mit 1, 2 und 3.
#[test]
fn haekchen_und_feld() {
    for mit_tasten in [false, true] {
        let mut p = offen();
        let tippen = |p: &mut Programm, nr: usize| {
            if mit_tasten {
                // Aus einem Feld führt Esc zurück, vorher gehören die Ziffern dem Text
                if p.ctx.text_edit_focused() {
                    druecken(p, Key::Escape);
                }
                druecken(p, [Key::Num1, Key::Num2, Key::Num3][nr]);
            } else {
                klick(p, CHIPS[nr]);
            }
        };
        assert_eq!(eingeschaltet(&p), [false; 3]);
        assert_eq!(feld(&p), TextTeil::Notiz, "wie im Prototyp");
        tippen(&mut p, 0);
        assert_eq!(eingeschaltet(&p), [true, false, false]);
        tippen(&mut p, 2);
        assert_eq!(eingeschaltet(&p), [true, false, true]);
        assert_eq!(feld(&p), TextTeil::Notiz);
        // Eingeschaltet, aber nicht gezeigt: nur das Feld wechselt
        tippen(&mut p, 0);
        assert_eq!(eingeschaltet(&p), [true, false, true]);
        assert_eq!(feld(&p), TextTeil::Datum);
        tippen(&mut p, 0);
        assert_eq!(eingeschaltet(&p), [false, false, true]);
        assert_eq!(feld(&p), TextTeil::Datum);
        tippen(&mut p, 1);
        assert_eq!(eingeschaltet(&p), [false, true, true]);
        assert_eq!(feld(&p), TextTeil::Ort);
        assert_eq!(p.z.werkzeug, Some(Werkzeug::Text));
    }
}

#[test]
fn datum_in_vier_schreibweisen() {
    let mut p = offen();
    druecken(&mut p, Key::Num1);
    let tag = p.z.foto(&p.aktuell()).unwrap().zeit.date();
    // Wie in der Vorlage passt der gewählte Tag auch fett in eine Zeile
    let zeilen: Vec<_> = texte(&mut p).into_iter().map(|(text, ..)| text).collect();
    assert!(zeilen.contains(&"4. September 2025".to_owned()));
    let alle = [
        (Datumsformat::Kurz, "tdf:1"),
        (Datumsformat::Monat, "tdf:2"),
        (Datumsformat::Jahr, "tdf:3"),
        (Datumsformat::Lang, "tdf:0"),
    ];
    for mit_tasten in [false, true] {
        for (format, teil) in alle {
            if mit_tasten {
                tab_bis(&mut p, teil);
                druecken(&mut p, Key::Enter);
            } else {
                klick(&mut p, teil);
            }
            assert_eq!(p.auswahl().text.datumsformat, format);
            let knoten = vorgelesen(&mut p, teil).unwrap();
            let name = bild::text::datum(tag, format);
            assert_eq!(knoten.label(), Some(name.as_str()));
            assert_eq!(knoten.toggled(), Some(accesskit::Toggled::True));
            warten(&mut p);
        }
    }
}

#[test]
fn ort_gilt_fuer_den_ordner() {
    let mut p = offen();
    let (hier, nachbar, fremd) = (p.aktuell(), foto(8).id, foto(0).id);
    assert_eq!(ordner_von(&p, &hier).pfad, ordner_von(&p, &nachbar).pfad);
    assert_ne!(ordner_von(&p, &hier).pfad, ordner_von(&p, &fremd).pfad);
    let vorher = ordner_von(&p, &fremd).ort.clone();
    klick(&mut p, "chip:ort");
    assert!(hat_tastatur(&p, "text-ort"), "gleich lostippen");
    p.bild(16.0, taste(Key::A, Modifiers::COMMAND));
    schreiben(&mut p, "Garmisch");
    assert_eq!(ordner_von(&p, &nachbar).ort, "Garmisch");
    assert_eq!(ordner_von(&p, &fremd).ort, vorher);
    let satz = format!(
        "Gilt für alle Fotos im Ordner „{}“.",
        ordner_von(&p, &hier).name()
    );
    let texte = teile(&p).into_iter().filter_map(|m| Some(m.text?.text));
    assert!(texte.into_iter().any(|t| t == satz), "{satz}");
}

#[test]
fn notiz_gilt_nur_fuer_dieses_foto() {
    let mut p = offen();
    let hier = p.aktuell();
    klick(&mut p, "chip:notiz");
    assert!(hat_tastatur(&p, "text-notiz"), "gleich lostippen");
    schreiben(&mut p, "Erster Tag");
    druecken(&mut p, Key::Enter);
    schreiben(&mut p, "im Schnee");
    assert_eq!(notiz(&p, &hier), "Erster Tag\nim Schnee");
    p.tun(Befehl::FotoZeigen(foto(8).id));
    warten(&mut p);
    assert_eq!(notiz(&p, &foto(8).id), "");
    // Strg+Z im Feld holt nicht die Notiz des vorigen Fotos hierher
    tab_bis(&mut p, "text-notiz");
    p.bild(16.0, taste(Key::Z, Modifiers::COMMAND));
    warten(&mut p);
    assert_eq!(notiz(&p, &foto(8).id), "");
    assert_eq!(notiz(&p, &hier), "Erster Tag\nim Schnee");
}

#[test]
fn notiz_hat_hoechstens_400_zeichen() {
    let mut p = offen();
    klick(&mut p, "chip:notiz");
    let lang = "Schöne Tage am Meer. ".repeat(30);
    p.bild(16.0, vec![Event::Paste(lang.clone())]);
    warten(&mut p);
    let hier = p.aktuell();
    let gekuerzt: String = lang.chars().take(400).collect();
    assert_eq!(notiz(&p, &hier), gekuerzt);
    anschlagen(&mut p, 'x');
    assert_eq!(notiz(&p, &hier), gekuerzt);
    assert_eq!(leiste(&p).height(), 254.0);
}

// ---- Tippen und Kürzel ----

#[test]
fn tippen_loest_keine_kuerzel_aus() {
    // Jeder Buchstabe und jede Ziffer, dazu Leertaste und Satzzeichen
    let alles = "abcdefghijklmnopqrstuvwxyz 0123456789 ,.-+";
    for (key, zeichen, teil) in [(Key::Num3, '3', "text-notiz"), (Key::Num2, '2', "text-ort")] {
        let mut p = offen();
        let hier = p.aktuell();
        p.tun(Befehl::OrtSetzen {
            ordner: ordner_von(&p, &hier).pfad.clone(),
            ort: String::new(),
        });
        warten(&mut p);
        // Die Ziffer selbst landet nicht im Feld, das sie öffnet
        anschlagen(&mut p, zeichen);
        warten(&mut p);
        assert!(hat_tastatur(&p, teil), "{key:?}");
        let geschrieben = |p: &Programm| match key {
            Key::Num3 => notiz(p, &hier),
            _ => ordner_von(p, &hier).ort.clone(),
        };
        assert_eq!(geschrieben(&p), "");
        let vorher = (p.auswahl().clone(), p.z.einstellungen.clone());
        schreiben(&mut p, alles);
        for key in [Key::ArrowLeft, Key::ArrowRight, Key::Backspace, Key::Delete] {
            druecken(&mut p, key);
        }
        assert_eq!(geschrieben(&p), &alles[..alles.len() - 1]);
        assert_eq!(p.aktuell(), hier);
        assert_eq!(p.z.werkzeug, Some(Werkzeug::Text));
        assert_eq!(p.z.einstellungen, vorher.1);
        assert_eq!(p.auswahl().text, vorher.0.text);
        assert_eq!(p.auswahl().verlauf.len(), vorher.0.verlauf.len());
        // Esc führt nur aus dem Feld, danach gelten die Kürzel wieder
        druecken(&mut p, Key::Escape);
        assert!(!hat_tastatur(&p, teil));
        assert_eq!(p.z.werkzeug, Some(Werkzeug::Text));
        druecken(&mut p, Key::T);
        assert_eq!(p.z.werkzeug, None);
    }
}

/// Nur wer ein Wort anfasst, landet im Feld. Sonst gingen Pfeile und Ziffern ins Leere.
#[test]
fn oeffnen_und_weiterblaettern_nehmen_die_tastatur_nicht() {
    let mut p = offen();
    klick(&mut p, "chip:notiz");
    druecken(&mut p, Key::Escape);
    druecken(&mut p, Key::T);
    druecken(&mut p, Key::T);
    assert!(!hat_tastatur(&p, "text-notiz"));
    druecken(&mut p, Key::ArrowRight);
    assert!(!hat_tastatur(&p, "text-notiz"));
    assert_eq!(feld(&p), TextTeil::Notiz);
}

/// Wischen entscheidet auch, während getippt wird. Danach heißen → und ← wieder Ja und Nein, und
/// nichts landet unbemerkt im Ort des Ordners.
#[test]
fn das_naechste_foto_nimmt_dem_feld_die_tastatur() {
    for (teil, chip) in [("text-ort", "chip:ort"), ("text-notiz", "chip:notiz")] {
        let mut p = offen();
        klick(&mut p, chip);
        assert!(hat_tastatur(&p, teil), "{teil}");
        let ordner = ordner_von(&p, &p.aktuell()).pfad.clone();
        let naechstes = foto(8).id;
        assert_eq!(ordner_von(&p, &naechstes).pfad, ordner, "selber Ordner");
        p.tun(Befehl::FotoZeigen(naechstes.clone()));
        warten(&mut p);
        assert!(!hat_tastatur(&p, teil), "{teil}");
        let vorher = ordner_von(&p, &naechstes).ort.clone();
        schreiben(&mut p, "q");
        assert_eq!(ordner_von(&p, &naechstes).ort, vorher);
        druecken(&mut p, Key::ArrowRight);
        let ja = kern::auswahl::Entscheidung::Ja;
        assert_eq!(p.auswahl().entscheidung(&naechstes), Some(ja), "{teil}");
    }
}

// ---- Hintergrund ----

#[test]
fn hintergrund_waehlen() {
    let mut p = offen();
    druecken(&mut p, Key::Num1);
    for (art, teil) in ARTEN {
        klick(&mut p, "pop:tgrund");
        klick(&mut p, teil);
        assert_eq!(stil(&p).hintergrund, art);
        assert!(p.lage("tbg:Ohne").is_none(), "Liste ist zu");
    }
    // Mit der Tastatur: öffnen, zur Zeile, Enter
    tab_bis(&mut p, "pop:tgrund");
    druecken(&mut p, Key::Enter);
    tab_bis(&mut p, "tbg:Verlauf");
    druecken(&mut p, Key::Enter);
    assert_eq!(stil(&p).hintergrund, Hintergrund::Verlauf);
}

#[test]
fn was_nicht_gilt_ist_gesperrt() {
    let mut p = offen();
    for (art, farbe, staerke, hoehe) in [
        (Hintergrund::Ohne, false, false, false),
        (Hintergrund::Schatten, false, true, false),
        (Hintergrund::Verlauf, true, true, true),
        (Hintergrund::Unschaerfe, false, true, true),
        (Hintergrund::Kasten, true, true, false),
    ] {
        let mut neu = stil(&p).clone();
        neu.hintergrund = art;
        p.tun(Befehl::StilSetzen(neu));
        warten(&mut p);
        for (teil, gilt) in [("pop:farbe_tbf", farbe), ("tst", staerke), ("tho", hoehe)] {
            assert_eq!(gesperrt(&mut p, teil), !gilt, "{art:?} {teil}");
            let vorher = stil(&p).clone();
            if !gilt {
                klick(&mut p, teil);
                assert_eq!(stil(&p), &vorher, "{art:?} {teil}");
                assert!(p.lage("pop").is_none(), "{art:?} {teil}");
            }
        }
    }
}

#[test]
fn staerke_und_hoehe_stellen() {
    let mut p = offen();
    druecken(&mut p, Key::Num1);
    let mut neu = stil(&p).clone();
    neu.hintergrund = Hintergrund::Verlauf;
    p.tun(Befehl::StilSetzen(neu));
    warten(&mut p);
    let wert = |p: &Programm, teil| match teil {
        "tst" => stil(p).staerke,
        _ => stil(p).hoehe,
    };
    for (teil, ausgang, von) in [("tst", 60, 5), ("tho", 40, 15)] {
        assert_eq!(wert(&p, teil), ausgang);
        tab_bis(&mut p, teil);
        druecken(&mut p, Key::ArrowRight);
        assert_eq!(wert(&p, teil), ausgang + 5);
        druecken(&mut p, Key::Home);
        assert_eq!(wert(&p, teil), von);
        druecken(&mut p, Key::End);
        assert_eq!(wert(&p, teil), 100);

        // Eintippen
        let feld = format!("{teil}:wert");
        klick(&mut p, &feld);
        p.bild(16.0, taste(Key::A, Modifiers::COMMAND));
        schreiben(&mut p, "35");
        druecken(&mut p, Key::Enter);
        assert_eq!(wert(&p, teil), 35);

        // Ziehen, dann Doppelklick auf den Ausgangswert
        let bahn = p.ctx.read_response(kennung(teil)).unwrap().rect;
        let rechts = pos2(bahn.right() + 20.0, bahn.center().y);
        p.bild(16.0, vec![Event::PointerMoved(bahn.center())]);
        p.bild(16.0, vec![knopf(bahn.center(), true)]);
        p.bild(16.0, vec![Event::PointerMoved(rechts)]);
        p.bild(16.0, vec![knopf(rechts, false)]);
        assert_eq!(wert(&p, teil), 100);
        p.bild(1000.0, vec![Event::PointerMoved(bahn.center())]);
        for _ in 0..2 {
            p.bild(16.0, vec![knopf(bahn.center(), true)]);
            p.bild(16.0, vec![knopf(bahn.center(), false)]);
        }
        assert_eq!(wert(&p, teil), ausgang);
        p.bild(1000.0, vec![]);
    }
}

/// Hat der Ordner einen eigenen Stil, zeigt und ändert die Leiste diesen.
#[test]
fn eigener_stil_des_ordners_geht_vor() {
    let mut p = offen();
    let hier = p.aktuell();
    let pfad = ordner_von(&p, &hier).pfad.clone();
    let eigener = TextStil {
        hintergrund: Hintergrund::Kasten,
        ..TextStil::default()
    };
    let id = p.z.offen.clone().unwrap();
    let auswahl = p.z.auswahlen.iter_mut().find(|a| a.id == id).unwrap();
    let ordner = auswahl.ordner.iter_mut().find(|o| o.pfad == pfad).unwrap();
    ordner.stil = Some(eigener);
    warten(&mut p);
    assert!(!gesperrt(&mut p, "pop:farbe_tbf"));
    klick(&mut p, "pop:tgrund");
    klick(&mut p, "tbg:Unschärfe");
    let neu = ordner_von(&p, &hier).stil.as_ref().unwrap();
    assert_eq!(neu.hintergrund, Hintergrund::Unschaerfe);
    assert_eq!(stil(&p).hintergrund, Hintergrund::Schatten);
}

/// Die Farbauswahl selbst kommt mit C34, hier geht es um den Platz.
#[test]
fn farbauswahl_weicht_dem_text_aus() {
    let mut p = offen();
    let mut neu = stil(&p).clone();
    neu.hintergrund = Hintergrund::Kasten;
    p.tun(Befehl::StilSetzen(neu));
    for (x, rechts) in [(0.0, true), (1.0, false)] {
        p.tun(Befehl::TextplatzSetzen([x, 1.0]));
        warten(&mut p);
        klick(&mut p, "pop:farbe_tbf");
        let feld = p.lage("pop").unwrap();
        assert!(GROESSE.contains_rect(feld), "{feld}");
        assert_eq!(feld.center().x > MITTE.x, rechts, "{feld}");
        druecken(&mut p, Key::Escape);
        assert!(p.lage("pop").is_none());
        assert_eq!(p.z.werkzeug, Some(Werkzeug::Text));
    }
}

// ---- Für alle ----

#[test]
fn vorleseprogramme_kennen_jeden_namen() {
    use accesskit::Role;
    let mut p = offen();
    let mut neu = stil(&p).clone();
    neu.hintergrund = Hintergrund::Verlauf;
    p.tun(Befehl::StilSetzen(neu));
    for teil in TEILE {
        p.tun(Befehl::TextTeilTippen(teil));
        warten(&mut p);
        let (feld, name) = match teil {
            TextTeil::Datum => ("tdf:0", None),
            TextTeil::Ort => ("text-ort", Some("Ort")),
            TextTeil::Notiz => ("text-notiz", Some("Notiz zu diesem Foto")),
        };
        for (teil, name) in [
            ("chip:datum", Some("Datum")),
            ("chip:ort", Some("Ort")),
            ("chip:notiz", Some("Notiz")),
            ("pop:tgrund", Some("Hintergrund")),
            ("pop:farbe_tbf", Some("Farbe des Hintergrunds wählen")),
            ("tst", Some("Stärke")),
            ("tst:wert", Some("Stärke eintippen")),
            ("tho", Some("Höhe")),
            ("tho:wert", Some("Höhe eintippen")),
            (feld, name),
        ] {
            let knoten = vorgelesen(&mut p, teil).unwrap_or_else(|| panic!("{teil} fehlt"));
            assert_ne!(knoten.role(), Role::Unknown, "{teil}");
            match name {
                Some(name) => assert_eq!(knoten.label(), Some(name), "{teil}"),
                None => assert!(knoten.label().is_some_and(|l| !l.is_empty()), "{teil}"),
            }
        }
    }
}

#[test]
fn im_kleinsten_fenster_ist_nichts_abgeschnitten() {
    let mut p = offen();
    // Der längste Monatsname und ein langer Ordnername
    let hier = p.aktuell();
    let info = p.z.bestand.values_mut().flatten().find(|f| f.id == hier);
    let info = info.unwrap();
    info.zeit = chrono::NaiveDate::from_ymd_opt(2025, 9, 26)
        .unwrap()
        .and_time(info.zeit.time());
    for teil in TEILE {
        p.tun(Befehl::TextTeilTippen(teil));
        for _ in 0..5 {
            klein(&mut p, vec![]);
        }
        let leiste = leiste(&p);
        assert!(KLEIN.contains_rect(leiste), "{leiste}");
        assert_eq!(leiste.height(), 254.0);
        let bauteile = CHIPS
            .into_iter()
            .chain(["pop:tgrund", "pop:farbe_tbf", "tst", "tho"]);
        for name in bauteile {
            let lage = p.ctx.read_response(kennung(name)).unwrap().rect;
            assert!(leiste.contains_rect(lage), "{name}: {lage} in {leiste}");
        }
        // Kein Text endet mit Punkten, alles liegt in der Leiste
        for (text, lage, gekuerzt) in texte(&mut p) {
            if leiste.contains(lage.center()) {
                assert!(!gekuerzt, "„{text}“ ist gekürzt");
                assert!(leiste.contains_rect(lage), "„{text}“ steht über");
            }
        }
    }
    let ort = ort(&p, "pop:tgrund");
    klein(&mut p, vec![Event::PointerMoved(ort), knopf(ort, true)]);
    klein(&mut p, vec![knopf(ort, false)]);
    for _ in 0..5 {
        klein(&mut p, vec![]);
    }
    let liste = p.lage("pop").unwrap();
    assert!(KLEIN.contains_rect(liste), "{liste}");
}

fn klein(p: &mut Programm, events: Vec<Event>) -> Vec<egui::epaint::ClippedShape> {
    p.ms += 16.0;
    let eingabe = RawInput {
        screen_rect: Some(KLEIN),
        time: Some(p.ms / 1000.0),
        events,
        ..Default::default()
    };
    let (fenster, z, bilder) = (&mut p.fenster, &p.z, &p.bilder);
    let mut befehle = Vec::new();
    let mut aus = p.ctx.run_ui(eingabe, |ui| {
        befehle.extend(fenster.zeichnen(ui, z, bilder));
    });
    aus.textures_delta.clear();
    for befehl in befehle {
        p.tun(befehl);
    }
    aus.shapes
}

/// Jeder gezeichnete Text mit seiner Fläche und ob er gekürzt ist.
fn texte(p: &mut Programm) -> Vec<(String, Rect, bool)> {
    fn sammeln(form: &egui::Shape, aus: &mut Vec<(String, Rect, bool)>) {
        match form {
            egui::Shape::Text(t) => {
                let lage = Rect::from_min_size(t.pos, t.galley.size());
                aus.push((t.galley.text().to_owned(), lage, t.galley.elided));
            }
            egui::Shape::Vec(formen) => formen.iter().for_each(|f| sammeln(f, aus)),
            _ => {}
        }
    }
    let mut aus = Vec::new();
    for form in klein(p, vec![]) {
        sammeln(&form.shape, &mut aus);
    }
    aus
}
