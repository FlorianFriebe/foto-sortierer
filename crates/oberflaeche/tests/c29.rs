//! Leiste für den Zuschnitt: Formate, Rand, Regler und alle Hilfslinien.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod grafik;
mod programm;

use egui::{
    Event, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, RawInput, Rect, TouchPhase, Vec2,
    accesskit, pos2, vec2,
};
use egui_kittest::Harness;
use image::{RgbImage, imageops};
use kern::{
    anwenden::anwenden,
    auswahl::{Bearbeitung, Entscheidung, Hilfslinie, Lage, LinienArt, Rand},
    befehl::{Auftrag, Befehl, Hinweis},
    einstellungen::Uebergaenge,
    zustand::{Werkzeug, Zustand},
};
use oberflaeche::{
    ansicht::aussuchen::karte,
    bilder::Bilder,
    kennung::{Merkmal, aufgezeichnet},
    rahmen::Fenster,
};
use programm::{GROESSE, MITTE, Programm, beispiel, knopf, taste};

/// Das kleinste Fenster ohne Titelleiste
const KLEIN: Rect = Rect {
    min: Pos2::ZERO,
    max: pos2(980.0, 588.0),
};

// ---------- Hilfen ----------

/// Das Fenster mit offenem Zuschnitt. Es merkt sich auch, was unten gemeldet wird.
struct Probe {
    p: Programm,
    fenster: Rect,
    hinweise: Vec<Hinweis>,
    auftraege: Vec<Auftrag>,
    baum: Vec<accesskit::Node>,
    gewaehlt: Option<String>,
}

fn offen() -> Probe {
    offen_in(GROESSE)
}

fn offen_in(fenster: Rect) -> Probe {
    let mut p = Programm::neu("aussuchen");
    p.z.einstellungen.aussehen.uebergaenge = Uebergaenge::Aus;
    p.tun(Befehl::WerkzeugOeffnen(Werkzeug::Zuschnitt));
    p.ctx.enable_accesskit();
    let mut probe = Probe {
        p,
        fenster,
        hinweise: Vec::new(),
        auftraege: Vec::new(),
        baum: Vec::new(),
        gewaehlt: None,
    };
    probe.ruhen();
    probe
}

impl Probe {
    fn bild(&mut self, events: Vec<Event>) {
        self.p.ms += 16.0;
        let eingabe = RawInput {
            screen_rect: Some(self.fenster),
            time: Some(self.p.ms / 1000.0),
            events,
            ..Default::default()
        };
        let mut befehle = Vec::new();
        let (f, z, bilder) = (&mut self.p.fenster, &self.p.z, &self.p.bilder);
        let mut aus = self
            .p
            .ctx
            .run_ui(eingabe, |ui| befehle.extend(f.zeichnen(ui, z, bilder)));
        aus.textures_delta.clear();
        let baum = aus.platform_output.accesskit_update.unwrap();
        let fokus = baum.nodes.iter().find(|(id, _)| *id == baum.focus);
        self.gewaehlt = fokus.and_then(|(_, k)| k.author_id().map(str::to_owned));
        self.baum = baum.nodes.into_iter().map(|(_, k)| k).collect();
        for befehl in befehle {
            self.tun(befehl);
        }
    }

    fn tun(&mut self, befehl: Befehl) {
        let zeit = self.p.z.jetzt;
        for auftrag in anwenden(&mut self.p.z, befehl, zeit) {
            match auftrag {
                Auftrag::Hinweis(hinweis) => self.hinweise.push(hinweis),
                andere => self.auftraege.push(andere),
            }
        }
    }

    fn ruhen(&mut self) {
        for _ in 0..40 {
            self.bild(vec![]);
        }
    }

    fn b(&self) -> Bearbeitung {
        let z = &self.p.z;
        z.bearbeitung(z.aktiv().unwrap(), z.aktuell().unwrap())
    }

    fn knoten(&self, teil: &str) -> &accesskit::Node {
        let mut alle = self.baum.iter();
        alle.find(|k| k.author_id() == Some(teil))
            .unwrap_or_else(|| panic!("{teil} fehlt"))
    }

    fn gibt_es(&self, teil: &str) -> bool {
        self.baum.iter().any(|k| k.author_id() == Some(teil))
    }

