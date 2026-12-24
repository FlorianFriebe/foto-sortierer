//! Leiste „Anpassen“ mit Maus und Tastatur, Bild für Bild (C31).
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod programm;

use egui::{Event, Id, Key, Modifiers, Pos2, Rect, accesskit, pos2, vec2};
use kern::{
    anwenden,
    auswahl::{Bearbeitung, Entscheidung, FotoId, Licht},
    befehl::{Auftrag, Befehl, Hinweis},
    verlauf::Schritt,
    zustand::{Werkzeug, Zeit},
};
use oberflaeche::kennung::aufgezeichnet;
use programm::{GROESSE, MITTE, Programm, knopf, taste};

const KLEIN: Rect = Rect {
    min: Pos2::ZERO,
    max: pos2(980.0, 588.0),
};
const REGLER: [&str; 4] = ["hell", "kon", "war", "sat"];

/// Das Fenster, das auch Meldungen zeigt und kleiner sein kann.
struct Fall {
    p: Programm,
    groesse: Rect,
    /// alle Meldungen seit Beginn
    hinweise: Vec<Hinweis>,
}

impl Fall {
    fn neu() -> Self {
        Self::mit(GROESSE)
    }

    fn mit(groesse: Rect) -> Self {
        let mut f = Self {
            p: Programm::neu("aussuchen"),
            groesse,
            hinweise: vec![],
        };
        f.taste(Key::L);
        f.ruhen();
        assert_eq!(f.p.z.werkzeug, Some(Werkzeug::Anpassen));
        f
    }

    /// Bei einem Foto mit zwei ähnlichen
    fn bei_aehnlichen(groesse: Rect) -> Self {
        let mut f = Self::mit(groesse);
        let foto = f.fotos()[2].clone();
        f.befehl(Befehl::FotoZeigen(foto));
        if f.p.z.werkzeug.is_none() {
            f.befehl(Befehl::WerkzeugOeffnen(Werkzeug::Anpassen));
        }
        f.ruhen();
        f
    }

    fn bild(&mut self, events: Vec<Event>) -> Vec<accesskit::Node> {
        self.p.ms += 16.0;
        let eingabe = egui::RawInput {
            screen_rect: Some(self.groesse),
            time: Some(self.p.ms / 1000.0),
            events,
            ..Default::default()
        };
        let mut befehle = vec![];
        let p = &mut self.p;
        let mut aus = p.ctx.run_ui(eingabe, |ui| {
            befehle.extend(p.fenster.zeichnen(ui, &p.z, &p.bilder));
        });
        aus.textures_delta.clear();
        for befehl in befehle {
            self.befehl(befehl);
        }
        let baum = aus.platform_output.accesskit_update;
        let knoten = baum.into_iter().flat_map(|b| b.nodes);
        knoten.map(|(_, k)| k).collect()
    }

    fn befehl(&mut self, befehl: Befehl) {
        let zeit = Zeit {
            ms: self.p.ms as u64,
            ..self.p.z.jetzt
        };
        let auftraege = anwenden(&mut self.p.z, befehl, zeit);
        let neu: Vec<_> = auftraege
            .into_iter()
            .filter_map(|a| match a {
                Auftrag::Hinweis(h) => Some(h),
                _ => None,
            })
            .collect();
        self.hinweise.extend(neu.clone());
        self.p.fenster.melden(neu);
    }

    fn ruhen(&mut self) {
        for _ in 0..40 {
            self.bild(vec![]);
        }
    }

    fn taste(&mut self, key: Key) {
        self.bild(taste(key, Modifiers::NONE));
        self.bild(vec![]);
    }

    fn da(&self, teil: &str) -> Option<Rect> {
        let antwort = self.p.ctx.read_response(id(teil))?;
        Some(antwort.rect)
    }

    fn ort(&self, teil: &str) -> Rect {
        self.da(teil).unwrap_or_else(|| panic!("{teil} fehlt"))
    }

