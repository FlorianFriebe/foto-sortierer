//! Einstellungen „Aussehen“ und „Bedienung“ (E40): jede ändern und dahinter wirken sehen.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod grafik;
mod programm;

use std::collections::BTreeMap;

use egui::{Event, Key, MouseWheelUnit, PointerButton, Pos2, Rect, TouchPhase, Vec2, pos2, vec2};
use kern::{
    auswahl::Entscheidung,
    befehl::Befehl,
    einstellungen::{Einstellungen, Farbschein, NaechstesFoto, Thema, Uebergaenge},
    zustand::{Ansicht, Bereich, Werkzeug, Zustand},
};
use oberflaeche::{
    Aussehen,
    bilder::{Bilder, Fassung},
    farben::Akzent,
    rahmen::Fenster,
};
use programm::{
    MITTE, beispiel, knopf,
    uebersicht::{FREI, OHNE, STRG, Test},
};
use serde_json::Value;

/// Jedes Bedienteil: womit es sich ändert, und welcher Wert danach in den Einstellungen steht.
const AUSSEHEN: [(&str, &str, &str); 21] = [
    ("sthema:Dunkel", "thema", "\"Dunkel\""),
    ("sthema:Hell", "thema", "\"Hell\""),
    ("sthema:Windows", "thema", "\"Windows\""),
    ("eakz:violett", "akzent", "\"Violett\""),
    ("eakz:grau", "akzent", "\"Grau\""),
    ("edkl", "aussuchen_dunkel", "true"),
    ("eecken:Gerade", "ecken", "\"Gerade\""),
    ("eecken:Rund", "ecken", "\"Rund\""),
    ("enah:Gar nicht", "naechstes_foto", "\"GarNicht\""),
    ("enah:Deutlicher", "naechstes_foto", "\"Deutlicher\""),
    ("eschein:Aus", "farbschein", "\"Aus\""),
    ("eschein:Kräftig", "farbschein", "\"Kraeftig\""),
    ("bandzu", "vorschauleiste", "false"),
    ("bandzu", "vorschauleiste", "true"),
    ("ewort", "namen", "false"),
    ("ekuerz", "tasten_zeigen", "false"),
    ("sbew:Aus", "uebergaenge", "\"Aus\""),
    ("sbew:Ruhig", "uebergaenge", "\"Ruhig\""),
    ("sbew:Lebhaft", "uebergaenge", "\"Lebhaft\""),
    ("sbew:Weich", "uebergaenge", "\"Weich\""),
    ("eakz:gruen", "akzent", "\"Gruen\""),
];

const BEDIENUNG: [(&str, &str, &str); 19] = [
    ("sziel:Zur Auswahl", "ja_weg", "\"ZurAuswahl\""),
    ("sziel:Nach rechts", "ja_weg", "\"NachRechts\""),
    ("ekraft:Leicht", "wischweg", "\"Leicht\""),
    ("ekraft:Fest", "wischweg", "\"Fest\""),
    ("ston", "ton", "true"),
    ("edt:Vollansicht", "doppeltippen", "\"Vollansicht\""),
    ("eoffen", "zuschnitt_offen_lassen", "false"),
    ("etgilt:Nur dieses", "textplatz_fuer", "\"NurDieses\""),
    ("egesicht", "gesichter_schuetzen", "false"),
    ("eschlau", "schlauer_ausschnitt", "false"),
    ("dweg:Schieben", "diashow.uebergang", "\"Schieben\""),
    ("dweg:Ohne", "diashow.uebergang", "\"Ohne\""),
    ("dfolge:Zufall", "diashow.reihenfolge", "\"Zufall\""),
    ("dfolge:Nach Datum", "diashow.reihenfolge", "\"NachDatum\""),
    ("dbilder:Quer", "diashow.bilder", "\"Quer\""),
    ("dbilder:Hochkant", "diashow.bilder", "\"Hochkant\""),
    ("dbilder:Alle", "diashow.bilder", "\"Alle\""),
    ("ddatum", "diashow.datum", "true"),
    ("dvoll", "diashow.vollbild", "false"),
];

