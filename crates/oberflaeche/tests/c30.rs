//! Horizont auf dem Foto zeichnen und von allein richten.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod grafik;
mod programm;

use egui::{
    Color32, ColorImage, CursorIcon, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect,
    TouchDeviceId, TouchId, TouchPhase, Vec2, accesskit, pos2, vec2,
};
use egui_kittest::Harness;
use image::GrayImage;
use kern::{
    anwenden::anwenden,
    auswahl::{Bearbeitung, Entscheidung, Lage},
    befehl::{Auftrag, Befehl, Hinweis, Meldung},
    einstellungen::Uebergaenge,
    zustand::{Werkzeug, Zustand},
};
use oberflaeche::{
    ansicht::aussuchen::karte,
    bilder::{Bilder, Fassung},
    kennung::{Merkmal, aufgezeichnet},
    rahmen::Fenster,
};
use programm::{GROESSE, MITTE, Programm, beispiel, taste};

/// Das kleinste Fenster ohne Titelleiste
const KLEIN: Rect = Rect {
    min: Pos2::ZERO,
    max: pos2(980.0, 588.0),
};

// ---------- Hilfen ----------

/// Das Fenster, während der Horizont gezeichnet wird. Es merkt sich auch, was unten gemeldet wird.
struct Probe {
    p: Programm,
    fenster: Rect,
    hinweise: Vec<Hinweis>,
    auftraege: Vec<Auftrag>,
    baum: Vec<accesskit::Node>,
    zeiger: CursorIcon,
}

fn zeichnend() -> Probe {
    zeichnend_in(GROESSE)
}

fn zeichnend_in(fenster: Rect) -> Probe {
    let mut p = Programm::neu("aussuchen");
    p.z.einstellungen.aussehen.uebergaenge = Uebergaenge::Aus;
    p.ctx.enable_accesskit();
    let mut t = Probe {
        p,
        fenster,
        hinweise: Vec::new(),
        auftraege: Vec::new(),
        baum: Vec::new(),
        zeiger: CursorIcon::Default,
    };
    t.taste(Key::X);
    assert!(t.p.z.horizont && t.p.z.werkzeug == Some(Werkzeug::Zuschnitt));
    t
}

fn knopf(pos: Pos2, button: PointerButton, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

fn finger(nummer: u64, phase: TouchPhase, pos: Pos2) -> Event {
    Event::Touch {
        device_id: TouchDeviceId(1),
        id: TouchId(nummer),
        phase,
        pos,
        force: None,
    }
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
        self.zeiger = aus.platform_output.cursor_icon;
        let baum = aus.platform_output.accesskit_update.unwrap();
        self.baum = baum.nodes.into_iter().map(|(_, k)| k).collect();
        for befehl in befehle {
            self.tun(befehl);
        }
    }

    fn tun(&mut self, befehl: Befehl) {
        let zeit = self.p.z.jetzt;
        for auftrag in anwenden(&mut self.p.z, befehl, zeit) {
            if let Auftrag::Hinweis(hinweis) = &auftrag {
                self.p.fenster.melden(vec![hinweis.clone()]);
                self.hinweise.push(hinweis.clone());
            }
            self.auftraege.push(auftrag);
        }
    }

    fn ruhen(&mut self) {
        for _ in 0..40 {
            self.bild(vec![]);
        }
    }

    fn taste(&mut self, key: Key) {
        self.mit(key, Modifiers::NONE);
    }

    fn mit(&mut self, key: Key, modifiers: Modifiers) {
        self.bild(taste(key, modifiers));
        self.ruhen();
    }

    fn knoten(&self, teil: &str) -> Option<&accesskit::Node> {
        self.baum.iter().find(|k| k.author_id() == Some(teil))
    }

    fn klick(&mut self, teil: &str) {
        let b = self.knoten(teil).unwrap().bounds().unwrap();
        let ort = pos2((b.x0 + b.x1) as f32 / 2.0, (b.y0 + b.y1) as f32 / 2.0);
        self.bild(vec![Event::PointerMoved(ort)]);
        self.bild(vec![knopf(ort, PointerButton::Primary, true)]);
        self.bild(vec![knopf(ort, PointerButton::Primary, false)]);
        self.ruhen();
    }

    /// Drückt hier und zieht dorthin, ohne loszulassen.
    fn halten(&mut self, von: Pos2, um: Vec2, button: PointerButton) {
        self.bild(vec![Event::PointerMoved(von)]);
        self.bild(vec![knopf(von, button, true)]);
        for i in 1..=4 {
            self.bild(vec![Event::PointerMoved(von + um * (i as f32 / 4.0))]);
        }
    }

    fn los(&mut self, ort: Pos2) {
        self.bild(vec![knopf(ort, PointerButton::Primary, false)]);
        self.ruhen();
    }

    fn ziehen(&mut self, von: Pos2, um: Vec2) {
        self.halten(von, um, PointerButton::Primary);
        self.los(von + um);
    }

    fn b(&self) -> Bearbeitung {
        let z = &self.p.z;
        z.bearbeitung(z.aktiv().unwrap(), z.aktuell().unwrap())
    }

    fn merkmal(&self, teil: &str) -> Option<Merkmal> {
        let alle = aufgezeichnet(&self.p.ctx).into_iter();
        alle.filter(|m| m.teil == teil).last()
    }

    /// Was am Ende der Linie steht. `None`, wenn keine zu sehen ist.
    fn winkel(&self) -> Option<String> {
        let schild = aufgezeichnet(&self.p.ctx).into_iter();
        let mut texte = schild.filter(|m| m.teil == "SPAN").filter_map(|m| m.text);
        texte.find(|t| t.text.ends_with('°')).map(|t| t.text)
    }

    fn schritte(&self) -> usize {
        self.p.auswahl().verlauf.len()
    }
}