    fn druecken(&mut self, ort: Pos2) {
        self.bild(vec![Event::PointerMoved(ort)]);
        self.bild(vec![knopf(ort, true)]);
        self.bild(vec![knopf(ort, false)]);
    }

    fn klick(&mut self, teil: &str) {
        self.druecken(self.ort(teil).center());
        self.bild(vec![Event::PointerMoved(MITTE)]);
        self.bild(vec![]);
    }

    /// Geht mit Tab weiter, bis `teil` gewählt ist.
    fn mit_tab(&mut self, teil: &str) {
        for _ in 0..60 {
            if self.p.ctx.memory(|m| m.focused()) == Some(id(teil)) {
                return;
            }
            self.taste(Key::Tab);
        }
        panic!("{teil} ist mit Tab nicht zu erreichen");
    }

    fn tippen(&mut self, text: &str) {
        self.bild(vec![Event::Text(text.into())]);
        self.bild(vec![]);
    }

    fn fotos(&self) -> Vec<FotoId> {
        let fotos = self.p.z.fotos(self.p.auswahl());
        fotos.into_iter().map(|f| f.id.clone()).collect()
    }

    fn von(&self, foto: &FotoId) -> Bearbeitung {
        self.p.z.bearbeitung(self.p.auswahl(), foto)
    }

    fn licht(&self) -> Licht {
        self.von(&self.p.aktuell()).licht
    }

    fn werte(&self) -> [i8; 4] {
        let l = self.licht();
        [l.hell, l.kontrast, l.waerme, l.saettigung]
    }

    fn texte(&self) -> Vec<String> {
        let teile = aufgezeichnet(&self.p.ctx);
        let texte = teile.into_iter().filter_map(|m| Some(m.text?.text));
        texte.collect()
    }

    #[track_caller]
    fn steht_da(&self, text: &str) {
        let texte = self.texte();
        assert!(texte.iter().any(|t| t == text), "{text} fehlt: {texte:?}");
    }
}

fn id(teil: &str) -> Id {
    Id::unique(("teil", teil))
}

/// Stelle auf der Bahn, an der dieser Wert liegt.
fn stelle(bahn: Rect, wert: f32) -> Pos2 {
    let weit = 1.5 + (wert + 50.0) / 100.0 * (bahn.width() - 3.0);
    pos2(bahn.left() + weit, bahn.center().y)
}

/// S38, N16: Ziehen ändert das Licht bei jedem Bild, nicht erst beim Loslassen.
#[test]
fn regler_ziehen_wirkt_sofort_und_rastet_bei_null_ein() {
    let mut f = Fall::neu();
    for (nr, teil) in REGLER.into_iter().enumerate() {
        let bahn = f.ort(teil);
        f.bild(vec![Event::PointerMoved(stelle(bahn, 0.0))]);
        f.bild(vec![knopf(stelle(bahn, 0.0), true)]);
        for wert in [10.0, 25.0, 50.0, 1.0, -20.0, -50.0, -30.0] {
            f.bild(vec![Event::PointerMoved(stelle(bahn, wert))]);
            let soll = if wert == 1.0 { 0 } else { wert as i8 };
            assert_eq!(f.werte()[nr], soll, "{teil}");
        }
        // Über den Rand hinaus bleibt es beim Höchsten
        f.bild(vec![Event::PointerMoved(
            bahn.right_center() + vec2(300.0, 90.0),
        )]);
        assert_eq!(f.werte()[nr], 50);
        f.bild(vec![Event::PointerMoved(stelle(bahn, 20.0))]);
        f.bild(vec![knopf(stelle(bahn, 20.0), false)]);
        f.bild(vec![Event::PointerMoved(MITTE)]);
        assert_eq!(f.werte()[nr], 20);
    }
    assert_eq!(f.werte(), [20; 4]);
    assert!(!f.licht().automatisch);
    f.bild(vec![]);
    assert_eq!(f.texte().iter().filter(|t| *t == "+20").count(), 4);

    // Doppelklick stellt nur diesen zurück
    let ort = stelle(f.ort("war"), 20.0);
    for unten in [true, false, true, false] {
        f.bild(vec![Event::PointerMoved(ort), knopf(ort, unten)]);
    }
    f.bild(vec![]);
    assert_eq!(f.werte(), [20, 20, 0, 20]);
    assert_eq!(f.hinweise, [], "Regler melden nichts");
}

