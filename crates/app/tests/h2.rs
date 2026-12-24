//! Haltepunkt H2: das ganze Programm vom ersten Start bis zu den fertigen Bildern, mit den
//! Vorgaben eines neuen PCs. Nur die beiden Dialoge von Windows beantwortet der Test selbst.
//!
//! `H2_BILDER=<Ordner>` legt von jedem Schritt Bilder ab, hell und dunkel, groß und klein.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen
#![allow(clippy::disallowed_methods)] // schreibt nur in einen Ordner, der danach verschwindet

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use ablage::{orte::Orte, stand::Ablage};
use bild::schreiben::{Packen, packen};
use eframe::egui::{
    Context, Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2,
    TouchPhase, Ui, Vec2, pos2, vec2,
};
use egui_kittest::{Harness, kittest::NodeT};
use foto_sortierer_app::{
    arbeiter::{Arbeiter, werkstatt::Echt},
    auftraege::{foto::Anzeige, gleiches::Gleiches},
    vorerst,
};
use image::{Rgb, RgbImage};
use kern::{
    auswahl::Auswahl,
    befehl::{Auftrag, Befehl, Hinweis},
    einstellungen::{Einstellungen, Thema},
    zustand::{Ansicht, Zeit, Zustand},
};
use oberflaeche::{bilder::Bilder, kennung, rahmen::Fenster};

const GROSS: Vec2 = vec2(1280.0, 788.0);
const KLEIN: Vec2 = vec2(980.0, 588.0);

/// Etwas, das wie ein Foto aussieht: Himmel, Hügel, Sonne und ein wenig Rauschen.
fn motiv(breite: u32, hoehe: u32, nr: u32, weiter: f32) -> RgbImage {
    let (b, h) = (breite as f32, hoehe as f32);
    let ton = |k: u32| ((nr * 67 + k * 101) % 160) as f32;
    let sonne = (b * (0.2 + 0.13 * (nr % 5) as f32) + weiter, h * 0.28);
    RgbImage::from_fn(breite, hoehe, |x, y| {
        let (fx, fy) = (x as f32, y as f32);
        let rauschen = ((x.wrapping_mul(73) ^ y.wrapping_mul(151)) % 17) as f32 - 8.0;
        let huegel = h * (0.62 + 0.09 * ((fx - weiter) / b * (5.0 + (nr % 4) as f32)).sin());
        let farbe = if fy > huegel {
            [
                40.0 + ton(1) * 0.5,
                90.0 + ton(2) * 0.6,
                50.0 + ton(3) * 0.3,
            ]
        } else if (fx - sonne.0).hypot(fy - sonne.1) < h * 0.09 {
            [250.0, 225.0, 140.0]
        } else {
            let t = fy / h;
            [
                70.0 + ton(4) + 60.0 * t,
                130.0 + ton(5) * 0.4 + 50.0 * t,
                230.0 - 60.0 * t,
            ]
        };
        Rgb(farbe.map(|f| (f + rauschen).clamp(0.0, 255.0) as u8))
    })
}

fn foto(ordner: &Path, name: &str, (b, h): (u32, u32), nr: u32, weiter: f32, tag: Option<u32>) {
    fs::create_dir_all(ordner).unwrap();
    let bild = motiv(b, h, nr, weiter);
    let Some(tag) = tag else {
        // Ohne EXIF ist die Aufnahmezeit unbekannt.
        return bild.save(ordner.join(name)).unwrap();
    };
    let wie = Packen {
        qualitaet: 88,
        hoechstens: None,
        aufnahme: chrono::NaiveDate::from_ymd_opt(2025, 5 + tag / 28, 1 + tag % 28)
            .and_then(|t| t.and_hms_opt(12, 0, 0))
            .unwrap(),
    };
    fs::write(ordner.join(name), packen(&bild, &wie).unwrap().daten).unwrap();
}

/// Dateien eines Ordners samt Unterordnern, ohne die eigenen des Programms.
fn dateien(ordner: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut alle = BTreeMap::new();
    let mut offen = vec![ordner.to_owned()];
    while let Some(ort) = offen.pop() {
        for eintrag in fs::read_dir(ort).into_iter().flatten() {
            let pfad = eintrag.unwrap().path();
            if pfad.is_dir() {
                offen.push(pfad);
                continue;
            }
            let innen = pfad.strip_prefix(ordner).unwrap().to_string_lossy();
            if !innen.starts_with('.') {
                alle.insert(innen.replace('\\', "/"), fs::read(&pfad).unwrap());
            }
        }
    }
    alle
}