/// Alle Werte mit ihrem Weg, etwa `bedienung.diashow.dauer`.
fn werte(e: &Einstellungen) -> BTreeMap<String, String> {
    fn sammeln(weg: &str, wert: &Value, alle: &mut BTreeMap<String, String>) {
        let Value::Object(felder) = wert else {
            alle.insert(weg.to_owned(), wert.to_string());
            return;
        };
        for (name, wert) in felder {
            sammeln(&format!("{weg}.{name}"), wert, alle);
        }
    }
    let mut alle = BTreeMap::new();
    sammeln("", &serde_json::to_value(e).unwrap(), &mut alle);
    alle
}

/// Was sich zwischen beiden geändert hat, mit dem neuen Wert
fn anders(vorher: &Einstellungen, jetzt: &Einstellungen) -> Vec<(String, String)> {
    let vorher = werte(vorher);
    let neu = werte(jetzt).into_iter();
    neu.filter(|(weg, wert)| vorher.get(weg) != Some(wert))
        .collect()
}

trait E40 {
    fn seite(&mut self, bereich: Bereich);
    fn feld(&self) -> Rect;
    fn rollen(&mut self, um: f32);
    fn ort(&self, teil: &str) -> Rect;
    fn hin(&mut self, teil: &str);
    fn waehlen(&mut self, teil: &str);
    fn einst(&self) -> &Einstellungen;
    fn zu(&mut self);
    /// Fenster dieser Größe bei dieser Schrift, in Punkten wie unter Windows
    fn groesse(&mut self, fenster: Vec2, schrift: u8);
}

impl E40 for Test {
    fn seite(&mut self, bereich: Bereich) {
        self.tun(Befehl::EinstellungenOeffnen(bereich));
        self.ruhen();
    }

    /// Wo der Inhalt der Einstellungen zu sehen ist
    fn feld(&self) -> Rect {
        let (karte, links) = (self.lage("sh"), self.lage("en"));
        Rect::from_min_max(pos2(links.right(), karte.top() + 64.0), karte.max)
    }

    fn rollen(&mut self, um: f32) {
        let ort = self.feld().left_center() + vec2(40.0, 0.0);
        let rad = Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, -um),
            phase: TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: OHNE,
        };
        self.bild(OHNE, vec![Event::PointerMoved(ort)]);
        self.bild(OHNE, vec![rad]);
        self.ruhen();
    }

    /// Wo Vorleseprogramme das Teil finden. Regler nennen sich nur dort.
    #[track_caller]
    fn ort(&self, teil: &str) -> Rect {
        let baum = self.vorgelesen.as_ref().unwrap();
        let mut knoten = baum.nodes.iter().map(|(_, k)| k);
        let knoten = knoten.find(|k| k.author_id() == Some(teil));
        let b = knoten.unwrap_or_else(|| panic!("{teil} fehlt")).bounds();
        let b = b.unwrap();
        let ecken = [b.x0, b.y0, b.x1, b.y1].map(|x| x as f32 / self.p.ctx.pixels_per_point());
        Rect::from_min_max(pos2(ecken[0], ecken[1]), pos2(ecken[2], ecken[3]))
    }

    /// Rollt, bis das Teil ganz zu sehen ist.
    #[track_caller]
    fn hin(&mut self, teil: &str) {
        for _ in 0..4 {
            let (lage, feld) = (self.ort(teil), self.feld().shrink(12.0));
            if feld.y_range().contains(lage.top()) && feld.y_range().contains(lage.bottom()) {
                return;
            }
            self.rollen(lage.center().y - feld.center().y);
        }
        panic!("{teil} ist nicht zu sehen");
    }

    #[track_caller]
    fn waehlen(&mut self, teil: &str) {
        self.hin(teil);
        self.druecken(self.ort(teil).center(), PointerButton::Primary, OHNE);
        self.maus(FREI);
        self.ruhen();
    }

    fn einst(&self) -> &Einstellungen {
        &self.p.z.einstellungen
    }

    fn zu(&mut self) {
        self.tun(Befehl::Schliessen);
        self.ruhen();
        assert_eq!(self.p.z.einstellungen_offen, None);
    }

    fn groesse(&mut self, fenster: Vec2, schrift: u8) {
        self.p.z.einstellungen.aussehen.schriftgroesse = schrift;
        self.fenster = Rect::from_min_size(Pos2::ZERO, fenster);
        for _ in 0..4 {
            self.bild(OHNE, vec![]);
            let punkte = fenster / self.p.ctx.zoom_factor();
            self.fenster = Rect::from_min_size(Pos2::ZERO, punkte);
        }
        self.ruhen();
    }
}