#[test]
fn regler_gehen_mit_tasten_und_eintippen() {
    let mut f = Fall::neu();
    let foto = f.p.aktuell();
    for (nr, teil) in REGLER.into_iter().enumerate() {
        f.mit_tab(teil);
        f.taste(Key::ArrowRight);
        assert_eq!(f.werte()[nr], 1, "{teil}");
        f.taste(Key::PageDown);
        assert_eq!(f.werte()[nr], -9);
        f.taste(Key::End);
        assert_eq!(f.werte()[nr], 50);
        f.taste(Key::Home);
        assert_eq!(f.werte()[nr], -50);

        f.mit_tab(&format!("{teil}:wert"));
        f.tippen("-12");
        f.taste(Key::Enter);
        assert_eq!(f.werte()[nr], -12, "{teil}");
    }
    // Zu Großes wird begrenzt, Unsinn ändert nichts
    f.klick("sat:wert");
    f.tippen("999");
    f.taste(Key::Enter);
    assert_eq!(f.werte(), [-12, -12, -12, 50]);
    f.klick("sat:wert");
    f.tippen("viel");
    f.taste(Key::Enter);
    assert_eq!(f.werte(), [-12, -12, -12, 50]);
    assert_eq!(
        f.p.aktuell(),
        foto,
        "Pfeile und Buchstaben entscheiden nichts"
    );
}

/// Nach dem Ziehen gelten → und ← wieder für das Foto (Design, Tasten).
#[test]
fn nach_dem_ziehen_entscheiden_die_pfeile() {
    let mut f = Fall::neu();
    for (taste, entscheidung) in [
        (Key::ArrowRight, Entscheidung::Ja),
        (Key::ArrowLeft, Entscheidung::Nein),
    ] {
        let foto = f.p.aktuell();
        let bahn = f.ort("hell");
        f.bild(vec![Event::PointerMoved(stelle(bahn, 0.0))]);
        f.bild(vec![knopf(stelle(bahn, 0.0), true)]);
        f.bild(vec![Event::PointerMoved(stelle(bahn, 20.0))]);
        f.bild(vec![knopf(stelle(bahn, 20.0), false)]);
        f.bild(vec![Event::PointerMoved(MITTE)]);
        f.taste(taste);
        f.ruhen();
        assert_eq!(f.von(&foto).licht.hell, 20, "{taste:?}");
        assert_eq!(f.p.auswahl().entscheidung(&foto), Some(entscheidung));
        assert_ne!(f.p.aktuell(), foto);
    }
}

/// Mit Tab gewählt stellen die Pfeile den Regler, aber nur bei diesem Foto.
#[test]
fn beim_naechsten_foto_ist_kein_regler_mehr_gewaehlt() {
    let mut f = Fall::neu();
    let erstes = f.p.aktuell();
    f.mit_tab("hell");
    f.taste(Key::ArrowRight);
    f.taste(Key::ArrowRight);
    assert_eq!(f.licht().hell, 2);
    assert_eq!(f.p.aktuell(), erstes);

    f.taste(Key::D);
    f.ruhen();
    let zweites = f.p.aktuell();
    assert_ne!(zweites, erstes);
    f.taste(Key::ArrowRight);
    f.ruhen();
    assert_eq!(f.von(&zweites).licht, Licht::default());
    assert_eq!(f.p.auswahl().entscheidung(&zweites), Some(Entscheidung::Ja));
    assert_ne!(f.p.aktuell(), zweites);
}