    fn name(&self, teil: &str) -> &str {
        self.knoten(teil).label().unwrap()
    }

    fn lage(&self, teil: &str) -> Rect {
        let b = self.knoten(teil).bounds().unwrap();
        let [x0, y0, x1, y1] = [b.x0, b.y0, b.x1, b.y1].map(|v| v as f32);
        Rect::from_min_max(pos2(x0, y0), pos2(x1, y1))
    }

    fn druecken(&mut self, ort: Pos2, button: PointerButton) {
        self.bild(vec![Event::PointerMoved(ort)]);
        for pressed in [true, false] {
            self.bild(vec![Event::PointerButton {
                pos: ort,
                button,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.ruhen();
    }

    fn klick(&mut self, teil: &str) {
        self.druecken(self.lage(teil).center(), PointerButton::Primary);
    }

    fn taste(&mut self, key: Key) {
        self.mit(key, Modifiers::NONE);
    }

    fn mit(&mut self, key: Key, modifiers: Modifiers) {
        self.bild(taste(key, modifiers));
        self.ruhen();
    }

    /// Ersetzt, was im Feld steht, durch diesen Text.
    fn tippen(&mut self, text: &str) {
        self.bild(taste(Key::A, Modifiers::COMMAND));
        if text.is_empty() {
            self.bild(taste(Key::Backspace, Modifiers::NONE));
        }
        for zeichen in text.chars() {
            self.bild(vec![Event::Text(zeichen.into())]);
        }
        self.ruhen();
    }

    /// Mit Tab bis zu diesem Teil.
    fn tab_bis(&mut self, teil: &str) {
        for _ in 0..60 {
            self.bild(taste(Key::Tab, Modifiers::NONE));
            self.bild(vec![]);
            if self.gewaehlt.as_deref() == Some(teil) {
                return self.ruhen();
            }
        }
        panic!("{teil} ist mit Tab nicht zu erreichen");
    }

    fn feldtext(&self, teil: &str) -> String {
        let feld = self.lage(teil);
        let alle = aufgezeichnet(&self.p.ctx).into_iter();
        let mut felder =
            alle.filter(|m| m.teil == "feld" && m.lage.distance_to_pos(feld.center()) == 0.0);
        felder
            .next()
            .unwrap()
            .text
            .map_or(String::new(), |t| t.text)
    }

    fn form(&self) -> f32 {
        let r = karte::lage(&self.p.ctx).unwrap().ausschnitt;
        r.width() / r.height()
    }
}

fn an(k: &accesskit::Node) -> bool {
    k.toggled() == Some(accesskit::Toggled::True)
}

// ---------- Formate ----------

#[test]
fn formate_drehen_sich_bei_hoch_mit() {
    const ALLE: [(&str, &str, &str, f32); 9] = [
        (
            "form:rahmen",
            "Format Rahmen 16:9",
            "Format Rahmen 16:9",
            16.0 / 9.0,
        ),
        ("form:16:9", "Format 16:9", "Format 9:16", 16.0 / 9.0),
        ("form:16:10", "Format 16:10", "Format 10:16", 1.6),
        ("form:3:2", "Format 3:2", "Format 2:3", 1.5),
        ("form:4:3", "Format 4:3", "Format 3:4", 4.0 / 3.0),
        ("form:5:4", "Format 5:4", "Format 4:5", 1.25),
        ("form:1:1", "Format 1:1", "Format 1:1", 1.0),
        ("form:2:1", "Format 2:1", "Format 1:2", 2.0),
        ("form:21:9", "Format 21:9", "Format 9:21", 21.0 / 9.0),
    ];
    let mut t = offen();
    for (hoch, lage) in [(false, "richt:Quer"), (true, "richt:Hochkant")] {
        t.klick(lage);
        assert!(an(t.knoten(lage)));
        for (teil, quer, gedreht, soll) in ALLE {
            // Tab rollt die Reihe weiter, bis das Format zu sehen ist
            t.tab_bis(teil);
            let reihe = t.lage("richt:Hochkant").right()..=t.lage("efneu").left();
            let knopf = t.lage(teil).x_range();
            assert!(
                reihe.contains(&knopf.min) && reihe.contains(&knopf.max),
                "{teil}"
            );
            t.taste(Key::Enter);
            assert!(an(t.knoten(teil)), "{teil}");
            assert_eq!(t.name(teil), if hoch { gedreht } else { quer });
            let soll = if hoch { 1.0 / soll } else { soll };
            assert!((t.form() / soll - 1.0).abs() < 0.01, "{teil}: {}", t.form());
        }
    }
}

#[test]
fn das_mausrad_rollt_die_reihe_und_nicht_den_zoom() {
    let mut t = offen();
    let vorher = t.lage("form:16:9");
    t.bild(vec![Event::PointerMoved(vorher.center())]);
    for _ in 0..6 {
        t.bild(vec![Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, -50.0),
            phase: TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        }]);
    }
    t.ruhen();
    let ende = t.lage("form:21:9").right();
    assert!(
        (ende - (t.lage("efneu").left() - 8.0)).abs() < 1.0,
        "{ende}"
    );
    assert_eq!(t.b().zoom, 1.0);
    // Was dort liegt, lässt sich auch anklicken
    t.klick("form:21:9");
    assert_eq!(t.b().form, Some([21.0, 9.0]));
}

#[test]
fn eigenes_format_mit_komma_merken_und_entfernen() {
    let mut t = offen();
    t.klick("efneu");
    assert_eq!(t.b().form, Some([7.0, 5.0]));
    assert_eq!(t.gewaehlt.as_deref(), Some("efb"));
    assert_eq!([t.feldtext("efb"), t.feldtext("efh")], ["7", "5"]);
    // Die 7 ist markiert, Tippen ersetzt sie
    for zeichen in ["1", ",", "8", "5"] {
        t.bild(vec![Event::Text(zeichen.into())]);
    }
    t.bild(vec![]);
    assert_eq!(t.feldtext("efb"), "1,85");
    t.taste(Key::Tab);
    assert_eq!(t.gewaehlt.as_deref(), Some("efh"));
    t.bild(vec![Event::Text("1".into())]);
    t.ruhen();
    assert_eq!(t.b().form, Some([1.85, 1.0]));
    assert!((t.form() - 1.85).abs() < 0.02, "{}", t.form());
    assert_eq!(t.hinweise, []);

    t.klick("efmerk");
    assert_eq!(t.p.z.einstellungen.formate, [[1.85, 1.0]]);
    assert_eq!(t.hinweise, [Hinweis::Gemerkt("1,85:1".into())]);
    assert!(t.gibt_es("efneu") && !t.gibt_es("efb"));
    let neu = "form:1.85:1";
    assert!(an(t.knoten(neu)));
    assert_eq!(t.name(neu), "Format 1,85:1");
    // Es ist gleich zu sehen, die Reihe ist dorthin gerollt
    assert!(t.lage(neu).right() < t.lage("efneu").left());
    t.klick("richt:Hochkant");
    assert_eq!(t.name(neu), "Format 1:1,85");
    assert!((t.form() - 1.0 / 1.85).abs() < 0.02);

    // Rechtsklick und „Entfernen“
    t.druecken(t.lage(neu).center(), PointerButton::Secondary);
    t.klick("form-weg");
    assert!(t.p.z.einstellungen.formate.is_empty());
    assert!(!t.gibt_es(neu));
    // Dem Foto bleibt sein Format, die Felder zeigen es so, wie es liegt
    assert_eq!(t.b().form, Some([1.85, 1.0]));
    assert_eq!([t.feldtext("efb"), t.feldtext("efh")], ["1", "1,85"]);

    // Dasselbe nur mit Tasten
    t.tab_bis("efmerk");
    t.taste(Key::Enter);
    t.tab_bis(neu);
    t.mit(Key::F10, Modifiers::SHIFT);
    assert_eq!(t.gewaehlt.as_deref(), Some("form-weg"));
    t.taste(Key::Enter);
    assert!(t.p.z.einstellungen.formate.is_empty());
}

#[test]
fn unsinnige_werte_aendern_nichts_und_bleiben_stehen() {
    for (breite, hoehe) in [
        ("abc", "5"),
        ("0", "5"),
        ("-3", "2"),
        ("", "5"),
        ("51", "5"),
        ("7", "0,5"),
        ("1:2", "3"),
        ("inf", "1"),
    ] {
        let fall = format!("{breite}:{hoehe}");
        let mut t = offen();
        t.klick("efneu");
        t.tippen(breite);
        t.klick("efh");
        t.tippen(hoehe);
        let form = t.b().form;
        let gut = kern::einstellungen::form_gueltig(form.unwrap());
        assert!(gut, "{fall}: {form:?}");
        // Solange getippt wird, stört keine Meldung
        assert_eq!(t.hinweise, [], "{fall}");
        t.taste(Key::Enter);
        assert_eq!(t.hinweise, [Hinweis::FormUngueltig], "{fall}");
        t.klick("efmerk");
        assert_eq!(t.hinweise.last(), Some(&Hinweis::FormUngueltig), "{fall}");
        assert!(t.p.z.einstellungen.formate.is_empty(), "{fall}");
        assert_eq!([t.feldtext("efb"), t.feldtext("efh")], [breite, hoehe]);
        assert_eq!(t.b().form, form, "{fall}");
        assert_eq!(t.p.z.werkzeug, Some(Werkzeug::Zuschnitt));
    }
}

#[test]
fn felder_folgen_dem_foto_und_verschwinden_mit_einem_festen_format() {
    let mut t = offen();
    t.klick("efneu");
    // Unterwegs gibt es 16:9 schon, die Felder bleiben trotzdem
    t.tippen("16");
    t.klick("efh");
    t.tippen("9");
    assert_eq!(t.b().form, Some([16.0, 9.0]));
    assert!(t.gibt_es("efb"));
    t.klick("form:3:2");
    assert!(!t.gibt_es("efb"));

    // Beim nächsten Foto ist das Format wieder frei, zurück ist es noch da
    t.klick("efneu");
    let erstes = t.p.aktuell();
    let anderes = t.p.z.fotos(t.p.auswahl());
    let anderes = anderes.iter().find(|f| f.id != erstes).unwrap().id.clone();
    t.tun(Befehl::FotoZeigen(anderes));
    t.ruhen();
    assert_eq!(t.b().form, None);
    assert!(!t.gibt_es("efb"));
    t.tun(Befehl::FotoZeigen(erstes));
    t.ruhen();
    assert_eq!([t.feldtext("efb"), t.feldtext("efh")], ["7", "5"]);

    // Schließen und wieder öffnen
    t.klick("form:rahmen");
    t.klick("efneu");
    t.tippen("16");
    t.taste(Key::Escape);
    assert_eq!(
        t.p.z.werkzeug,
        Some(Werkzeug::Zuschnitt),
        "Esc verlässt nur das Feld"
    );
}

// ---------- Ganz und Rand ----------

#[test]
fn ganz_zeigt_den_rand_statt_des_zooms() {
    let mut t = offen();
    assert!(t.gibt_es("z") && !t.gibt_es("rand"));
    t.taste(Key::F);
    assert_eq!(t.b().lage, Lage::Ganz);
    assert!(an(t.knoten("form:ganz")) && !an(t.knoten("form:rahmen")));
    assert!(!an(t.knoten("richt:Quer")) && !an(t.knoten("richt:Hochkant")));
    assert!(!t.gibt_es("z"));
    assert_eq!(t.knoten("rand").value(), Some("Unscharf"));

    t.klick("rand");
    assert_eq!(t.gewaehlt.as_deref(), Some("rand:unscharf"));
    assert!(t.gibt_es("randst"));
    // Alles mit Tasten: zum Regler, drei Schritte, dann zum Knopf darunter
    t.tab_bis("randst");
    for _ in 0..3 {
        t.taste(Key::ArrowRight);
    }
    assert_eq!(t.b().rand, Rand::Unscharf(43));
    t.tab_bis("randneu");
    t.taste(Key::Enter);
    assert_eq!(t.p.z.einstellungen.rand, Rand::Unscharf(43));

    for (teil, soll) in [
        ("rand:fotofarbe", Rand::Fotofarbe),
        ("rand:schwarz", Rand::Schwarz),
        ("rand:weiss", Rand::Weiss),
    ] {
        t.klick(teil);
        assert_eq!(t.b().rand, soll);
        assert!(!t.gibt_es("randst"), "Stärke gibt es nur bei Unscharf");
        assert_eq!(t.p.z.einstellungen.rand, Rand::Unscharf(43));
    }
    t.klick("rand:unscharf");
    assert_eq!(t.b().rand, Rand::Unscharf(43));
    t.klick("randst:wert");
    t.tippen("80");
    t.taste(Key::Enter);
    assert_eq!(t.b().rand, Rand::Unscharf(80));

    // Esc schließt zuerst die Liste, dann das Werkzeug
    t.taste(Key::Escape);
    assert!(!t.gibt_es("randneu"));
    assert_eq!(t.p.z.werkzeug, Some(Werkzeug::Zuschnitt));
    t.klick("richt:Quer");
    assert!(t.gibt_es("z") && !t.gibt_es("rand"));
}

// ---------- Regler und Zurücksetzen ----------

#[test]
fn regler_und_zuruecksetzen() {
    let mut t = offen();
    let z = t.lage("z");
    t.druecken(z.center(), PointerButton::Primary);
    assert!((t.b().zoom - 4.5).abs() < 0.06, "{}", t.b().zoom);
    // Mit Tab gewählt geht es mit den Pfeiltasten in Zehnteln
    let vorher = t.b().zoom;
    t.tab_bis("z");
    t.taste(Key::ArrowRight);
    assert!((t.b().zoom - vorher - 0.1).abs() < 1e-3);

    t.tab_bis("fein");
    t.taste(Key::ArrowRight);
    assert_eq!(t.b().begradigen, 0.1);
    t.taste(Key::End);
    assert_eq!(t.b().begradigen, 45.0);
    t.klick("fein:wert");
    t.tippen("-2,3");
    t.taste(Key::Enter);
    assert_eq!(t.b().begradigen, -2.3);
    // Beim Ziehen rastet er bei 0 ein
    let fein = t.lage("fein");
    t.druecken(fein.center() + vec2(0.5, 0.0), PointerButton::Primary);
    assert_eq!(t.b().begradigen, 0.0);

    for mit_taste in [false, true] {
        t.tun(Befehl::FormSetzen(Some([2.0, 1.0])));
        t.tun(Befehl::ZoomSetzen(3.0));
        t.tun(Befehl::BegradigenSetzen(5.0));
        t.tun(Befehl::Drehen(1));
        t.ruhen();
        if mit_taste {
            t.taste(Key::Num0);
        } else {
            t.klick("zurueck");
        }
        let b = t.b();
        assert_eq!(
            (b.form, b.zoom, b.begradigen, b.drehung),
            (None, 1.0, 0.0, 0)
        );
    }
}

/// Nach dem Ziehen gelten → und ← auch im Zuschnitt für das Foto.
#[test]
fn nach_dem_ziehen_am_zoom_heisst_rechts_ja() {
    let mut t = offen();
    let foto = t.p.aktuell();
    t.druecken(t.lage("z").center(), PointerButton::Primary);
    let zoom = t.b().zoom;
    t.taste(Key::ArrowRight);
    let a = t.p.auswahl();
    assert_eq!(a.entscheidung(&foto), Some(Entscheidung::Ja));
    assert_eq!(t.p.z.bearbeitung(a, &foto).zoom, zoom);
    assert_ne!(t.p.aktuell(), foto);
}

#[test]
fn knoepfe_fuer_den_horizont_geben_ihre_befehle_weiter() {
    let mut t = offen();
    t.klick("horiz");
    assert!(t.p.z.horizont && an(t.knoten("horiz")));
    t.klick("horiz");
    assert!(!t.p.z.horizont);
    t.klick("autoh");
    let foto = t.p.aktuell();
    assert!(t.auftraege.contains(&Auftrag::HorizontSuchen(foto)));
}

// ---------- Hilfslinien ----------

const ARTEN: [(LinienArt, &str); 7] = [
    (LinienArt::Aus, "Aus"),
    (LinienArt::Drittel, "Drittel"),
    (LinienArt::Raster, "Raster"),
    (LinienArt::GoldenerSchnitt, "Goldener Schnitt"),
    (LinienArt::Diagonale, "Diagonale"),
    (LinienArt::Dreieck, "Dreieck"),
    (LinienArt::Spirale, "Spirale"),
];

#[test]
fn hilfslinien_mit_klick_und_mit_i() {
    let mut t = offen();
    for (art, name) in &ARTEN[2..] {
        t.klick("linie-mehr");
        t.klick(&format!("linie-art:{name}"));
        assert_eq!(t.b().hilfslinie.art, *art);
        // Das letzte Feld trägt den gewählten Namen
        let feld = format!("linie:{name}");
        assert!(an(t.knoten(&feld)));
        // Die Liste bleibt zum Vergleichen offen
        assert!(t.gibt_es("linie-drehen"));
        t.taste(Key::Escape);
        assert!(!t.gibt_es("linie-drehen"));
        t.klick("linie:Aus");
        assert_eq!(t.b().hilfslinie.art, LinienArt::Aus);
        // Den Namen behält es auch, wenn gerade nichts zu sehen ist
        t.klick(&feld);
        assert_eq!(t.b().hilfslinie.art, *art);
    }

    t.klick("linie:Aus");
    for (art, _) in ARTEN.iter().cycle().skip(1).take(7) {
        t.taste(Key::I);
        assert_eq!(t.b().hilfslinie.art, *art);
    }
}

#[test]
fn vier_lagen_mit_klick_und_mit_umschalt_i() {
    let mut t = offen();
    t.klick("linie-mehr");
    let gesperrt = |t: &Probe| t.knoten("linie-drehen").is_disabled();
    assert!(gesperrt(&t), "Drittel sieht in jeder Lage gleich aus");
    t.klick("linie-art:Spirale");
    assert!(!gesperrt(&t));
    for soll in [1, 2, 3, 0] {
        t.klick("linie-drehen");
        assert_eq!(t.b().hilfslinie.drehung, soll);
    }
    t.taste(Key::Escape);
    for soll in [1, 2, 3, 0] {
        t.mit(Key::I, Modifiers::SHIFT);
        assert_eq!(t.b().hilfslinie.drehung, soll);
    }
    // Nur mit Tasten: Pfeil, Dreieck, Drehen
    t.tab_bis("linie-mehr");
    t.taste(Key::Enter);
    assert_eq!(t.gewaehlt.as_deref(), Some("linie-art:Spirale"));
    t.taste(Key::ArrowUp);
    t.taste(Key::Enter);
    assert_eq!(t.b().hilfslinie.art, LinienArt::Dreieck);
    t.taste(Key::End);
    t.taste(Key::Enter);
    assert_eq!(t.b().hilfslinie.drehung, 1);
}

type App = (Fenster, Zustand, Bilder);

/// Alle Farben einer Fläche, wie sie auf dem Bildschirm steht.
fn gemalt(linie: Hilfslinie, hoch: bool) -> RgbImage {
    let mut z = beispiel::ausgang("zuschnitt-quer").unwrap().zustand;
    z.einstellungen.aussehen.uebergaenge = Uebergaenge::Aus;
    let lage = if hoch { Lage::Hochkant } else { Lage::Quer };
    for befehl in [Befehl::LageSetzen(lage), Befehl::HilfslinieSetzen(linie)] {
        let zeit = z.jetzt;
        drop(anwenden(&mut z, befehl, zeit));
    }
    let app: App = (Fenster::neu(false), z, Bilder::default());
    let mut fenster = Harness::builder()
        .with_size(GROESSE.size())
        .with_context_setup(|ctx| oberflaeche::einrichten(ctx, Default::default()))
        .renderer(grafik::rechner())
        .build_ui_state(
            |ui, (fenster, z, bilder): &mut App| {
                drop(fenster.zeichnen(ui, z, bilder));
                if beispiel::nachladen(ui.ctx(), bilder) {
                    ui.ctx().request_repaint();
                }
            },
            app,
        );
    fenster.run();
    let r = karte::lage(&fenster.ctx).unwrap().ausschnitt;
    let bild = image::DynamicImage::ImageRgba8(fenster.render().unwrap()).into_rgb8();
    let [x, y, b, h] = [r.min.x, r.min.y, r.width(), r.height()].map(|v| v.round() as u32);
    imageops::crop_imm(&bild, x, y, b, h).to_image()
}

/// Wie viel heller es rund um diesen Punkt höchstens ist.
fn heller(mit: &RgbImage, ohne: &RgbImage, p: Vec2) -> i32 {
    let (b, h) = mit.dimensions();
    let ort = |anteil: f32, seite: u32| (anteil * seite as f32).round() as i32;
    let (x, y) = (ort(p.x, b), ort(p.y, h));
    let nah = (-1..=1).flat_map(|i| (-1..=1).map(move |j| (x + i, y + j)));
    nah.map(|(x, y)| {
        let hier = |bild: &RgbImage| {
            let punkt = bild.get_pixel(
                x.clamp(0, b as i32 - 1) as u32,
                y.clamp(0, h as i32 - 1) as u32,
            );
            punkt.0.iter().map(|w| i32::from(*w)).sum::<i32>()
        };
        hier(mit) - hier(ohne)
    })
    .max()
    .unwrap()
}

/// Jede Art als Bild: Auf den Linien ist es heller, daneben nicht. Zum Ansehen liegen die Bilder
/// in `target/referenz/hilfslinien`.
#[test]
fn alle_sieben_hilfslinien_als_bild() {
    let ordner =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/referenz/hilfslinien");
    std::fs::create_dir_all(&ordner).unwrap();
    // Punkte in Anteilen: auf einer Linie, dann daneben. Der Ausschnitt ist 16:9
    let phi = 0.618_034;
    let lot = 256.0 / (256.0 + 81.0);
    type Punkte<'a> = &'a [[f32; 2]];
    let faelle: [(usize, Punkte<'_>, Punkte<'_>); 6] = [
        (
            1,
            &[
                [1.0 / 3.0, 0.2],
                [2.0 / 3.0, 0.2],
                [0.2, 1.0 / 3.0],
                [0.2, 2.0 / 3.0],
            ],
            &[[0.5, 0.2], [0.2, 0.5]],
        ),
        (
            2,
            &[
                [1.0 / 6.0, 0.1],
                [0.5, 0.1],
                [5.0 / 6.0, 0.1],
                [0.1, 1.0 / 6.0],
                [0.1, 0.5],
            ],
            &[[0.25, 0.25]],
        ),
        (
            3,
            &[[phi, 0.2], [1.0 - phi, 0.2], [0.2, phi], [0.2, 1.0 - phi]],
            &[[1.0 / 3.0, 0.2], [0.5, 0.5]],
        ),
        (
            4,
            &[
                [0.2 * 0.5625, 0.2],
                [0.8 * 0.5625, 0.8],
                [1.0 - 0.3 * 0.5625, 0.3],
                [0.2 * 0.5625, 0.8],
            ],
            &[[0.5, 0.2], [0.3, 0.3]],
        ),
        (
            5,
            &[
                [0.2, 0.2],
                [0.9, 0.9],
                [(1.0 + lot) / 2.0, lot / 2.0],
                [(1.0 - lot) / 2.0, 1.0 - lot / 2.0],
            ],
            &[[0.2, 0.8], [0.8, 0.2]],
        ),
        // Mitte des ersten und des zweiten Bogens
        (
            6,
            &[
                [phi * (1.0 - 0.5_f32.sqrt()), 1.0 - 0.5_f32.sqrt()],
                [
                    phi + 0.381_966 * 0.5_f32.sqrt(),
                    phi * (1.0 - 0.5_f32.sqrt()),
                ],
            ],
            &[[0.8, 0.1], [0.5, 0.5]],
        ),
    ];
    let bild = |art, drehung, hoch| gemalt(Hilfslinie { art, drehung }, hoch);
    let ohne = bild(LinienArt::Aus, 0, false);
    ohne.save(ordner.join("Aus.png")).unwrap();
    for (nr, auf, daneben) in faelle {
        let (art, name) = ARTEN[nr];
        let lagen = if nr >= 5 { 4 } else { 1 };
        for lage in 0..lagen {
            let mit = bild(art, lage, false);
            mit.save(ordner.join(format!("{name}-{lage}.png"))).unwrap();
            // Das Dreieck hat nur zwei Lagen, danach beginnt es von vorn
            let lage = if art == LinienArt::Dreieck {
                lage % 2
            } else {
                lage
            };
            let um = |[x, y]: [f32; 2]| {
                vec2(
                    if lage & 1 == 0 { x } else { 1.0 - x },
                    if lage & 2 == 0 { y } else { 1.0 - y },
                )
            };
            for p in auf {
                let h = heller(&mit, &ohne, um(*p));
                assert!(h > 40, "{name}, Lage {lage}: keine Linie bei {p:?}, {h}");
            }
            for p in daneben {
                let h = heller(&mit, &ohne, um(*p));
                assert!(h < 10, "{name}, Lage {lage}: Linie bei {p:?}, {h}");
            }
        }
    }
    // Hochkant folgt die Spirale der langen Seite
    let (mit, ohne) = (
        bild(LinienArt::Spirale, 0, true),
        bild(LinienArt::Aus, 0, true),
    );
    mit.save(ordner.join("Spirale-hoch.png")).unwrap();
    let p = vec2(1.0 - 0.5_f32.sqrt(), phi * (1.0 - 0.5_f32.sqrt()));
    assert!(heller(&mit, &ohne, p) > 40);
}

// ---------- Namen und kleines Fenster ----------

#[test]
fn alles_hat_einen_namen_und_ist_mit_tab_zu_erreichen() {
    let mut t = offen();
    for (teil, name) in [
        ("richt:Quer", "Quer"),
        ("richt:Hochkant", "Hoch"),
        ("form:rahmen", "Format Rahmen 16:9"),
        ("form:ganz", "Format Ganz"),
        ("efneu", "Eigenes Format"),
        ("z", "Zoom"),
        ("z:wert", "Zoom eintippen"),
        ("fein", "Begradigen"),
        ("fein:wert", "Begradigen eintippen"),
        ("horiz", "Horizont zeichnen"),
        ("autoh", "Horizont von allein ausrichten (Umschalt+X)"),
        ("linie:Aus", "Aus"),
        ("linie:Drittel", "Drittel"),
        ("linie:Raster", "Raster"),
        ("linie-mehr", "Weitere Hilfslinien"),
        ("zurueck", "Zurücksetzen (0)"),
    ] {
        t.tab_bis(teil);
        assert_eq!(t.name(teil), name);
    }
    t.klick("efneu");
    for (teil, name) in [
        ("efb", "Breite"),
        ("efh", "Höhe"),
        ("efmerk", "Format merken"),
    ] {
        assert_eq!(t.name(teil), name);
    }
}

/// Mit dem längsten Namen und mit den Feldern für ein eigenes Format.
#[test]
fn im_kleinsten_fenster_ist_nichts_abgeschnitten() {
    let mut t = offen_in(KLEIN);
    t.klick("linie-mehr");
    t.klick("linie-art:Goldener Schnitt");
    let liste = t.lage("linie-art:Raster").union(t.lage("linie-drehen"));
    assert!(KLEIN.shrink(12.0).contains_rect(liste), "{liste}");
    t.taste(Key::Escape);
    let teile = |t: &Probe| -> Vec<Merkmal> { aufgezeichnet(&t.p.ctx) };
    let feld = teile(&t)
        .into_iter()
        .find(|m| m.teil == "zus z-crop")
        .unwrap()
        .lage;
    let feste = [
        "z",
        "fein",
        "horiz",
        "autoh",
        "linie:Aus",
        "linie:Goldener Schnitt",
        "zurueck",
    ];
    let pruefen = |t: &Probe, feste: &[&str]| {
        let mut bisher = feld.left();
        for teil in feste {
            let lage = t.lage(teil);
            assert!(feld.contains_rect(lage), "{teil}: {lage}");
            assert!(lage.left() >= bisher, "{teil} liegt über seinem Nachbarn");
            bisher = lage.right();
        }
    };
    pruefen(&t, &feste);
    assert!(t.lage("fein").width() >= 136.0);
    t.klick("efneu");
    pruefen(
        &t,
        &["richt:Quer", "richt:Hochkant", "efb", "efh", "efmerk"],
    );
    t.taste(Key::Enter);
    t.taste(Key::F);
    t.klick("rand");
    let liste = t.lage("rand:unscharf").union(t.lage("randneu"));
    assert!(KLEIN.shrink(12.0).contains_rect(liste), "{liste}");
    // Bei „Ganz“ bleibt die Stelle des Fotos frei, an der die Maus sonst zieht
    t.taste(Key::Escape);
    t.bild(vec![
        Event::PointerMoved(MITTE),
        knopf(MITTE, true),
        knopf(MITTE, false),
    ]);
    assert_eq!(t.b().lage, Lage::Ganz);
}