#[test]
fn jedes_teil_aendert_genau_seine_einstellung() {
    let seiten = [
        (Bereich::Aussehen, "aussehen", &AUSSEHEN[..]),
        (Bereich::Bedienung, "bedienung", &BEDIENUNG[..]),
    ];
    for (bereich, wo, teile) in seiten {
        let mut t = Test::neu("aussuchen");
        t.seite(bereich);
        for (teil, name, wert) in teile {
            let vorher = t.einst().clone();
            t.waehlen(teil);
            let soll = (format!(".{wo}.{name}"), (*wert).to_owned());
            assert_eq!(anders(&vorher, t.einst()), [soll], "{teil}");
            // Noch einmal auf dasselbe ändert nichts, ein Schalter geht zurück
            if teil.contains(':') {
                let vorher = t.einst().clone();
                t.waehlen(teil);
                assert_eq!(anders(&vorher, t.einst()), [], "{teil}");
            }
        }
    }
}

#[test]
fn gesichter_nur_mit_schlauem_ausschnitt() {
    let mut t = Test::neu("aussuchen");
    t.seite(Bereich::Bedienung);
    t.waehlen("eschlau");
    let vorher = t.einst().clone();
    t.waehlen("egesicht");
    assert_eq!(anders(&vorher, t.einst()), []);
    assert!(t.steht_da("Geht nur zusammen mit dem schlauen Ausschnitt."));
    t.waehlen("eschlau");
    t.waehlen("egesicht");
    assert!(!t.einst().bedienung.gesichter_schuetzen);
}

#[test]
fn farben_wirken_sofort_dahinter() {
    let mut t = Test::neu("aussuchen");
    let farben = |t: &Test| Aussehen::von(&t.p.ctx).farben;
    t.seite(Bereich::Aussehen);
    t.waehlen("sthema:Hell");
    assert!(!farben(&t).dunkel);
    t.waehlen("eakz:blau");
    let soll = oberflaeche::farben::Farben::neu(false, Akzent::Blau);
    assert_eq!(farben(&t), soll);
    t.waehlen("edkl");
    assert!(farben(&t).dunkel, "beim Aussuchen dunkel");
    t.zu();
    t.taste(Key::G, OHNE);
    t.ruhen();
    assert_eq!(t.p.z.ansicht, Ansicht::Ansehen);
    assert!(!farben(&t).dunkel, "überall sonst hell");
    t.seite(Bereich::Aussehen);
    t.waehlen("sthema:Dunkel");
    assert!(farben(&t).dunkel);
}