/// Wer eine Zahl tippt und gleich „Ja“ klickt, meint noch dieses Foto.
#[test]
fn getipptes_gilt_auch_ohne_enter_fuer_das_richtige_foto() {
    for schnell in [false, true] {
        let mut f = Fall::neu();
        let foto = f.p.aktuell();
        f.klick("hell:wert");
        f.tippen("20");
        let ja = f.ort("ja").center();
        if schnell {
            let klick = vec![Event::PointerMoved(ja), knopf(ja, true), knopf(ja, false)];
            f.bild(klick);
            f.bild(vec![]);
        } else {
            f.druecken(ja);
        }
        f.ruhen();
        assert_eq!(f.von(&foto).licht.hell, 20, "schnell: {schnell}");
        assert_eq!(f.p.auswahl().entscheidung(&foto), Some(Entscheidung::Ja));
        assert_ne!(f.p.aktuell(), foto);
        assert_eq!(f.licht(), Licht::default(), "das nächste ist unberührt");
    }
}

/// S37: Der Knopf zeigt selbst, ob es an ist. Die Taste gilt überall und meldet sich deshalb.
#[test]
fn automatisch_per_knopf_und_taste() {
    let mut f = Fall::neu();
    f.befehl(Befehl::LichtSetzen(Licht {
        waerme: 8,
        ..Licht::default()
    }));
    let an = |automatisch| Licht {
        automatisch,
        waerme: 8,
        ..Licht::default()
    };
    f.klick("auto");
    assert_eq!(f.licht(), an(true));
    f.klick("auto");
    assert_eq!(f.licht(), an(false));
    f.mit_tab("auto");
    f.taste(Key::Space);
    assert_eq!(f.licht(), an(true));
    assert_eq!(f.hinweise, []);

    f.taste(Key::E);
    assert_eq!(f.licht(), an(false));
    f.bild(vec![]);
    f.steht_da("Wieder wie das Original");
    // auch ohne offene Leiste
    f.taste(Key::L);
    f.taste(Key::E);
    assert_eq!(f.licht(), an(true));
    f.bild(vec![]);
    f.steht_da("Automatisch verbessert");
    assert_eq!(
        f.hinweise,
        [Hinweis::Automatisch(false), Hinweis::Automatisch(true)]
    );
}

#[test]
fn zuruecksetzen_nimmt_nur_licht_und_farbe_zurueck() {
    let mut f = Fall::neu();
    f.befehl(Befehl::WerkzeugOeffnen(Werkzeug::Zuschnitt));
    f.befehl(Befehl::BegradigenSetzen(4.0));
    f.befehl(Befehl::WerkzeugOeffnen(Werkzeug::Anpassen));
    f.ruhen();
    let vorher = f.von(&f.p.aktuell());
    assert_eq!(vorher.begradigen, 4.0);
    for mit_maus in [true, false] {
        f.klick("auto");
        let ort = stelle(f.ort("kon"), -30.0);
        f.druecken(ort);
        assert_eq!((f.licht().automatisch, f.licht().kontrast), (true, -30));
        if mit_maus {
            f.klick("zurueck");
        } else {
            f.mit_tab("zurueck");
            f.taste(Key::Enter);
        }
        assert_eq!(f.von(&f.p.aktuell()), vorher);
    }
}

/// N17: Umschalten mit Maus und Taste, mit Marke auf dem Foto, ohne die Bearbeitung anzufassen.
#[test]
fn vorher_und_nachher() {
    let mut f = Fall::neu();
    f.druecken(stelle(f.ort("sat"), 40.0));
    let stand = f.p.auswahl().fotos.clone();
    let marke = |f: &Fall| f.p.lage("vorh");
    assert_eq!(marke(&f), None);
    let karte = f.p.lage("karte").unwrap();
    for an in [true, false, true] {
        f.klick(if an { "vn:1" } else { "vn:0" });
        assert_eq!(f.p.z.original, an);
        assert_eq!(f.p.auswahl().fotos, stand);
        let ecke = marke(&f).map(|m| m.min);
        assert_eq!(ecke, an.then_some(karte.min + vec2(14.0, 14.0)));
        assert_eq!(f.p.lage("karte"), Some(karte), "das Foto springt nicht");
    }
    for an in [false, true] {
        f.taste(Key::O);
        assert_eq!((f.p.z.original, marke(&f).is_some()), (an, an));
        assert_eq!(f.p.auswahl().fotos, stand);
    }
    f.mit_tab("vn:0");
    f.taste(Key::Space);
    assert!(!f.p.z.original);
    // Das nächste Foto beginnt wieder mit „Nachher“
    f.taste(Key::O);
    f.klick("ja");
    f.ruhen();
    assert_eq!((f.p.z.original, marke(&f)), (false, None));
    assert_eq!(f.hinweise, []);
}