fn zeit(beginn: Instant) -> Zeit {
    Zeit {
        ms: beginn.elapsed().as_millis() as u64,
        uhr: chrono::Local::now().naive_local(),
    }
}

/// Das Programm wie in `app::programm`, nur ohne Fenster von Windows und ohne Dialoge.
struct Programm {
    fenster: Fenster,
    bilder: Bilder,
    anzeige: Anzeige,
    gleiches: Gleiches,
    z: Zustand,
    arbeiter: Arbeiter,
    beginn: Instant,
    /// Antworten auf die beiden Dialoge
    fotos: Vec<PathBuf>,
    ziel: PathBuf,
    befehle: Vec<Befehl>,
    hinweise: Vec<Hinweis>,
    /// Ordner, die im Explorer aufgingen
    geoeffnet: Vec<String>,
}

impl Programm {
    fn neu(ctx: &Context, wurzel: &Path, fotos: Vec<PathBuf>) -> Self {
        oberflaeche::einrichten(ctx, Default::default());
        kennung::aufzeichnen(ctx);
        let orte = Orte::in_ordner(wurzel.join("Programm"));
        let (ablage, geladen) = Ablage::laden(orte.clone());
        if geladen.auswahlen.is_empty() {
            assert_eq!(geladen.einstellungen, Einstellungen::default(), "wie neu");
        }
        let beginn = Instant::now();
        let wecken = ctx.clone();
        let z = Zustand::neu(geladen.einstellungen, geladen.auswahlen, zeit(beginn));
        let arbeiter =
            Arbeiter::starten(&orte, ablage, Echt, move || wecken.request_repaint()).unwrap();
        arbeiter.start_ordner_lesen(&z);
        Self {
            fenster: Fenster::neu(true),
            bilder: Bilder::default(),
            anzeige: Anzeige::starten(ctx.clone()).unwrap(),
            gleiches: Gleiches::default(),
            z,
            arbeiter,
            beginn,
            fotos,
            ziel: wurzel.join("Bilderrahmen"),
            befehle: vec![],
            hinweise: vec![],
            geoeffnet: vec![],
        }
    }

    fn befehl(&mut self, befehl: Befehl) {
        self.befehle.push(befehl.clone());
        let auftraege = self.arbeiter.befehl(&mut self.z, befehl, zeit(self.beginn));
        self.erledigen(auftraege);
    }

    fn erledigen(&mut self, auftraege: Vec<Auftrag>) {
        let mut hinweise = vec![];
        for auftrag in auftraege {
            match auftrag {
                Auftrag::OrdnerSuchen => {
                    self.befehl(Befehl::OrdnerHinzufuegen(self.fotos.clone()));
                }
                Auftrag::ZielordnerSuchen => {
                    let ziel = self.ziel.to_string_lossy().into_owned();
                    self.befehl(Befehl::ZielordnerSetzen(ziel));
                }
                Auftrag::Hinweis(hinweis) => hinweise.push(hinweis),
                Auftrag::OrdnerOeffnen(ort) => self.geoeffnet.push(ort),
                _ => {}
            }
        }
        self.hinweise.extend(hinweise.iter().cloned());
        self.fenster.melden(hinweise);
    }

    fn ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let auftraege = self.arbeiter.verarbeiten(&mut self.z, zeit(self.beginn));
        self.erledigen(auftraege);
        self.anzeige
            .vorbereiten(&ctx, &self.z, &self.arbeiter, &mut self.bilder);
        let suchen = |foto: &_| self.arbeiter.schon_behalten(&self.z, foto);
        self.gleiches
            .vorbereiten(&ctx, &self.z, &mut self.bilder, suchen);
        let befehle = self.fenster.zeichnen(ui, &self.z, &self.bilder);
        let (befehle, hinweise) = vorerst::gebaut(&self.z, befehle);
        self.hinweise.extend(hinweise.iter().cloned());
        self.fenster.melden(hinweise);
        for befehl in befehle {
            self.befehl(befehl);
        }
        self.anzeige
            .nachliefern(&ctx, &self.z, &mut self.arbeiter, &mut self.bilder);
    }
}

struct Test {
    h: Harness<'static, Option<Programm>>,
    ordner: tempfile::TempDir,
    bilder: usize,
    name: &'static str,
}