/// Eine Linie dieser Länge, die nach rechts um so viele Grad fällt.
fn gefaelle(grad: f32, laenge: f32) -> Vec2 {
    Vec2::angled(grad.to_radians()) * laenge
}

// ---------- Zeichnen ----------

#[test]
fn fuenf_grad_gefaelle_ergibt_minus_fuenf_auch_gedreht() {
    for drehung in 0..4 {
        for lage in [Lage::Quer, Lage::Hochkant, Lage::Ganz] {
            let mut t = zeichnend();
            t.tun(Befehl::LageSetzen(lage));
            t.tun(Befehl::Drehen(drehung));
            t.ruhen();
            t.hinweise.clear();
            let (von, um) = (MITTE - vec2(60.0, 0.0), gefaelle(5.0, 120.0));
            t.halten(von, um, PointerButton::Primary);
            assert_eq!(t.winkel().as_deref(), Some("5,0°"));
            assert_eq!(t.b().begradigen, 0.0, "erst beim Loslassen");
            t.los(von + um);
            assert_eq!(t.b().begradigen, -5.0, "{drehung}, {lage:?}");
            assert_eq!(t.hinweise, [Hinweis::Begradigt(50)]);
            assert!(!t.p.z.horizont && t.winkel().is_none());
        }
    }
}

#[test]
fn richtung_der_linie_ist_egal_und_es_zaehlt_dazu() {
    let mut t = zeichnend();
    t.ziehen(MITTE, -gefaelle(5.0, 100.0));
    assert_eq!(t.b().begradigen, -5.0);
    t.taste(Key::X);
    t.ziehen(MITTE, gefaelle(-3.0, 100.0));
    assert_eq!(t.b().begradigen, -2.0);
}

#[test]
fn steile_linien_richten_senkrecht_aus() {
    for (grad, soll) in [(95.0, -5.0), (85.0, 5.0), (-85.0, -5.0), (-95.0, 5.0)] {
        let mut t = zeichnend();
        t.ziehen(MITTE, gefaelle(grad, 120.0));
        assert_eq!(t.b().begradigen, soll, "{grad}");
    }
}

#[test]
fn unter_24_punkten_passiert_nichts() {
    let mut t = zeichnend();
    let vorher = t.b();
    t.hinweise.clear();
    for um in [Vec2::ZERO, gefaelle(8.0, 12.0), gefaelle(8.0, 23.5)] {
        t.ziehen(MITTE, um);
        assert_eq!(t.b(), vorher);
        assert!(t.p.z.horizont, "es darf gleich noch einmal versucht werden");
        assert!(t.winkel().is_none());
        assert_eq!((t.hinweise.len(), t.schritte()), (0, 0));
    }
    t.ziehen(MITTE, gefaelle(8.0, 24.5));
    assert_eq!((t.b().begradigen, t.schritte()), (-8.0, 1));
}