/// Beim Wischen wandert die Marke mit dem Foto und neigt sich mit ihm.
#[test]
fn marke_haengt_am_foto() {
    let mut f = Fall::neu();
    f.taste(Key::O);
    let marke = |f: &Fall| {
        f.p.ctx
            .read_response(Id::unique("vorh"))
            .unwrap()
            .rect
            .center()
    };
    let ruhe = marke(&f) - f.p.lage("karte").unwrap().center();
    f.bild(vec![Event::PointerMoved(MITTE), knopf(MITTE, true)]);
    for weit in [30.0, 60.0, 90.0] {
        f.bild(vec![Event::PointerMoved(MITTE + vec2(weit, 0.0))]);
        f.bild(vec![]);
        let jetzt = marke(&f) - f.p.lage("karte live").unwrap().center();
        assert!(
            (jetzt.length() - ruhe.length()).abs() < 0.1,
            "bleibt an der Ecke"
        );
        // Nach rechts gewischt neigt sich das Foto im Uhrzeigersinn, links oben geht es hoch
        assert!(jetzt.y < ruhe.y && jetzt.x > ruhe.x, "{jetzt:?} {ruhe:?}");
    }
}

/// N18: ein Schritt, mit Zahl, und „Rückgängig“ in der Meldung nimmt alles zurück.
#[test]
fn auf_aehnliche_und_auf_den_ordner() {
    assert_eq!(Fall::neu().da("uebern"), None, "nur mit ähnlichen Fotos");
    for (teil, betroffen, satz) in [
        ("uebern", vec![3, 4], "Übertragen auf 2 ähnliche Fotos."),
        (
            "ordnerl",
            vec![0, 1, 3, 4, 5],
            "Licht und Farbe gelten jetzt für 5 weitere Fotos in „Sommer am Meer“.",
        ),
    ] {
        for mit_maus in [true, false] {
            let mut f = Fall::bei_aehnlichen(GROESSE);
            f.druecken(stelle(f.ort("war"), 30.0));
            f.bild(vec![Event::PointerMoved(MITTE)]);
            let (licht, fotos) = (f.licht(), f.fotos());
            assert_eq!(licht.waerme, 30);
            let vorher = f.p.auswahl().clone();
            if mit_maus {
                f.klick(teil);
            } else {
                f.mit_tab(teil);
                f.taste(Key::Enter);
            }
            f.bild(vec![]);
            f.steht_da(satz);
            let auswahl = f.p.auswahl();
            assert_eq!(auswahl.verlauf.len(), vorher.verlauf.len() + 1);
            let letzter = auswahl.verlauf.last();
            assert!(matches!(letzter, Some(Schritt::Uebertragen { .. })));
            for (nr, foto) in fotos.iter().enumerate().filter(|(nr, _)| *nr != 2) {
                let hat = f.von(foto).licht == licht;
                assert_eq!(hat, betroffen.contains(&nr), "{teil}: Foto {nr}");
            }

            // „Rückgängig“ steht in der Meldung selbst
            let meldung = f.p.lage("toast bar").unwrap();
            f.druecken(meldung.right_center() - vec2(40.0, 0.0));
            assert_eq!(f.p.auswahl().fotos, vorher.fotos, "{teil}");
            assert_eq!(f.p.auswahl().verlauf, vorher.verlauf);
            assert_eq!(f.p.aktuell(), fotos[2], "bleibt beim Foto");
        }
    }
}