#[test]
fn ecken_leisten_und_uebergaenge_wirken_sofort_dahinter() {
    let mut t = Test::neu("aussuchen");
    let ecken = |t: &Test| {
        let teile = t.teile();
        teile.iter().find(|m| m.teil == "karte").unwrap().ecken
    };
    t.seite(Bereich::Aussehen);
    for (teil, soll) in [("Gerade", 0.0), ("Rund", 28.0), ("Leicht", 14.0)] {
        t.waehlen(&format!("eecken:{teil}"));
        assert_eq!(ecken(&t), Some(soll), "{teil}");
    }

    // Kleine Bilder: Größe mit dem Regler, dann ganz weg
    let klein = |t: &Test| {
        t.teile()
            .iter()
            .filter(|m| m.teil.starts_with("foto:"))
            .count()
    };
    let vorher = t.lage("karte");
    t.hin("bh");
    let regler = t.ort("bh");
    t.druecken(
        regler.right_center() - vec2(1.0, 0.0),
        PointerButton::Primary,
        OHNE,
    );
    t.ruhen();
    assert_eq!(t.einst().aussehen.vorschau_hoehe, 130.0);
    assert!(t.lage("karte").height() < vorher.height() - 40.0);
    assert!(klein(&t) > 0);
    t.waehlen("bandzu");
    assert_eq!(klein(&t), 0);
    assert!(t.lage("karte").height() > vorher.height());

    // Namen und Tasten an den Knöpfen
    let da = |t: &Test, text: &str| t.steht_da(text);
    assert!(da(&t, "Zuschnitt"));
    t.waehlen("ewort");
    assert!(!da(&t, "Zuschnitt"));
    let kaestchen = |t: &Test| t.teile().iter().filter(|m| m.teil == "taste").count();
    let vorher = kaestchen(&t);
    t.waehlen("ekuerz");
    assert!(kaestchen(&t) < vorher, "{vorher}");
    assert!(!Aussehen::von(&t.p.ctx).tasten);

    t.waehlen("sbew:Aus");
    assert_eq!(Aussehen::von(&t.p.ctx).takt.feder, Uebergaenge::Aus);
    t.zu();
    t.taste(Key::ArrowRight, OHNE);
    assert!(!t.p.fenster.fluege.laeuft(), "ohne Bewegung fliegt nichts");
}

/// Hinweis statt Rätselraten, wenn Windows selbst jede Bewegung abstellt.
#[test]
fn ohne_animationen_von_windows_steht_das_da() {
    let mut t = Test::neu("aussuchen");
    t.p.fenster = Fenster::neu(false);
    t.seite(Bereich::Aussehen);
    let text =
        "In Windows sind Animationseffekte ausgeschaltet. Darum bewegt sich auch hier nichts.";
    assert!(t.steht_da(text));
}

/// Beim Ziehen ändert sich nur die Zahl. Sonst liefe der Regler unter dem Zeiger davon.
#[test]
fn schriftgroesse_gilt_mit_dem_loslassen() {
    let mut t = Test::neu("aussuchen");
    t.seite(Bereich::Aussehen);
    t.hin("schrift");
    let regler = t.ort("schrift");
    let bei = |anteil: f32| pos2(regler.left() + anteil * regler.width(), regler.center().y);
    t.maus(bei(0.34));
    t.bild(OHNE, vec![knopf(bei(0.34), true)]);
    for (anteil, zahl) in [
        (0.5, "110 %"),
        (0.67, "120 %"),
        (0.0, "80 %"),
        (0.83, "130 %"),
    ] {
        t.maus(bei(anteil));
        t.maus(bei(anteil));
        assert!(t.steht_da(zahl), "{zahl}");
        assert_eq!(t.einst().aussehen.schriftgroesse, 100);
        assert_eq!(t.p.ctx.zoom_factor(), 1.0);
        assert_eq!(t.ort("schrift"), regler, "bleibt unter dem Zeiger");
    }
    t.bild(OHNE, vec![knopf(bei(0.83), false)]);
    t.ruhen();
    assert_eq!(t.einst().aussehen.schriftgroesse, 130);
    assert!((t.p.ctx.zoom_factor() - 1.3).abs() < 1e-3);

    // Dasselbe mit Strg und Plus, Minus, 0
    t.zu();
    for (key, soll) in [
        (Key::Plus, 140),
        (Key::Plus, 140),
        (Key::Minus, 130),
        (Key::Num0, 100),
        (Key::Minus, 90),
        (Key::Minus, 80),
        (Key::Minus, 80),
    ] {
        t.taste(key, STRG);
        t.ruhen();
        assert_eq!(t.einst().aussehen.schriftgroesse, soll);
        assert!((t.p.ctx.zoom_factor() * 100.0 - f32::from(soll)).abs() < 0.1);
    }
}