#[test]
fn abbrechen_aendert_nichts() {
    type Abbruch = fn(&mut Probe, Pos2);
    let faelle: [(&str, Abbruch); 4] = [
        ("Esc", |t, _| t.taste(Key::Escape)),
        ("X", |t, _| t.taste(Key::X)),
        ("Vorher", |t, _| t.taste(Key::O)),
        ("zweiter Finger", |t, ort| {
            t.bild(vec![finger(1, TouchPhase::Start, ort)]);
            t.bild(vec![finger(2, TouchPhase::Start, ort + vec2(80.0, 0.0))]);
            t.bild(vec![finger(2, TouchPhase::End, ort + vec2(80.0, 0.0))]);
            t.bild(vec![finger(1, TouchPhase::End, ort)]);
        }),
    ];
    for (name, abbrechen) in faelle {
        let mut t = zeichnend();
        let (vorher, um) = (t.b(), gefaelle(5.0, 120.0));
        t.halten(MITTE, um, PointerButton::Primary);
        assert!(t.winkel().is_some(), "{name}");
        abbrechen(&mut t, MITTE + um);
        // Auch weiterziehen und loslassen bewirkt nichts mehr, das Foto wandert nicht mit
        t.bild(vec![Event::PointerMoved(MITTE - um)]);
        t.los(MITTE - um);
        assert_eq!(t.b(), vorher, "{name}");
        assert!(t.winkel().is_none(), "{name}");
        assert_eq!(t.p.z.werkzeug, Some(Werkzeug::Zuschnitt), "{name}");
    }
}

#[test]
fn ein_anderes_foto_bekommt_die_linie_nicht() {
    let mut t = zeichnend();
    let um = gefaelle(5.0, 120.0);
    t.halten(MITTE, um, PointerButton::Primary);
    let erstes = t.p.aktuell();
    t.taste(Key::ArrowRight);
    assert_ne!(t.p.aktuell(), erstes);
    assert!(t.winkel().is_none());
    t.los(MITTE + um);
    let a = t.p.auswahl();
    for foto in [erstes, t.p.aktuell()] {
        assert_eq!(t.p.z.bearbeitung(a, &foto).begradigen, 0.0);
    }
}

#[test]
fn nur_die_linke_taste_und_nur_auf_dem_foto() {
    let mut t = zeichnend();
    let vorher = t.b();
    t.halten(MITTE, gefaelle(5.0, 120.0), PointerButton::Secondary);
    assert!(t.winkel().is_none());
    t.bild(vec![knopf(MITTE, PointerButton::Secondary, false)]);
    let foto = karte::lage(&t.p.ctx).unwrap().foto;
    let daneben = foto.left_center() - vec2(20.0, 0.0);
    t.ziehen(daneben, gefaelle(5.0, 120.0));
    assert_eq!(t.b(), vorher);
    // Eine Griffecke ändert dabei nicht den Zoom, dort beginnt genauso eine Linie
    let ecke = karte::lage(&t.p.ctx).unwrap().ausschnitt.left_top() + vec2(5.0, 5.0);
    t.ziehen(ecke, gefaelle(5.0, 120.0));
    assert_eq!((t.b().begradigen, t.b().zoom), (-5.0, 1.0));
}

#[test]
fn mauszeiger_und_name_fuer_vorleseprogramme() {
    let mut t = zeichnend();
    t.bild(vec![Event::PointerMoved(MITTE)]);
    t.bild(vec![]);
    assert_eq!(t.zeiger, CursorIcon::Crosshair);
    let name = t.knoten("horizontlinie").unwrap().label().unwrap();
    assert!(name.contains("„Begradigen“"), "{name}");
    t.taste(Key::X);
    assert!(t.knoten("horizontlinie").is_none());
}

#[test]
fn die_linie_blendet_aus() {
    let mut t = zeichnend();
    t.p.z.einstellungen.aussehen.uebergaenge = Uebergaenge::Lebhaft;
    t.ruhen();
    let um = gefaelle(5.0, 120.0);
    t.halten(MITTE, um, PointerButton::Primary);
    t.bild(vec![knopf(MITTE + um, PointerButton::Primary, false)]);
    for _ in 0..10 {
        t.bild(vec![]);
    }
    assert!(t.winkel().is_some(), "nach 160 ms noch zu sehen");
    for _ in 0..8 {
        t.bild(vec![]);
    }
    assert!(t.winkel().is_none(), "nach 288 ms weg");
}

