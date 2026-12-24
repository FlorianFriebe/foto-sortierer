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
};
use image::{Rgb, RgbImage};
use kern::{
    auswahl::{Auswahl, Entscheidung},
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
}

impl Programm {
    fn neu(ctx: &Context, wurzel: &Path, fotos: Vec<PathBuf>) -> Self {
        oberflaeche::einrichten(ctx, Default::default());
        kennung::aufzeichnen(ctx);
        let orte = Orte::in_ordner(wurzel.join("Programm"));
        let (ablage, geladen) = Ablage::laden(orte.clone());
        assert_eq!(geladen.einstellungen, Einstellungen::default(), "wie neu");
        let beginn = Instant::now();
        let wecken = ctx.clone();
        Self {
            fenster: Fenster::neu(true),
            bilder: Bilder::default(),
            anzeige: Anzeige::starten(ctx.clone()).unwrap(),
            gleiches: Gleiches::default(),
            z: Zustand::neu(geladen.einstellungen, geladen.auswahlen, zeit(beginn)),
            arbeiter: Arbeiter::starten(&orte, ablage, Echt, move || wecken.request_repaint())
                .unwrap(),
            beginn,
            fotos,
            ziel: wurzel.join("Bilderrahmen"),
            befehle: vec![],
            hinweise: vec![],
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

#[test]
fn erkunden_mit_der_maus() {
    let mut t = Test::neu("maus", GROSS);
    let originale = dateien(&t.ordner.path().join("Fotos"));
    t.schuss("start");
    t.klick("neu");
    t.schuss("ordner-leer");
    t.klick("pop:dazu");
    t.gelesen();
    t.schuss("ordner-da");
    t.klick("los");
    t.schuss("ziel-fehlt");
    t.klick("zort");
    t.ruhen();
    t.schuss("ablage");
    for (tab, name) in [("gtab:bild", "rahmen"), ("gtab:quali", "qualitaet")] {
        if t.ort(tab).is_some() {
            t.klick(tab);
            t.schuss(name);
        } else {
            println!(
                "{tab} fehlt {:?}",
                kennung::aufgezeichnet(&t.h.ctx)
                    .iter()
                    .map(|m| m.teil.clone())
                    .filter(|t| t.starts_with("gtab"))
                    .collect::<Vec<_>>()
            );
        }
    }
    t.klick("los");
    assert_eq!(t.z().ansicht, Ansicht::Aussuchen);
    t.geladen();
    t.schuss("aussuchen");
    println!("erstes {}", t.aktuell());
    // Wischen
    t.ziehen(FOTO, vec2(260.0, 0.0));
    t.schuss("wischen-ja");
    t.knopf(FOTO + vec2(260.0, 0.0), PointerButton::Primary, false);
    println!("nach Wischen: ja {} aktuell {}", t.ja(), t.aktuell());
    for _ in 0..10 {
        t.h.step();
    }
    if let Some(o) = std::env::var_os("H2_BILDER") {
        t.h.render()
            .unwrap()
            .save(PathBuf::from(o).join("maus-flug.png"))
            .unwrap();
    }
    t.ruhen();
    t.klick("ja");
    println!("nach Ja: ja {} aktuell {}", t.ja(), t.aktuell());
    t.geladen();
    t.schuss("serie");
    let vor = (t.ja(), t.aktuell().to_owned(), t.a().verlauf.len());
    let leiste = t.ort("foto:3").unwrap();
    for i in 0..30 {
        t.rad(
            leiste,
            vec2(if i % 2 == 0 { 0.0 } else { -1.0 }, -2.0),
            Modifiers::NONE,
        );
    }
    t.ruhen();
    assert_eq!(vor, (t.ja(), t.aktuell().to_owned(), t.a().verlauf.len()));
    t.schuss("gerollt");
    t.klick("pop:ordner");
    t.schuss("ordnerliste");
    let vor = t.a().verlauf.len();
    t.taste(Key::ArrowRight);
    println!(
        "Pfeil bei offener Ordnerliste: {} -> {}",
        vor,
        t.a().verlauf.len()
    );
    t.taste(Key::Escape);
    println!("Esc: {:?}", t.sichtbar("Grundeinstellung ändern"));
    for (teil, name) in [
        ("crop", "zuschnitt"),
        ("licht", "anpassen"),
        ("text", "text"),
        ("serie", "vergleich"),
        ("voll", "vollansicht"),
        ("einst", "einstellungen"),
    ] {
        if t.ort(teil).is_none() {
            println!("{teil} fehlt");
            continue;
        }
        t.klick(teil);
        t.schuss(name);
        println!(
            "{name}: werkzeug {:?} vergleich {} voll {} einst {:?}",
            t.z().werkzeug,
            t.z().vergleich.is_some(),
            t.z().vollansicht,
            t.z().einstellungen_offen
        );
        t.taste(Key::Escape);
    }
    for _ in 0..12 {
        if t.z().aktuell().is_none() {
            break;
        }
        t.geladen();
        let name = t.aktuell().to_owned();
        t.schuss(&format!("foto-{name}"));
        t.klick("ja");
    }
    t.schuss("fertig");
    t.bis("fertige Bilder", |t| t.ziel().len() == t.ja());
    println!("{:?}", t.ziel().keys());
    t.klick("go:ansehen");
    t.schuss("ansehen");
    t.klick("heim");
    t.schuss("start-danach");
    assert_eq!(dateien(&t.ordner.path().join("Fotos")), originale);
    println!("{:?}", t.p().hinweise);
}