#[test]
fn schrift_waechst_nur_so_weit_wie_das_fenster_reicht() {
    let mut t = Test::neu("aussuchen");
    t.groesse(vec2(1280.0, 768.0), 140);
    t.seite(Bereich::Aussehen);
    let hinweis = "In diesem Fenster ist nur Platz für 131 %. Mach es größer.";
    assert!(t.steht_da(hinweis));
    t.groesse(vec2(1400.0, 840.0), 140);
    assert!(t.steht_da("Vergrößert auch Knöpfe und Abstände."));
    assert!((t.p.ctx.zoom_factor() - 1.4).abs() < 1e-3);
}

#[test]
fn wischweg_und_ja_weg_wirken_beim_naechsten_foto() {
    for (teil, reicht) in [("Leicht", 120.0), ("Normal", 200.0), ("Fest", 290.0)] {
        let mut t = Test::neu("aussuchen");
        t.seite(Bereich::Bedienung);
        t.waehlen(&format!("ekraft:{teil}"));
        t.zu();
        for (weg, entschieden) in [(reicht - 15.0, false), (reicht, true)] {
            let foto = t.p.aktuell();
            for _ in 0..(weg / 5.0) as usize {
                let rad = Event::MouseWheel {
                    unit: MouseWheelUnit::Point,
                    delta: vec2(5.0, 0.0),
                    phase: TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: OHNE,
                };
                t.bild(OHNE, vec![Event::PointerMoved(MITTE), rad]);
            }
            t.ruhen();
            let ist = t.p.auswahl().entscheidung(&foto);
            assert_eq!(ist.is_some(), entschieden, "{teil} {weg}");
        }
    }
}

#[test]
fn doppeltippen_und_offener_zuschnitt_folgen_den_einstellungen() {
    let mut t = Test::neu("aussuchen");
    let doppelt = |t: &mut Test| {
        for _ in 0..2 {
            t.druecken(MITTE, PointerButton::Primary, OHNE);
        }
        t.ruhen();
    };
    doppelt(&mut t);
    assert_eq!(t.p.z.werkzeug, Some(Werkzeug::Zuschnitt));
    t.taste(Key::ArrowRight, OHNE);
    assert_eq!(t.p.z.werkzeug, Some(Werkzeug::Zuschnitt), "bleibt offen");
    t.seite(Bereich::Bedienung);
    t.waehlen("eoffen");
    t.waehlen("edt:Vollansicht");
    t.zu();
    t.taste(Key::ArrowRight, OHNE);
    assert_eq!(t.p.z.werkzeug, None, "geht mit der Entscheidung zu");
    t.maus(FREI);
    t.ruhen();
    doppelt(&mut t);
    assert!(t.p.z.vollansicht && t.p.z.werkzeug.is_none());
}

#[test]
fn diashow_folgt_den_einstellungen() {
    let mut t = Test::neu("ansehen");
    for foto in t.gezeigte() {
        let bild = egui::ColorImage::filled([60, 40], egui::Color32::BLUE);
        t.p.bilder.setzen(&t.p.ctx, &foto, Fassung::Original, bild);
    }
    t.seite(Bereich::Bedienung);
    t.hin("ddauer");
    let regler = t.ort("ddauer");
    t.druecken(
        regler.left_center() + vec2(1.0, 0.0),
        PointerButton::Primary,
        OHNE,
    );
    t.ruhen();
    assert_eq!(t.einst().bedienung.diashow.dauer, 2.0);
    assert!(t.steht_da("2 s"));
    for teil in ["dweg:Ohne", "dbilder:Quer", "ddatum", "dvoll"] {
        t.waehlen(teil);
    }
    t.zu();
    t.klick("dia");
    assert!(t.p.z.ansehen.diashow && !t.p.z.vollbild);
    assert!(t.p.lage("dia:datum").is_some());
    let reihe = t.p.z.ansehen.reihe.clone();
    let quer = |f| t.p.z.foto(f).is_some_and(|f| f.breite > f.hoehe);
    assert!(reihe.len() > 1 && reihe.iter().all(quer));
    // Zwei Sekunden, dann kommt das nächste
    let mut gewechselt = 0;
    let mut hier = t.p.z.ansehen.gross.clone();
    for _ in 0..(10.0 / 0.016) as usize {
        t.bild(OHNE, vec![]);
        if t.p.z.ansehen.gross != hier {
            gewechselt += 1;
            hier.clone_from(&t.p.z.ansehen.gross);
        }
    }
    assert!((4..=5).contains(&gewechselt), "{gewechselt} in 10 Sekunden");
}