impl Test {
    /// Zwei Ordner: verschiedene Formate, eine Serie, ein kleines Foto, eins ohne Datum, eine Kopie.
    fn neu(name: &'static str, groesse: Vec2) -> Self {
        let ordner = tempfile::tempdir().unwrap();
        let (meer, berge) = (
            ordner.path().join("Fotos/Sommer am Meer"),
            ordner.path().join("Fotos/Berge"),
        );
        foto(&meer, "IMG_01.jpg", (2400, 1600), 1, 0.0, Some(1));
        foto(&meer, "IMG_02.jpg", (1600, 2400), 2, 0.0, Some(2));
        foto(&meer, "IMG_03.jpg", (2400, 1600), 8, 0.0, Some(5));
        foto(&meer, "IMG_04.jpg", (2400, 1600), 8, 12.0, Some(5));
        foto(&meer, "IMG_05.jpg", (2400, 1600), 8, 24.0, Some(5));
        foto(&meer, "IMG_06.jpg", (640, 480), 5, 0.0, Some(30));
        foto(&berge, "IMG_11.jpg", (4000, 1500), 11, 0.0, Some(60));
        foto(&berge, "IMG_12.jpg", (2400, 1800), 13, 0.0, None);
        fs::copy(meer.join("IMG_01.jpg"), berge.join("Kopie.jpg")).unwrap();
        let (wurzel, fotos) = (ordner.path().to_owned(), vec![meer, berge]);
        let mut t = Self {
            h: Harness::builder()
                .with_size(groesse)
                .with_step_dt(1.0 / 60.0)
                .build_ui_state(
                    move |ui: &mut Ui, p: &mut Option<Programm>| {
                        p.get_or_insert_with(|| Programm::neu(ui.ctx(), &wurzel, fotos.clone()))
                            .ui(ui);
                    },
                    None,
                ),
            ordner,
            bilder: 0,
            name,
        };
        t.ruhen();
        t
    }

    /// Beendet das Programm und öffnet es wieder. Dazwischen geschieht `dabei`.
    fn neu_starten_mit(&mut self, dabei: impl FnOnce()) {
        let mut alt = self.h.state_mut().take().unwrap();
        let beginn = alt.beginn;
        alt.arbeiter
            .beenden(&mut alt.z, || zeit(beginn), Duration::from_secs(20));
        dabei();
        self.ruhen();
    }

    /// Klick auf die Karte der Startseite, in der diese Zeile steht
    fn weitermachen(&mut self, zeile: &str) {
        let ort = self.ort(zeile).unwrap();
        self.klick_auf(ort - vec2(0.0, 120.0));
        self.ruhen();
        assert_eq!(self.z().ansicht, Ansicht::Aussuchen);
    }

    fn p(&self) -> &Programm {
        self.h.state().as_ref().unwrap()
    }

    fn z(&self) -> &Zustand {
        &self.p().z
    }

    fn a(&self) -> &Auswahl {
        self.z().aktiv().unwrap()
    }

    fn ziel(&self) -> BTreeMap<String, Vec<u8>> {
        dateien(&self.p().ziel)
    }

    fn ja(&self) -> usize {
        self.z().zahlen(self.a()).ja
    }

    fn aktuell(&self) -> &str {
        let z = self.z();
        z.aktuell()
            .and_then(|id| z.foto(id))
            .map_or("", |f| &f.name)
    }

    /// Eine Sekunde lang geschieht nichts.
    fn ruhen(&mut self) {
        for _ in 0..60 {
            self.h.step();
        }
    }

    #[track_caller]
    fn bis(&mut self, was: &str, fertig: impl Fn(&Self) -> bool) {
        let beginn = Instant::now();
        while !fertig(self) {
            assert!(
                beginn.elapsed() < Duration::from_secs(40),
                "{was}: {:?}",
                self.texte()
            );
            std::thread::sleep(Duration::from_millis(5));
            self.h.step();
        }
    }

    fn texte(&self) -> Vec<String> {
        let teile = kennung::aufgezeichnet(&self.h.ctx).into_iter();
        teile.filter_map(|m| Some(m.text?.text)).collect()
    }

    fn sichtbar(&self, text: &str) -> bool {
        self.texte().iter().any(|t| t == text)
    }