#[test]
fn der_winkel_bleibt_im_kleinen_fenster_zu_lesen() {
    let mut t = zeichnend_in(KLEIN);
    let foto = karte::lage(&t.p.ctx).unwrap().foto;
    let leiste = t.merkmal("bar unten dock hoch").unwrap().lage;
    let mitte = foto.center();
    for ziel in [
        pos2(2.0, 2.0),
        pos2(978.0, 2.0),
        pos2(978.0, 300.0),
        pos2(490.0, 580.0),
    ] {
        t.halten(mitte, ziel - mitte, PointerButton::Primary);
        let schild = t.merkmal("SPAN").unwrap().lage;
        assert!(KLEIN.contains_rect(schild), "{ziel}: {schild}");
        assert!(!schild.intersects(leiste), "{ziel}: {schild}");
        t.bild(taste(Key::Escape, Modifiers::NONE));
        t.los(ziel);
        t.taste(Key::X);
    }
}

// ---------- Von allein ----------

#[test]
fn von_allein_mit_umschalt_x_und_mit_dem_knopf() {
    let mut t = zeichnend();
    t.taste(Key::Escape);
    let foto = t.p.aktuell();
    let suchen = Auftrag::HorizontSuchen(foto.clone());
    t.auftraege.clear();
    t.mit(Key::X, Modifiers::SHIFT);
    assert!(t.auftraege.contains(&suchen) && !t.p.z.horizont);
    t.auftraege.clear();
    t.klick("autoh");
    assert!(t.auftraege.contains(&suchen));

    t.hinweise.clear();
    let gefunden = |grad| {
        let foto = foto.clone();
        Befehl::Gemeldet(Meldung::HorizontGefunden { foto, grad })
    };
    t.tun(gefunden(Some(-2.25)));
    assert!((t.b().begradigen + 2.25).abs() < 0.06);
    t.tun(gefunden(None));
    assert_eq!(t.hinweise, [Hinweis::Begradigt(23), Hinweis::KeinHorizont]);
}

// ---------- Rückgängig ----------

#[test]
fn beides_mit_dem_knopf_in_der_meldung_und_mit_der_ruecktaste() {
    for taste in [false, true] {
        for gezeichnet in [true, false] {
            let mut t = zeichnend();
            if gezeichnet {
                t.ziehen(MITTE, gefaelle(5.0, 120.0));
            } else {
                let foto = t.p.aktuell();
                let grad = Some(-5.0);
                t.tun(Befehl::Gemeldet(Meldung::HorizontGefunden { foto, grad }));
                t.ruhen();
            }
            assert_eq!((t.b().begradigen, t.schritte()), (-5.0, 1));
            if taste {
                t.taste(Key::Backspace);
            } else {
                t.klick("meldung:undo");
            }
            assert_eq!((t.b().begradigen, t.schritte()), (0.0, 0));
            assert_eq!(t.p.z.werkzeug, Some(Werkzeug::Zuschnitt));
        }
    }
}

/// Ein neuer Schritt im Verlauf ist noch keine Entscheidung.
#[test]
fn ein_behaltenes_foto_fliegt_beim_richten_nicht_weg() {
    let mut t = zeichnend();
    let foto = t.p.aktuell();
    t.tun(Befehl::Entscheiden(Entscheidung::Ja));
    t.tun(Befehl::FotoZeigen(foto.clone()));
    t.p.z.einstellungen.aussehen.uebergaenge = Uebergaenge::Lebhaft;
    for _ in 0..3 {
        t.ruhen();
    }
    t.tun(Befehl::HorizontZeichnen(true));
    t.bild(vec![]);
    let um = gefaelle(5.0, 120.0);
    t.halten(MITTE, um, PointerButton::Primary);
    t.bild(vec![knopf(MITTE + um, PointerButton::Primary, false)]);
    for zurueck in [false, true] {
        if zurueck {
            t.tun(Befehl::Rueckgaengig);
        }
        for _ in 0..10 {
            t.bild(vec![]);
            assert!(karte::gewischt(&t.p.ctx) == 0.0 && t.merkmal("karte auf").is_some());
        }
    }
    assert_eq!((t.p.aktuell(), t.b().begradigen), (foto, 0.0));
}