/// Abnahme: Keine Zeile läuft in die nächste, nichts ragt aus der Spalte oder ist gekürzt.
#[test]
fn keine_zeile_laeuft_in_die_naechste() {
    let faelle = [
        (vec2(1280.0, 768.0), 100),
        (vec2(980.0, 588.0), 100),
        (vec2(1280.0, 768.0), 80),
        (vec2(1280.0, 768.0), 140),
        (vec2(1372.0, 824.0), 140),
        (vec2(1920.0, 1048.0), 140),
    ];
    for (fenster, schrift) in faelle {
        for bereich in [
            Bereich::Aussehen,
            Bereich::Bedienung,
            Bereich::NeueAuswahlen,
            Bereich::Ueber,
        ] {
            let mut t = Test::neu("aussuchen");
            t.groesse(fenster, schrift);
            t.seite(bereich);
            let wo = format!("{bereich:?} {fenster} {schrift} %");
            assert!(t.p.ctx.content_rect().contains_rect(t.lage("sh")), "{wo}");
            // Auch was erst nach dem Rollen zu sehen ist, steht hier schon an seinem Platz
            let feld = t.feld();
            let teile = t.teile().into_iter().skip_while(|m| m.teil != "sh");
            let texte: Vec<_> = teile
                .filter(|m| m.lage.left() > feld.left() && m.lage.top() > feld.top())
                .filter_map(|m| Some((m.text?.text, m.lage)))
                .collect();
            for (i, (text, lage)) in texte.iter().enumerate() {
                assert!(lage.right() <= feld.right() - 28.0, "{wo}: {text} {lage}");
                for (anderer, dort) in &texte[i + 1..] {
                    let beide = lage.intersect(*dort).shrink(0.5);
                    assert!(
                        !beide.is_positive(),
                        "{wo}: {text} {lage} / {anderer} {dort}"
                    );
                }
            }
            let mindestens = match bereich {
                Bereich::Aussehen | Bereich::Bedienung => 40,
                _ => 2,
            };
            assert!(texte.len() >= mindestens, "{wo}: {texte:?}");
        }
    }
}