    fn ort(&self, teil: &str) -> Option<Pos2> {
        let teile = kennung::aufgezeichnet(&self.h.ctx);
        let hier = |m: &&kennung::Merkmal| {
            m.teil == teil || m.text.as_ref().is_some_and(|t| t.text == teil)
        };
        teile.iter().find(hier).map(|m| m.lage.center())
    }

    fn knopf(&mut self, pos: Pos2, button: PointerButton, pressed: bool) {
        self.h.event(Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        });
        self.h.step();
    }

    fn klick_auf(&mut self, pos: Pos2) {
        self.h.event(Event::PointerMoved(pos));
        self.h.step();
        self.knopf(pos, PointerButton::Primary, true);
        self.knopf(pos, PointerButton::Primary, false);
    }

    #[track_caller]
    fn klick(&mut self, teil: &str) {
        let Some(pos) = self.ort(teil) else {
            panic!("{teil} fehlt: {:?}", self.texte());
        };
        self.klick_auf(pos);
        self.ruhen();
    }

    fn taste_mit(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            self.h.event(Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            });
            self.h.step();
        }
        self.ruhen();
    }

    fn taste(&mut self, key: Key) {
        self.taste_mit(key, Modifiers::NONE);
    }

    fn gewaehlt(&self) -> Option<String> {
        let mut alle = self.h.root().children_recursive();
        let hier = alle.find(|k| k.accesskit_node().is_focused())?;
        hier.accesskit_node().author_id().map(str::to_owned)
    }

    /// Mit Tab bis zu diesem Teil und Enter
    #[track_caller]
    fn tab(&mut self, teil: &str) {
        let mut weg = vec![];
        for _ in 0..90 {
            self.h.key_press(Key::Tab);
            self.h.step();
            self.h.step();
            let hier = self.gewaehlt();
            if hier.as_deref() == Some(teil) {
                return self.taste(Key::Enter);
            }
            weg.push(hier.unwrap_or_default());
        }
        panic!("{teil} ist mit Tab nicht zu erreichen: {weg:?}");
    }

    fn rad(&mut self, ort: Pos2, delta: Vec2, modifiers: Modifiers) {
        self.h.event(Event::PointerMoved(ort));
        self.h.step();
        self.h.event(Event::MouseWheel {
            unit: MouseWheelUnit::Line,
            delta,
            phase: TouchPhase::Move,
            modifiers,
            source: MouseWheelSource::Unknown,
        });
        self.h.step();
    }

    fn ziehen(&mut self, von: Pos2, um: Vec2) {
        self.h.event(Event::PointerMoved(von));
        self.h.step();
        self.knopf(von, PointerButton::Primary, true);
        for i in 1..=12 {
            self.h
                .event(Event::PointerMoved(von + um * (i as f32 / 12.0)));
            self.h.step();
        }
    }

    fn hinweise_leeren(&mut self) {
        self.h.state_mut().as_mut().unwrap().hinweise.clear();
    }

    /// Legt das Fenster genau so ab, wie es in diesem Augenblick aussieht.
    fn schuss_jetzt(&mut self, was: &str) {
        self.bilder += 1;
        if let Some(ordner) = std::env::var_os("H2_BILDER").map(PathBuf::from) {
            fs::create_dir_all(&ordner).unwrap();
            let datei = format!("{}-{:02}-{was}.png", self.name, self.bilder);
            self.h.render().unwrap().save(ordner.join(datei)).unwrap();
        }
    }

    /// Legt das Fenster als Bild ab, wenn danach gefragt ist.
    fn schuss(&mut self, was: &str) {
        self.bilder += 1;
        let Some(ordner) = std::env::var_os("H2_BILDER").map(PathBuf::from) else {
            return;
        };
        fs::create_dir_all(&ordner).unwrap();
        let vorher = self.h.ctx.content_rect().size();
        for (art, thema) in [("hell", Thema::Hell), ("dunkel", Thema::Dunkel)] {
            self.h
                .state_mut()
                .as_mut()
                .unwrap()
                .z
                .einstellungen
                .aussehen
                .thema = thema;
            for (name, groesse) in [("gross", GROSS), ("klein", KLEIN)] {
                self.h.set_size(groesse);
                self.ruhen();
                let datei = format!("{}-{:02}-{was}-{name}-{art}.png", self.name, self.bilder);
                self.h.render().unwrap().save(ordner.join(datei)).unwrap();
            }
        }
        self.h.set_size(vorher);
        self.h
            .state_mut()
            .as_mut()
            .unwrap()
            .z
            .einstellungen
            .aussehen
            .thema = Thema::Hell;
        self.ruhen();
    }

    fn gelesen(&mut self) {
        self.bis("Fotos gelesen", |t| {
            let fotos = t.z().fotos(t.a());
            fotos.len() == 9 && fotos.iter().all(|f| f.breite > 0)
        });
        self.ruhen();
    }

    #[track_caller]
    fn geladen(&mut self) {
        self.bis("Foto da", |t| {
            let z = t.z();
            z.aktuell()
                .is_some_and(|f| t.p().arbeiter.foto(f).is_some())
        });
        self.ruhen();
    }
}