// ---------- Im Bild ----------

type App = (Fenster, Zustand, Bilder);

/// Eine Kante, die um so viele Grad fällt: oben hell, unten dunkel.
fn schraege_kante(grad: f32) -> ColorImage {
    let (b, h) = (900, 600);
    let punkte = (0..b * h).map(|i| {
        let ort = vec2((i % b) as f32 - 450.0, (i / b) as f32 - 300.0);
        Color32::from_gray(if ort.y > ort.x * grad.to_radians().tan() {
            20
        } else {
            235
        })
    });
    ColorImage::new([b, h], punkte.collect())
}

/// Wo das Bild auf dem Weg von `von` aus dunkel wird oder hell.
fn wechsel(bild: &GrayImage, von: Pos2, richtung: Vec2) -> Pos2 {
    let hell = |i: u32| {
        let ort = von + richtung * i as f32;
        bild.get_pixel(ort.x as u32, ort.y as u32).0[0] > 128
    };
    let i = (1..240).find(|i| hell(*i) != hell(0)).unwrap();
    von + richtung * i as f32
}

/// Zeichnet die Kante auf dem Foto nach. Danach liegt sie wirklich gerade.
#[test]
fn eine_schiefe_kante_liegt_danach_gerade() {
    for (drehung, grad) in [(0, 7.0), (1, 7.0), (2, -4.0)] {
        let mut z = beispiel::ausgang("zuschnitt-quer").unwrap().zustand;
        z.einstellungen.aussehen.uebergaenge = Uebergaenge::Aus;
        for befehl in [Befehl::Drehen(drehung), Befehl::HorizontZeichnen(true)] {
            let zeit = z.jetzt;
            drop(anwenden(&mut z, befehl, zeit));
        }
        let mut fenster = Harness::builder()
            .with_size(GROESSE.size())
            .with_context_setup(|ctx| oberflaeche::einrichten(ctx, Default::default()))
            .renderer(grafik::rechner())
            .build_ui_state(
                move |ui, (fenster, z, bilder): &mut App| {
                    let foto = z.aktuell().unwrap().clone();
                    for art in [Fassung::Original, Fassung::Bearbeitet] {
                        if !bilder.da(&foto, art) {
                            bilder.setzen(ui.ctx(), &foto, art, schraege_kante(grad));
                        }
                    }
                    for befehl in fenster.zeichnen(ui, z, bilder) {
                        let zeit = z.jetzt;
                        drop(anwenden(z, befehl, zeit));
                    }
                },
                (Fenster::neu(false), z, Bilder::default()),
            );
        fenster.run();
        // Bei Vierteldrehungen steht die Kante aufrecht
        let quer = drehung % 2 == 0;
        let (entlang, dahin) = if quer {
            (vec2(1.0, 0.0), vec2(0.0, 1.0))
        } else {
            (vec2(0.0, 1.0), vec2(1.0, 0.0))
        };
        let kante = |fenster: &mut Harness<'_, App>| {
            let bild = image::DynamicImage::ImageRgba8(fenster.render().unwrap()).into_luma8();
            let mitte = karte::lage(&fenster.ctx).unwrap().ausschnitt.center();
            // Neben den Hilfslinien, die das Foto kaum heller machen
            [-60.0, 60.0].map(|i| wechsel(&bild, mitte + entlang * i - dahin * 60.0, dahin))
        };
        let schief = |[a, b]: [Pos2; 2]| ((b - a) * dahin).length();
        let vorher = kante(&mut fenster);
        assert!(schief(vorher) > 7.0, "{drehung}: {vorher:?}");
        let [von, bis] = vorher;
        fenster.hover_at(von);
        fenster.run();
        fenster.event(knopf(von, PointerButton::Primary, true));
        fenster.run();
        fenster.hover_at(bis);
        fenster.run();
        fenster.event(knopf(bis, PointerButton::Primary, false));
        fenster.remove_cursor();
        fenster.run();
        assert!(!fenster.state().1.horizont, "{drehung}");
        let danach = kante(&mut fenster);
        assert!(schief(danach) <= 1.0, "{drehung}: {danach:?}");
    }
}