/// Alles geht auch ohne Maus, und Vorleseprogramme nennen jedes Teil beim Namen.
#[test]
fn nur_mit_der_tastatur() {
    let mut t = Test::neu("aussuchen");
    t.taste(Key::Comma, STRG);
    t.ruhen();
    assert_eq!(t.p.z.einstellungen_offen, Some(Bereich::Aussehen));
    let reihen = [
        (
            Bereich::Aussehen,
            &[
                ("sthema:Windows", "Windows"),
                ("sthema:Hell", "Hell"),
                ("sthema:Dunkel", "Dunkel"),
                ("eakz:gruen", "Grün"),
                ("eakz:blau", "Blau"),
                ("eakz:violett", "Violett"),
                ("eakz:kupfer", "Kupfer"),
                ("eakz:grau", "Grau"),
                ("edkl", "Beim Aussuchen immer dunkel"),
                ("eecken:Gerade", "Gerade"),
                ("enah:Kaum", "Kaum"),
                ("eschein:Zart", "Zart"),
                ("schrift", "Schriftgröße"),
                ("schrift:wert", "Schriftgröße eintippen"),
                ("bandzu", "Vorschauleiste zeigen"),
                ("bh", "Größe der kleinen Bilder"),
                ("ewort", "Namen unter den Symbolen"),
                ("ekuerz", "Tasten auf den Knöpfen"),
                ("sbew:Lebhaft", "Lebhaft"),
            ][..],
        ),
        (
            Bereich::Bedienung,
            &[
                ("sziel:Zur Auswahl", "Zur Auswahl"),
                ("ekraft:Fest", "Fest"),
                ("ston", "Ton beim Entscheiden"),
                ("edt:Zuschnitt", "Zuschnitt"),
                ("eoffen", "Zuschnitt offen lassen"),
                ("etgilt:Alle Fotos", "Alle Fotos"),
                ("eschlau", "Schlauer Ausschnitt"),
                ("egesicht", "Gesichter schützen"),
                ("ddauer", "Dauer"),
                ("ddauer:wert", "Dauer eintippen"),
                ("dweg:Schieben", "Schieben"),
                ("dfolge:Zufall", "Zufall"),
                ("dbilder:Hochkant", "Hochkant"),
                ("ddatum", "Datum zeigen"),
                ("dvoll", "Im Vollbild"),
            ][..],
        ),
    ];
    for (bereich, reihe) in reihen {
        t.seite(bereich);
        for (teil, name) in reihe {
            t.tab_bis(teil);
            assert_eq!(t.gewaehlt().1, *name);
            t.ruhen();
            // Wer mit Tab ankommt, sieht das Teil auch
            let (lage, feld) = (t.ort(teil), t.feld());
            assert!(feld.contains(lage.center()), "{teil}: {lage} in {feld}");
        }
    }
    // Schalter und Wahl mit Leertaste und Enter, Regler mit Pfeilen und Zahlen
    t.seite(Bereich::Bedienung);
    let vorher = t.einst().clone();
    t.tab_bis("ston");
    t.taste(Key::Space, OHNE);
    t.tab_bis("edt:Vollansicht");
    t.taste(Key::Enter, OHNE);
    t.tab_bis("ddauer");
    t.taste(Key::ArrowRight, OHNE);
    t.taste(Key::ArrowRight, OHNE);
    let soll = [
        ("diashow.dauer", "10.0"),
        ("doppeltippen", "\"Vollansicht\""),
        ("ton", "true"),
    ];
    let soll = soll.map(|(weg, wert)| (format!(".bedienung.{weg}"), wert.to_owned()));
    assert_eq!(anders(&vorher, t.einst()), soll);
    t.taste(Key::End, OHNE);
    assert_eq!(t.einst().bedienung.diashow.dauer, 60.0);
    t.seite(Bereich::Aussehen);
    t.tab_bis("schrift");
    t.taste(Key::ArrowRight, OHNE);
    t.ruhen();
    assert_eq!(t.einst().aussehen.schriftgroesse, 110);
    t.taste(Key::ArrowRight, OHNE);
    assert_eq!(t.einst().aussehen.schriftgroesse, 120, "bleibt gewählt");
    let foto = t.p.aktuell();
    t.taste(Key::Escape, OHNE);
    assert_eq!(t.p.z.einstellungen_offen, None);
    assert_eq!(t.p.aktuell(), foto, "dahinter ist nichts entschieden");
    assert_eq!(t.p.auswahl().entscheidung(&foto), None::<Entscheidung>);
}

/// Was E43 und E44 bauen, ist angekündigt und verspricht nichts.
#[test]
fn die_uebrigen_bereiche_sagen_dass_sie_noch_kommen() {
    let mut t = Test::neu("aussuchen");
    for bereich in [Bereich::NeueAuswahlen, Bereich::Ueber] {
        t.seite(bereich);
        assert!(t.steht_da("Kommt noch"), "{bereich:?}");
    }
    for bereich in [
        Bereich::Aussehen,
        Bereich::Bedienung,
        Bereich::SoGehts,
        Bereich::Tasten,
    ] {
        t.seite(bereich);
        assert!(!t.steht_da("Kommt noch"), "{bereich:?}");
    }
}