const FOTO: Pos2 = pos2(640.0, 330.0);

impl Test {
    /// Bis zum ersten Foto, nur mit der Maus.
    fn mit_maus_starten(&mut self) {
        self.schuss("start");
        self.klick("neu");
        self.schuss("ordner-leer");
        self.klick("pop:dazu");
        self.gelesen();
        self.schuss("ordner-da");
        // Ohne Zielordner führt der Knopf dorthin, wo er zu wählen ist.
        self.klick("los");
        assert_eq!(self.z().ansicht, Ansicht::Ordner);
        self.schuss("ziel-fehlt");
        self.klick("zort");
        self.schuss("ablage");
        for (reiter, name) in [("gtab:bild", "rahmen"), ("gtab:quali", "qualitaet")] {
            self.klick(reiter);
            self.schuss(name);
        }
        self.klick("los");
        assert_eq!(self.z().ansicht, Ansicht::Aussuchen);
        self.geladen();
        self.schuss("aussuchen");
    }

    /// Entscheidungen, Bearbeitung und Text. Wo ein fertiges Bild liegt, ändert sich nebenbei.
    fn stand(&self) -> Auswahl {
        let mut a = self.a().clone();
        (a.geaendert, a.dauer_ms) = (Default::default(), 0);
        a.fotos.values_mut().for_each(|f| f.datei = None);
        a
    }

    fn originale(&self) -> BTreeMap<String, Vec<u8>> {
        dateien(&self.ordner.path().join("Fotos"))
    }

    fn vorerst(&self, was: &'static str) -> bool {
        self.p().hinweise.last() == Some(&Hinweis::NochNichtGebaut(was))
    }

    /// Zähler, Ordnerliste, Leiste und Abschluss rechnen alle mit denselben Fotos.
    #[track_caller]
    fn zahlen_stimmen(&mut self) {
        let (z, a) = (self.z(), self.a());
        let zahlen = z.zahlen(a);
        let ja = zahlen.ja.to_string();
        let je_ordner: Vec<_> = a
            .ordner
            .iter()
            .map(|o| {
                let fotos = &z.bestand[&o.pfad];
                let fertig = fotos.iter().filter(|f| a.entscheidung(&f.id).is_some());
                format!("{} von {} entschieden", fertig.count(), fotos.len())
            })
            .collect();
        assert!(self.sichtbar(&ja), "Zähler: {ja} in {:?}", self.texte());
        self.klick("pop:ordner");
        for zeile in je_ordner {
            let texte = self.texte();
            assert!(
                texte.iter().any(|t| t.ends_with(&zeile)),
                "{zeile}: {texte:?}"
            );
        }
        self.taste(Key::Escape);
        assert!(!self.sichtbar("Grundeinstellung ändern"));
    }
}