/// Auch im kleinsten Fenster passt alles in eine Zeile, selbst mit allen Knöpfen.
#[test]
fn alles_passt_ins_kleinste_fenster() {
    for (groesse, tasten) in [(KLEIN, true), (KLEIN, false), (GROESSE, true)] {
        let mut f = Fall::bei_aehnlichen(groesse);
        f.p.z.einstellungen.aussehen.tasten_zeigen = tasten;
        f.ruhen();
        let reihe = ["vn:1", "vn:0", "auto", "uebern", "ordnerl", "zurueck"].map(|t| f.ort(t));
        let leiste = f.p.lage("zus z-licht").unwrap();
        for paar in reihe.windows(2) {
            assert!(paar[0].right() <= paar[1].left() + 0.1, "{reihe:?}");
        }
        for (ort, wer) in reihe.iter().zip(["vn:1", "vn:0", "auto", "uebern"]) {
            assert!(leiste.contains_rect(*ort), "{wer} ragt heraus");
        }
        assert!(leiste.contains_rect(reihe[5]));
        for text in [
            "Vorher",
            "Automatisch",
            "Auf ähnliche übertragen",
            "Auf ganzen Ordner",
        ] {
            f.steht_da(text);
        }
    }
}

#[test]
fn vorleseprogramme_nennen_alles_beim_namen() {
    let mut f = Fall::bei_aehnlichen(GROESSE);
    f.p.ctx.enable_accesskit();
    f.taste(Key::O);
    f.druecken(stelle(f.ort("hell"), -20.0));
    f.klick("auto");
    let knoten = f.bild(vec![]);
    let finden = |teil: &str| {
        let hier = knoten.iter().find(|k| k.author_id() == Some(teil));
        hier.unwrap_or_else(|| panic!("{teil} fehlt"))
    };
    use accesskit::{Role, Toggled};
    for (teil, name, wert) in [
        ("hell", "Helligkeit", "-20"),
        ("kon", "Kontrast", "0"),
        ("war", "Wärme", "0"),
        ("sat", "Sättigung", "0"),
    ] {
        let k = finden(teil);
        assert_eq!(
            (k.role(), k.label(), k.value()),
            (Role::Slider, Some(name), Some(wert))
        );
        assert_eq!(
            (k.min_numeric_value(), k.max_numeric_value()),
            (Some(-50.0), Some(50.0))
        );
        let feld = finden(&format!("{teil}:wert")).label().map(str::to_owned);
        assert_eq!(feld, Some(format!("{name} eintippen")));
    }
    for (teil, name, an) in [
        ("vn:1", "Vorher", Some(Toggled::True)),
        ("vn:0", "Nachher", Some(Toggled::False)),
        ("auto", "Automatisch", Some(Toggled::True)),
        ("uebern", "Auf ähnliche übertragen", None),
        ("ordnerl", "Auf ganzen Ordner", None),
    ] {
        let k = finden(teil);
        assert_eq!((k.role(), k.label()), (Role::Button, Some(name)));
        assert_eq!(k.toggled(), an, "{teil}");
    }
    let zurueck = finden("zurueck").label().unwrap();
    assert!(zurueck.starts_with("Zurücksetzen"), "{zurueck}");
    let marke = |k: &&accesskit::Node| k.role() == Role::Label && k.value() == Some("Vorher");
    assert!(knoten.iter().any(|k| marke(&k)), "Marke auf dem Foto");
}

/// Eine andere Taste gilt sofort und steht auch da.
#[test]
fn eigene_taste_steht_am_knopf() {
    let mut f = Fall::neu();
    let tasten = &mut f.p.z.einstellungen.tasten;
    tasten.insert("automatisch".into(), vec!["X".into()]);
    f.bild(vec![]);
    f.bild(vec![]);
    f.steht_da("X");
    f.taste(Key::X);
    assert!(f.licht().automatisch);
}