type App = (Fenster, Zustand, Bilder);

/// Das Fenster mit echter Grafik, das Foto ist um so viel zur Seite gezogen.
fn gezogen(um: f32, aendern: impl FnOnce(&mut Einstellungen)) -> image::RgbImage {
    let mut z = beispiel::ausgang("aussuchen").unwrap().zustand;
    z.einstellungen.aussehen.thema = Thema::Dunkel;
    z.einstellungen.aussehen.uebergaenge = Uebergaenge::Aus;
    aendern(&mut z.einstellungen);
    let mut h = egui_kittest::Harness::builder()
        .with_size(programm::GROESSE.size())
        .with_context_setup(|ctx| oberflaeche::einrichten(ctx, Default::default()))
        .renderer(grafik::rechner())
        .build_ui_state(
            |ui, (fenster, z, bilder): &mut App| {
                if !bilder.da(z.aktuell().unwrap(), Fassung::Klein) {
                    *bilder = beispiel::bilder(ui.ctx());
                }
                // Es geht nur ums Ansehen, entschieden wird hier nichts
                drop(fenster.zeichnen(ui, z, bilder));
            },
            (Fenster::neu(false), z, Bilder::default()),
        );
    h.run_steps(4);
    h.event(Event::PointerMoved(MITTE));
    h.step();
    h.event(knopf(MITTE, true));
    h.step();
    for i in 1..=4 {
        h.event(Event::PointerMoved(MITTE + vec2(um * i as f32 / 4.0, 0.0)));
        h.step();
    }
    h.run_steps(3);
    image::DynamicImage::ImageRgba8(h.render().unwrap()).into_rgb8()
}

/// Wie verschieden zwei Bilder in diesem Bereich im Mittel sind, 0 bis 255
fn unterschied(a: &image::RgbImage, b: &image::RgbImage, wo: Rect) -> f32 {
    let (mut summe, mut zahl) = (0.0, 0.0);
    for y in wo.top() as u32..wo.bottom() as u32 {
        for x in wo.left() as u32..wo.right() as u32 {
            let (a, b) = (a.get_pixel(x, y).0, b.get_pixel(x, y).0);
            let weit: u32 = a.iter().zip(b).map(|(a, b)| u32::from(a.abs_diff(b))).sum();
            (summe, zahl) = (summe + weit as f32 / 3.0, zahl + 1.0);
        }
    }
    summe / zahl
}

#[test]
fn naechstes_foto_und_farbschein_sind_so_stark_wie_eingestellt() {
    let nah = |wie| {
        gezogen(170.0, |e| {
            e.aussehen.naechstes_foto = wie;
            e.aussehen.farbschein = Farbschein::Aus;
        })
    };
    // Links neben dem weggezogenen Foto liegt das nächste frei
    let frei = Rect::from_min_max(pos2(340.0, 200.0), pos2(420.0, 440.0));
    let ohne = nah(NaechstesFoto::GarNicht);
    let kaum = unterschied(&ohne, &nah(NaechstesFoto::Kaum), frei);
    let deutlich = unterschied(&ohne, &nah(NaechstesFoto::Deutlicher), frei);
    assert!(kaum > 2.0 && deutlich > kaum * 1.2, "{kaum} {deutlich}");

    let schein = |um, wie| {
        gezogen(um, |e| {
            e.aussehen.naechstes_foto = NaechstesFoto::GarNicht;
            e.aussehen.farbschein = wie;
        })
    };
    for (um, wo) in [(170.0, 1240.0), (-170.0, 0.0)] {
        let rand = Rect::from_min_size(pos2(wo, 300.0), vec2(40.0, 100.0));
        let aus = schein(um, Farbschein::Aus);
        let zart = unterschied(&aus, &schein(um, Farbschein::Zart), rand);
        let kraeftig = unterschied(&aus, &schein(um, Farbschein::Kraeftig), rand);
        assert!(zart > 5.0 && kraeftig > zart * 1.15, "{zart} {kraeftig}");
    }
}