/// Ohne Vorwissen vom ersten Start bis in den Ordner mit den fertigen Bildern.
#[test]
fn mit_der_maus_vom_ersten_start_bis_zu_den_fertigen_bildern() {
    let mut t = Test::neu("maus", GROSS);
    let originale = t.originale();
    t.mit_maus_starten();

    // Wischen nach rechts ist ein Ja, auch beim allerersten Start.
    t.ziehen(FOTO, vec2(260.0, 0.0));
    t.schuss("wischen-ja");
    t.knopf(FOTO + vec2(260.0, 0.0), PointerButton::Primary, false);
    assert_eq!((t.ja(), t.aktuell()), (1, "IMG_02"));
    for _ in 0..12 {
        t.h.step();
    }
    t.schuss_jetzt("flug");
    t.ruhen();
    t.zahlen_stimmen();
    t.geladen();
    t.ziehen(FOTO, vec2(-260.0, 0.0));
    t.schuss("wischen-nein");
    t.knopf(FOTO - vec2(260.0, 0.0), PointerButton::Primary, false);
    t.ruhen();
    assert_eq!((t.ja(), t.aktuell()), (1, "IMG_03"));
    t.geladen();
    t.schuss("serie");

    while t.z().aktuell().is_some() {
        t.geladen();
        t.schuss(&format!("foto-{}", t.aktuell().to_owned()));
        t.klick("ja");
    }
    assert!(t.sichtbar("Alles entschieden"), "{:?}", t.texte());
    assert!(t.sichtbar("8 Ja, 1 Nein. Deine Originale sind unverändert."));
    t.schuss("fertig");
    t.klick("undo");
    assert_eq!((t.ja(), t.aktuell()), (7, "IMG_12"));
    t.geladen();
    t.klick("ja");
    t.zahlen_stimmen();

    t.bis("fertige Bilder", |t| t.ziel().len() == 8);
    t.klick("ziel:auf");
    assert_eq!(t.p().geoeffnet, [t.a().ablage.ort.clone()]);
    t.klick("go:ansehen");
    assert_eq!(t.z().ansicht, Ansicht::Ansehen);
    assert!(t.sichtbar("8 fertige Bilder"));
    t.schuss("ansehen");
    t.klick("zielordner");
    assert_eq!(t.p().geoeffnet.len(), 2);
    t.klick("Weiter aussuchen");
    assert_eq!(t.z().ansicht, Ansicht::Aussuchen);
    t.klick("heim");
    t.schuss("start-danach");
    assert!(t.sichtbar("9 von 9 entschieden") && t.sichtbar("8 Bilder"));
    assert_eq!(t.originale(), originale);
}

/// Derselbe Weg im kleinsten Fenster, ohne die Maus einmal anzufassen.
#[test]
fn nur_mit_der_tastatur_bis_zu_den_fertigen_bildern() {
    let mut t = Test::neu("tasten", KLEIN);
    let originale = t.originale();
    t.tab("neu");
    assert_eq!(t.z().ansicht, Ansicht::Ordner);
    t.tab("pop:dazu");
    t.gelesen();
    t.tab("los");
    t.tab("zort");
    t.schuss("ablage");
    t.tab("los");
    assert_eq!(t.z().ansicht, Ansicht::Aussuchen);
    t.geladen();
    t.schuss("aussuchen");
    for i in 0..9 {
        t.geladen();
        t.taste(if i == 1 {
            Key::ArrowLeft
        } else {
            Key::ArrowRight
        });
        assert_eq!(t.a().verlauf.len(), i + 1);
    }
    assert!(t.sichtbar("8 Ja, 1 Nein. Deine Originale sind unverändert."));
    t.schuss("fertig");
    t.taste(Key::Backspace);
    assert_eq!(t.aktuell(), "IMG_12");
    t.geladen();
    t.taste(Key::ArrowRight);
    t.bis("fertige Bilder", |t| t.ziel().len() == 8);
    t.taste(Key::G);
    assert!(t.sichtbar("8 fertige Bilder"));
    t.schuss("ansehen");
    t.tab("zielordner");
    assert_eq!(t.p().geoeffnet, [t.a().ablage.ort.clone()]);
    t.tab("heim");
    assert_eq!(t.z().ansicht, Ansicht::Start);
    assert_eq!(t.originale(), originale);
}

#[test]
fn tasten_und_rad_wirken_nur_wo_man_es_erwartet() {
    let mut t = Test::neu("ort", GROSS);
    t.mit_maus_starten();
    t.klick("ja");
    t.geladen();
    let vorher = t.stand();

    let leiste = t.ort("foto:3").unwrap();
    for i in 0..30 {
        let quer = if i % 2 == 0 { 0.0 } else { -1.0 };
        t.rad(leiste, vec2(quer, -2.0), Modifiers::NONE);
    }
    t.ruhen();
    assert!(t.stand() == vorher, "Rollen über der Leiste entscheidet");

    // Hinter der offenen Ordnerliste bleibt das Foto, wie es ist.
    t.klick("pop:ordner");
    t.schuss("ordnerliste");
    for taste in [
        Key::ArrowRight,
        Key::ArrowLeft,
        Key::Backspace,
        Key::R,
        Key::E,
    ] {
        t.taste(taste);
        assert!(t.stand() == vorher, "{taste:?} wirkt hinter der Liste");
    }
    assert!(t.sichtbar("Grundeinstellung ändern"), "noch offen");
    // Im Textfeld sind Buchstaben Text.
    let ort = t.ort("Ort für „Sommer am Meer“").unwrap();
    t.klick_auf(ort + vec2(0.0, 35.0));
    t.ruhen();
    for text in ["R", "e", "g"] {
        t.h.event(Event::Text(text.into()));
        t.h.step();
    }
    t.taste(Key::ArrowLeft);
    assert_eq!(t.a().ordner[0].ort, "Reg");
    assert_eq!(t.a().verlauf, vorher.verlauf);
    t.schuss("ort-tippen");
    t.taste(Key::Escape);
    t.taste(Key::Escape);
    assert!(!t.sichtbar("Grundeinstellung ändern"));

    // Großes Bild, solange die rechte Taste gedrückt ist
    let vorher = t.stand();
    let bild = t.ort("foto:4").unwrap();
    t.h.event(Event::PointerMoved(bild));
    t.h.step();
    t.knopf(bild, PointerButton::Secondary, true);
    t.ruhen();
    t.schuss_jetzt("grossbild");
    t.taste(Key::ArrowRight);
    t.schuss_jetzt("grossbild-weiter");
    t.knopf(bild, PointerButton::Secondary, false);
    t.ruhen();
    assert!(
        t.stand() == vorher,
        "hinter dem großen Bild wird entschieden"
    );

    t.taste(Key::ArrowRight);
    assert_eq!(t.ja(), 2, "danach entscheidet der Pfeil wieder");
}

/// Knöpfe und Tasten für spätere Pakete sagen Bescheid, statt eine leere Fläche zu öffnen.
#[test]
fn was_noch_fehlt_sagt_bescheid_und_aendert_nichts() {
    let mut t = Test::neu("fehlt", GROSS);
    t.mit_maus_starten();
    for _ in 0..2 {
        t.klick("ja");
        t.geladen();
    }
    t.bis("Serie", |t| t.sichtbar("Vergleichen"));
    t.ruhen();
    let vorher = t.stand();
    for (knopf, taste, was) in [
        ("Zuschnitt", Key::Z, "Zuschnitt"),
        ("Anpassen", Key::L, "Anpassen"),
        ("Text", Key::T, "Text"),
        ("Vergleichen", Key::S, "Vergleichen"),
        ("voll", Key::V, "Vollansicht"),
    ] {
        // Die Meldung liegt kurz über dem Hinweis zur Serie, wie im Prototyp.
        // Solange die Maus darauf steht, bleibt sie.
        t.h.event(Event::PointerMoved(FOTO));
        t.bis("Meldung fort", |t| {
            !t.texte()
                .iter()
                .any(|x| x.ends_with("im fertigen Programm."))
        });
        t.klick(knopf);
        assert!(t.vorerst(was), "{was}: {:?}", t.p().hinweise.last());
        t.schuss(was);
        t.hinweise_leeren();
        t.taste(taste);
        assert!(t.vorerst(was), "{taste:?}");
        t.hinweise_leeren();
        let z = t.z();
        assert!(z.werkzeug.is_none() && z.vergleich.is_none() && !z.vollansicht);
    }
    t.taste(Key::X);
    assert!(t.vorerst("Horizont zeichnen"));
    // Doppelklick und Strg mit Rad gehören zum Zuschnitt.
    t.hinweise_leeren();
    t.klick_auf(FOTO);
    t.klick_auf(FOTO);
    t.ruhen();
    assert!(t.vorerst("Zuschnitt"));
    for _ in 0..5 {
        t.rad(FOTO, vec2(0.0, 1.0), Modifiers::COMMAND);
    }
    t.ruhen();
    assert!(t.z().werkzeug.is_none());
    assert!(t.stand() == vorher, "am Foto hat sich etwas geändert");
    t.klick("einst");
    t.schuss("einstellungen");
    t.taste(Key::ArrowRight);
    assert!(t.stand() == vorher);
    t.taste(Key::Escape);
    assert!(t.z().einstellungen_offen.is_none());
}

/// Menü, Kalender und Textfelder auf der Ordnerseite: Enter gehört dem, was gerade offen ist.
#[test]
fn auf_der_ordnerseite_startet_enter_nichts_aus_versehen() {
    let mut t = Test::neu("seite", GROSS);
    t.klick("neu");
    t.klick("pop:dazu");
    t.gelesen();
    t.klick("los");
    t.klick("zort");

    let name = t.ort("gtab:auswahl").unwrap();
    t.klick_auf(name);
    t.ruhen();
    let feld = t.ort("Name der Auswahl").unwrap() + vec2(0.0, 37.0);
    t.klick_auf(feld);
    t.taste_mit(Key::A, Modifiers::COMMAND);
    t.h.event(Event::Text("Omas Rahmen".into()));
    t.taste(Key::Enter);
    assert_eq!(t.a().name, "Omas Rahmen");
    assert_eq!(t.z().ansicht, Ansicht::Ordner);

    let kachel = t.ort("Berge").unwrap();
    t.h.event(Event::PointerMoved(kachel));
    t.h.step();
    t.knopf(kachel, PointerButton::Secondary, true);
    t.knopf(kachel, PointerButton::Secondary, false);
    t.ruhen();
    t.schuss_jetzt("menue");
    assert!(t.sichtbar("Nur diesen Ordner starten"));
    t.taste(Key::Enter);
    assert_eq!(t.z().ansicht, Ansicht::Ordner, "hinter dem Menü gestartet");
    t.taste(Key::Escape);

    t.klick("Eigener");
    t.schuss("eigener");
    t.klick("zvon:kalender");
    t.schuss_jetzt("kalender");
    t.taste(Key::Enter);
    assert_eq!(
        t.z().ansicht,
        Ansicht::Ordner,
        "hinter dem Kalender gestartet"
    );
    t.taste(Key::Escape);

    // Kacheln, Zeitraum und Summe nennen dieselbe Zahl, und mit ihr geht es los.
    let zahl = t.z().fotos(t.a()).len();
    assert!(
        t.sichtbar(&format!("{zahl} von 9 Fotos")),
        "{:?}",
        t.texte()
    );
    assert!(t.sichtbar(&format!("2 Ordner, {zahl} Fotos im Zeitraum")));
    t.klick("los");
    assert_eq!(t.z().ansicht, Ansicht::Aussuchen);
    t.schuss("nur-zeitraum");
    assert_eq!(t.z().zahlen(t.a()).gesamt, zahl);

    // Auch später liegt im Zielordner genau das, was der Zähler zeigt.
    for _ in 0..zahl {
        t.geladen();
        t.klick("ja");
    }
    t.bis("beide Bilder", |t| t.ziel().len() == zahl);
    t.klick("go:ordner");
    t.klick("Monat");
    let enger = t.ja();
    assert!(enger < zahl, "{enger}");
    t.bis("nur dieser Monat", |t| t.ziel().len() == enger);
    t.klick("Alle");
    assert_eq!(t.ja(), zahl);
    t.bis("alle wieder da", |t| t.ziel().len() == zahl);
}

/// Aufhören, Programm zu, später weiter. Beim dritten Mal fehlt ein Ordner, etwa der USB-Stick.
#[test]
fn nach_einem_neustart_geht_es_dort_weiter_wo_man_war() {
    let mut t = Test::neu("neu", GROSS);
    t.mit_maus_starten();
    for _ in 0..7 {
        t.geladen();
        t.klick("ja");
    }
    let hier = t.aktuell().to_owned();
    t.klick("heim");
    let fotos = t.ordner.path().join("Fotos");
    t.neu_starten_mit(|| {});
    t.bis("Ordner gelesen", |t| t.sichtbar("7 von 9 entschieden"));
    t.weitermachen("7 von 9 entschieden");
    t.geladen();
    assert_eq!((t.ja(), t.aktuell()), (7, &*hier));
    t.klick("heim");

    t.neu_starten_mit(|| fs::rename(fotos.join("Berge"), fotos.join("fort")).unwrap());
    t.bis("Ordner fehlt", |t| t.sichtbar("Ordner nicht gefunden"));
    t.schuss("ordner-fehlt");
    let zeile = t.texte();
    let zeile = zeile.iter().find(|t| t.ends_with(" entschieden")).unwrap();
    t.weitermachen(zeile);
    t.schuss("weiter-ohne-ordner");
    // Ein Foto, das niemand sieht, lässt sich nicht entscheiden.
    let vorher = t.stand();
    t.klick("ja");
    t.taste(Key::ArrowLeft);
    assert!(t.stand() == vorher, "ungesehen entschieden");
    assert_eq!(t.p().hinweise.last(), Some(&Hinweis::FotoNichtDa));
}
