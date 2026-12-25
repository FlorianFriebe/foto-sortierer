//! Das ganze Programm im gezeichneten Fenster, mit den Vorgaben eines neuen PCs und echten Dateien.
//! Nur die beiden Dialoge von Windows beantwortet der Test selbst.
//!
//! `H2_BILDER=<Ordner>` legt von jedem Schritt Bilder ab, hell und dunkel, groß und klein.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen
#![allow(clippy::disallowed_methods)] // schreibt nur in einen Ordner, der danach verschwindet
#![allow(dead_code, reason = "nicht jede Prüfung braucht alles")]

mod werkbank;

use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, channel},
    time::{Duration, Instant},
};

use ablage::{orte::Orte, stand::Ablage, uebernahme::Quelle};
use bild::schreiben::{Packen, packen};
use eframe::egui::{
    Context, Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, Rect,
    TouchPhase, Ui, Vec2, pos2, vec2,
};
use egui_kittest::{Harness, kittest::NodeT};
use foto_sortierer_app::{
    arbeiter::Arbeiter,
    auftraege::{
        self, Rueckweg, farben, foto::Anzeige, gleiches::Gleiches, kontrolle::Kontrolle, uebernahme,
    },
};
use image::{
    Rgb, RgbImage,
    imageops::{FilterType, replace, resize},
};
use kern::{
    auswahl::{Auswahl, Bearbeitung},
    befehl::{Auftrag, Befehl, Hinweis},
    einstellungen::{Einstellungen, Thema},
    zustand::{Ansicht, Werkzeug, Zeit, Zustand},
};
use oberflaeche::{ansicht::aussuchen::karte, bilder::Bilder, kennung, rahmen::Fenster};
use werkbank::Werkbank;

pub const GROSS: Vec2 = vec2(1280.0, 788.0);
pub const KLEIN: Vec2 = vec2(980.0, 588.0);

/// Etwas, das wie ein Foto aussieht: Himmel, Hügel, Sonne und ein wenig Rauschen.
pub fn motiv(breite: u32, hoehe: u32, nr: u32, weiter: f32) -> RgbImage {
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

pub fn foto(ordner: &Path, name: &str, (b, h): (u32, u32), nr: u32, weiter: f32, tag: Option<u32>) {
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

/// Das Porträt oben in einer Landschaft. Der schlaue Ausschnitt lässt das Gesicht ganz.
pub fn mit_gesicht(nr: u32) -> RgbImage {
    let portraet = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fotos/gesicht.jpg");
    let portraet = image::open(portraet).unwrap().into_rgb8();
    let portraet = resize(&portraet, 1024, 1024, FilterType::Triangle);
    let mut bild = motiv(2400, 1600, nr, 0.0);
    replace(&mut bild, &portraet, 700, 0);
    bild
}

/// Ein Foto, dessen Farbe überall sagt, welche Stelle es ist: Rot von links nach rechts, Grün von
/// oben nach unten. [`stelle`] liest es im fertigen Bild wieder ab.
pub fn messfoto(ordner: &Path, name: &str, (b, h): (u32, u32), tag: u32) {
    let anteil = |i: u32, von: u32| ((i as f32 + 0.5) / von as f32 * 255.0).round() as u8;
    let bild = RgbImage::from_fn(b, h, |x, y| Rgb([anteil(x, b), anteil(y, h), 128]));
    speichern(ordner, name, &bild, tag);
}

/// Legt ein Bild als Foto ab, aufgenommen am so vielten Juli.
pub fn speichern(ordner: &Path, name: &str, bild: &RgbImage, tag: u32) {
    fs::create_dir_all(ordner).unwrap();
    let wie = Packen {
        qualitaet: 95,
        hoechstens: None,
        aufnahme: chrono::NaiveDate::from_ymd_opt(2025, 7, tag)
            .and_then(|t| t.and_hms_opt(12, 0, 0))
            .unwrap(),
    };
    fs::write(ordner.join(name), packen(bild, &wie).unwrap().daten).unwrap();
}

/// Welche Stelle des [`messfoto`] im fertigen Bild hier liegt, je 0 bis 1.
pub fn stelle(bild: &RgbImage, ort: [f32; 2]) -> [f32; 2] {
    let (b, h) = bild.dimensions();
    let mitte = [ort[0] * b as f32, ort[1] * h as f32];
    let (mut rot, mut gruen, mut zahl) = (0.0, 0.0, 0.0);
    for y in -4..=4 {
        for x in -4..=4 {
            let x = (mitte[0] as i64 + x).clamp(0, i64::from(b) - 1) as u32;
            let y = (mitte[1] as i64 + y).clamp(0, i64::from(h) - 1) as u32;
            let Rgb([r, g, _]) = *bild.get_pixel(x, y);
            (rot, gruen, zahl) = (rot + f32::from(r), gruen + f32::from(g), zahl + 1.0);
        }
    }
    [rot / zahl / 255.0, gruen / zahl / 255.0]
}

/// Welchen Teil des [`messfoto`] ein gerade ausgerichtetes Bild zeigt: links, oben, rechts, unten.
pub fn gezeigter_teil(bild: &RgbImage) -> [f32; 4] {
    let (a, b) = (stelle(bild, [0.25; 2]), stelle(bild, [0.75; 2]));
    let halb = [(b[0] - a[0]) / 2.0, (b[1] - a[1]) / 2.0];
    [
        a[0] - halb[0],
        a[1] - halb[1],
        b[0] + halb[0],
        b[1] + halb[1],
    ]
}

/// Um so viele Grad fällt im [`messfoto`] (2400 × 1600), was im fertigen Bild waagerecht liegt.
pub fn neigung(bild: &RgbImage) -> f32 {
    let (a, b) = (stelle(bild, [0.1, 0.5]), stelle(bild, [0.9, 0.5]));
    let weg = vec2((b[0] - a[0]) * 2400.0, (b[1] - a[1]) * 1600.0);
    weg.angle().to_degrees()
}

/// Wo sich zwei fertige Bilder deutlich unterscheiden, als Anteil des Bildes.
pub fn unterschied(a: &RgbImage, b: &RgbImage) -> Rect {
    assert_eq!(a.dimensions(), b.dimensions());
    let mut wo = Rect::NOTHING;
    for ((x, y, a), b) in a.enumerate_pixels().zip(b.pixels()) {
        if a.0.iter().zip(b.0).any(|(a, b)| a.abs_diff(b) > 60) {
            wo.extend_with(pos2(x as f32, y as f32));
        }
    }
    let (b, h) = (a.width() as f32, a.height() as f32);
    Rect::from_min_max(
        pos2(wo.min.x / b, wo.min.y / h),
        pos2(wo.max.x / b, wo.max.y / h),
    )
}

#[track_caller]
pub fn nah(ist: &[f32], soll: &[f32], grenze: f32) {
    let passt = ist.iter().zip(soll).all(|(a, b)| (a - b).abs() <= grenze);
    assert!(passt && ist.len() == soll.len(), "{ist:?} statt {soll:?}");
}

/// Dateien eines Ordners samt Unterordnern, ohne die eigenen des Programms. Verschwindet beim Lesen
/// eine, weil das Programm nebenher ablegt und umbenennt, wird alles noch einmal gelesen.
pub fn dateien(ordner: &Path) -> BTreeMap<String, Vec<u8>> {
    let beginn = Instant::now();
    loop {
        match in_einem_durchgang(ordner) {
            Ok(alle) => return alle,
            Err(fehler) => assert!(
                fehler.kind() == io::ErrorKind::NotFound
                    && beginn.elapsed() < Duration::from_secs(10),
                "{}: {fehler}",
                ordner.display()
            ),
        }
    }
}

fn in_einem_durchgang(ordner: &Path) -> io::Result<BTreeMap<String, Vec<u8>>> {
    let mut alle = BTreeMap::new();
    let mut offen = vec![ordner.to_owned()];
    while let Some(ort) = offen.pop() {
        for eintrag in fs::read_dir(ort).into_iter().flatten() {
            let pfad = eintrag?.path();
            if pfad.is_dir() {
                offen.push(pfad);
                continue;
            }
            let innen = pfad.strip_prefix(ordner).unwrap().to_string_lossy();
            if !innen.starts_with('.') {
                alle.insert(innen.replace('\\', "/"), fs::read(&pfad)?);
            }
        }
    }
    Ok(alle)
}

pub fn zeit(beginn: Instant) -> Zeit {
    Zeit {
        ms: beginn.elapsed().as_millis() as u64,
        uhr: chrono::Local::now().naive_local(),
    }
}

/// Das Programm wie in `app::programm`, nur ohne Fenster von Windows und ohne Dialoge.
pub struct Programm {
    fenster: Fenster,
    bilder: Bilder,
    anzeige: Anzeige,
    gleiches: Gleiches,
    kontrolle: Kontrolle,
    pub z: Zustand,
    pub arbeiter: Arbeiter,
    ctx: Context,
    beginn: Instant,
    /// Antworten auf die beiden Dialoge
    fotos: Vec<PathBuf>,
    pub ziel: PathBuf,
    befehle: Vec<Befehl>,
    pub hinweise: Vec<Hinweis>,
    /// Ordner, die im Explorer aufgingen
    pub geoeffnet: Vec<String>,
    rueckweg: Rueckweg,
    post: Receiver<Befehl>,
    vorgaenger: Option<Quelle>,
}

/// Wo der Bilderrahmen-Swiper im Test speichert. Fehlt der Ordner, gab es ihn hier nie.
pub fn vorgaenger(wurzel: &Path) -> Option<Quelle> {
    let ort = wurzel.join("Vorgaenger");
    let da = ort.is_dir();
    da.then(|| {
        Quelle::in_ordnern(
            &ort.join("Roaming"),
            &ort.join("Local"),
            &ort.join("Person"),
        )
    })
}

impl Programm {
    pub fn neu(ctx: &Context, wurzel: &Path, fotos: Vec<PathBuf>) -> Self {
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
            Arbeiter::starten(&orte, ablage, Werkbank, move || wecken.request_repaint()).unwrap();
        arbeiter.start_ordner_lesen(&z);
        let (sender, post) = channel();
        let rueckweg = Rueckweg::neu(sender, ctx.clone());
        let vorgaenger = vorgaenger(wurzel);
        if let Some(quelle) = &vorgaenger
            && !z.einstellungen.vorgaenger.fertig
        {
            uebernahme::suchen(quelle, &rueckweg);
        }
        Self {
            fenster: Fenster::neu(true),
            bilder: Bilder::default(),
            anzeige: Anzeige::starten(ctx.clone()).unwrap(),
            gleiches: Gleiches::default(),
            kontrolle: Kontrolle::default(),
            z,
            arbeiter,
            ctx: ctx.clone(),
            beginn,
            fotos,
            ziel: wurzel.join("Bilderrahmen"),
            befehle: vec![],
            hinweise: vec![],
            geoeffnet: vec![],
            rueckweg,
            post,
            vorgaenger,
        }
    }

    pub fn befehl(&mut self, befehl: Befehl) {
        self.befehle.push(befehl.clone());
        let auftraege = self.arbeiter.befehl(&mut self.z, befehl, zeit(self.beginn));
        self.erledigen(auftraege);
    }

    pub fn erledigen(&mut self, auftraege: Vec<Auftrag>) {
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
                Auftrag::Aussen(ref befehl) if **befehl == Befehl::VorgaengerUebernehmen => {
                    let mut werkzeug = auftraege::Werkzeug {
                        ctx: &self.ctx,
                        z: &self.z,
                        arbeiter: &mut self.arbeiter,
                        bilder: &mut self.bilder,
                        rueckweg: &self.rueckweg,
                        hinweise: &mut hinweise,
                        vorgaenger: self.vorgaenger.as_ref(),
                    };
                    auftraege::ausfuehren(auftrag, &mut werkzeug);
                }
                _ => {}
            }
        }
        self.hinweise.extend(hinweise.iter().cloned());
        self.fenster.melden(hinweise);
    }

    pub fn ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let auftraege = self.arbeiter.verarbeiten(&mut self.z, zeit(self.beginn));
        self.erledigen(auftraege);
        let post: Vec<_> = self.post.try_iter().collect();
        for befehl in post {
            self.befehl(befehl);
        }
        self.anzeige
            .vorbereiten(&ctx, &self.z, &self.arbeiter, &mut self.bilder);
        farben::vorbereiten(&self.z, &self.arbeiter, &mut self.bilder);
        let suchen = |foto: &_| self.arbeiter.schon_behalten(&self.z, foto);
        self.gleiches
            .vorbereiten(&ctx, &self.z, &mut self.bilder, suchen);
        let hinweise = (self.kontrolle).vorbereiten(&ctx, &self.z, &mut self.arbeiter);
        if let Some(befehl) = hinweise {
            self.befehl(befehl);
        }
        let befehle = self.fenster.zeichnen(ui, &self.z, &self.bilder);
        for befehl in befehle {
            self.befehl(befehl);
        }
        self.anzeige
            .nachliefern(&ctx, &self.z, &mut self.arbeiter, &mut self.bilder);
    }
}

pub struct Test {
    pub h: Harness<'static, Option<Programm>>,
    pub ordner: tempfile::TempDir,
    bilder: usize,
    name: &'static str,
    /// So viele Fotos liegen in den Ordnern.
    anzahl: usize,
}

impl Test {
    /// Zwei Ordner: verschiedene Formate, eine Serie, ein kleines Foto, eins ohne Datum, eine Kopie.
    pub fn neu(name: &'static str, groesse: Vec2) -> Self {
        Self::mit_fotos(name, groesse, 9, |wurzel| {
            let (meer, berge) = (wurzel.join("Sommer am Meer"), wurzel.join("Berge"));
            foto(&meer, "IMG_01.jpg", (2400, 1600), 1, 0.0, Some(1));
            foto(&meer, "IMG_02.jpg", (1600, 2400), 2, 0.0, Some(2));
            foto(&meer, "IMG_03.jpg", (2400, 1600), 8, 0.0, Some(5));
            foto(&meer, "IMG_04.jpg", (2400, 1600), 8, 12.0, Some(5));
            foto(&meer, "IMG_05.jpg", (2400, 1600), 8, 24.0, Some(5));
            foto(&meer, "IMG_06.jpg", (640, 480), 5, 0.0, Some(30));
            foto(&berge, "IMG_11.jpg", (4000, 1500), 11, 0.0, Some(60));
            foto(&berge, "IMG_12.jpg", (2400, 1800), 13, 0.0, None);
            fs::copy(meer.join("IMG_01.jpg"), berge.join("Kopie.jpg")).unwrap();
            vec![meer, berge]
        })
    }

    /// Mit eigenen Fotos: `anlegen` bekommt den Ordner dafür und nennt die, die gewählt werden.
    pub fn mit_fotos(
        name: &'static str,
        groesse: Vec2,
        anzahl: usize,
        anlegen: impl FnOnce(&Path) -> Vec<PathBuf>,
    ) -> Self {
        let ordner = tempfile::tempdir().unwrap();
        let fotos = anlegen(&ordner.path().join("Fotos"));
        let wurzel = ordner.path().to_owned();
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
            anzahl,
        };
        t.ruhen();
        t
    }

    /// Beendet das Programm und öffnet es wieder. Dazwischen geschieht `dabei`.
    pub fn neu_starten_mit(&mut self, dabei: impl FnOnce()) {
        let mut alt = self.h.state_mut().take().unwrap();
        let beginn = alt.beginn;
        alt.arbeiter
            .beenden(&mut alt.z, || zeit(beginn), Duration::from_secs(20));
        // Ein neues Programm weiß auch von der Oberfläche nichts mehr
        self.h.ctx.data_mut(|d| d.clear());
        dabei();
        self.ruhen();
    }

    /// Klick auf die Karte der Startseite, in der diese Zeile steht
    pub fn weitermachen(&mut self, zeile: &str) {
        let ort = self.ort(zeile).unwrap();
        self.klick_auf(ort - vec2(0.0, 120.0));
        self.ruhen();
        assert_eq!(self.z().ansicht, Ansicht::Aussuchen);
    }

    pub fn p(&self) -> &Programm {
        self.h.state().as_ref().unwrap()
    }

    pub fn z(&self) -> &Zustand {
        &self.p().z
    }

    pub fn a(&self) -> &Auswahl {
        self.z().aktiv().unwrap()
    }

    pub fn ziel(&self) -> BTreeMap<String, Vec<u8>> {
        dateien(&self.p().ziel)
    }

    pub fn ja(&self) -> usize {
        self.z().zahlen(self.a()).ja
    }

    pub fn aktuell(&self) -> &str {
        let z = self.z();
        z.aktuell()
            .and_then(|id| z.foto(id))
            .map_or("", |f| &f.name)
    }

    /// Eine Sekunde lang geschieht nichts.
    pub fn ruhen(&mut self) {
        for _ in 0..60 {
            self.h.step();
        }
    }

    #[track_caller]
    pub fn bis(&mut self, was: &str, fertig: impl Fn(&Self) -> bool) {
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

    pub fn texte(&self) -> Vec<String> {
        let teile = kennung::aufgezeichnet(&self.h.ctx).into_iter();
        teile.filter_map(|m| Some(m.text?.text)).collect()
    }

    pub fn sichtbar(&self, text: &str) -> bool {
        self.texte().iter().any(|t| t == text)
    }

    pub fn ort(&self, teil: &str) -> Option<Pos2> {
        let teile = kennung::aufgezeichnet(&self.h.ctx);
        let hier = |m: &&kennung::Merkmal| {
            m.teil == teil || m.text.as_ref().is_some_and(|t| t.text == teil)
        };
        teile.iter().find(hier).map(|m| m.lage.center())
    }

    pub fn knopf(&mut self, pos: Pos2, button: PointerButton, pressed: bool) {
        self.h.event(Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        });
        self.h.step();
    }

    pub fn klick_auf(&mut self, pos: Pos2) {
        self.h.event(Event::PointerMoved(pos));
        self.h.step();
        self.knopf(pos, PointerButton::Primary, true);
        self.knopf(pos, PointerButton::Primary, false);
    }

    #[track_caller]
    pub fn klick(&mut self, teil: &str) {
        let Some(pos) = self.ort(teil) else {
            panic!("{teil} fehlt: {:?}", self.texte());
        };
        self.klick_auf(pos);
        self.ruhen();
    }

    pub fn taste_mit(&mut self, key: Key, modifiers: Modifiers) {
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

    /// Schreibt in das Feld, das gerade gewählt ist.
    pub fn tippen(&mut self, text: &str) {
        for zeichen in text.chars() {
            self.h.event(Event::Text(zeichen.into()));
            self.h.step();
        }
        self.ruhen();
    }

    pub fn taste(&mut self, key: Key) {
        self.taste_mit(key, Modifiers::NONE);
    }

    pub fn gewaehlt(&self) -> Option<String> {
        let mut alle = self.h.root().children_recursive();
        let hier = alle.find(|k| k.accesskit_node().is_focused())?;
        hier.accesskit_node().author_id().map(str::to_owned)
    }

    /// Mit Tab bis zu diesem Teil und Enter
    #[track_caller]
    pub fn tab(&mut self, teil: &str) {
        self.tab_bis(teil);
        self.taste(Key::Enter);
    }

    /// Mit Tab zu diesem Regler, dann so oft diese Taste
    #[track_caller]
    pub fn regler(&mut self, teil: &str, key: Key, oft: usize) {
        self.tab_bis(teil);
        for _ in 0..oft {
            self.h.key_press(key);
            self.h.step();
        }
        self.ruhen();
    }

    #[track_caller]
    pub fn tab_bis(&mut self, teil: &str) {
        let mut weg = vec![];
        for _ in 0..90 {
            self.h.key_press(Key::Tab);
            self.h.step();
            self.h.step();
            let hier = self.gewaehlt();
            if hier.as_deref() == Some(teil) {
                return;
            }
            weg.push(hier.unwrap_or_default());
        }
        panic!("{teil} ist mit Tab nicht zu erreichen: {weg:?}");
    }

    pub fn rad(&mut self, ort: Pos2, delta: Vec2, modifiers: Modifiers) {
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

    pub fn ziehen(&mut self, von: Pos2, um: Vec2) {
        self.h.event(Event::PointerMoved(von));
        self.h.step();
        self.knopf(von, PointerButton::Primary, true);
        for i in 1..=12 {
            self.h
                .event(Event::PointerMoved(von + um * (i as f32 / 12.0)));
            self.h.step();
        }
    }

    pub fn hinweise_leeren(&mut self) {
        self.h.state_mut().as_mut().unwrap().hinweise.clear();
    }

    /// Legt das Fenster genau so ab, wie es in diesem Augenblick aussieht.
    pub fn schuss_jetzt(&mut self, was: &str) {
        self.bilder += 1;
        if let Some(ordner) = std::env::var_os("H2_BILDER").map(PathBuf::from) {
            fs::create_dir_all(&ordner).unwrap();
            let datei = format!("{}-{:02}-{was}.png", self.name, self.bilder);
            self.h.render().unwrap().save(ordner.join(datei)).unwrap();
        }
    }

    /// Legt das Fenster als Bild ab, wenn danach gefragt ist.
    pub fn schuss(&mut self, was: &str) {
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

    pub fn gelesen(&mut self) {
        self.bis("Fotos gelesen", |t| {
            let fotos = t.z().fotos(t.a());
            fotos.len() == t.anzahl && fotos.iter().all(|f| f.breite > 0)
        });
        self.ruhen();
    }

    #[track_caller]
    pub fn geladen(&mut self) {
        self.bis("Foto da", |t| {
            let z = t.z();
            z.aktuell()
                .is_some_and(|f| t.p().arbeiter.foto(f).is_some())
        });
        self.ruhen();
    }
}

pub const FOTO: Pos2 = pos2(640.0, 330.0);

impl Test {
    /// Bis zum ersten Foto, nur mit der Maus.
    pub fn mit_maus_starten(&mut self) {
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
        self.ruhen();
        self.einfuehrung_ueberspringen();
        self.geladen();
        self.schuss("aussuchen");
    }

    /// Beim ersten Foto eines neuen PCs liegt die Einführung darüber. Dahinter geschieht nichts, und
    /// nach „Überspringen“ ist sie für immer weg.
    #[track_caller]
    pub fn einfuehrung_ueberspringen(&mut self) {
        assert!(self.sichtbar("1 von 4"), "{:?}", self.texte());
        assert!(!self.z().einstellungen.einfuehrung_gesehen);
        let vorher = self.stand();
        self.taste(Key::ArrowRight);
        self.ziehen(FOTO - vec2(0.0, 200.0), vec2(300.0, 0.0));
        self.knopf(FOTO + vec2(300.0, -200.0), PointerButton::Primary, false);
        self.ruhen();
        assert!(self.stand() == vorher, "hinter der Einführung entschieden");
        self.klick("einf:weg");
        assert!(!self.sichtbar("1 von 4"));
        assert!(self.z().einstellungen.einfuehrung_gesehen);
        assert!(self.stand() == vorher, "„Überspringen“ ändert ein Foto");
    }

    /// Entscheidungen, Bearbeitung und Text. Wo ein fertiges Bild liegt, ändert sich nebenbei.
    pub fn stand(&self) -> Auswahl {
        let mut a = self.a().clone();
        (a.geaendert, a.dauer_ms) = (Default::default(), 0);
        a.fotos.values_mut().for_each(|f| f.datei = None);
        a
    }

    pub fn originale(&self) -> BTreeMap<String, Vec<u8>> {
        dateien(&self.ordner.path().join("Fotos"))
    }

    /// Zähler, Ordnerliste, Leiste und Abschluss rechnen alle mit denselben Fotos.
    #[track_caller]
    pub fn zahlen_stimmen(&mut self) {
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

    /// Drei [`messfoto`]s im Querformat, das erste ist zu sehen.
    pub fn mit_messfotos(name: &'static str) -> Self {
        let mut t = Self::mit_fotos(name, GROSS, 3, |ordner| {
            for tag in 1..=3 {
                messfoto(ordner, &format!("IMG_{tag}.jpg"), (2400, 1600), tag);
            }
            vec![ordner.to_owned()]
        });
        t.mit_maus_starten();
        assert_eq!(t.aktuell(), "IMG_1");
        t
    }

    pub fn bearbeitung(&self) -> Bearbeitung {
        self.z().bearbeitung(self.a(), self.z().aktuell().unwrap())
    }

    /// Schließt das Programm mitten im Aussuchen und macht nach dem Öffnen dort weiter.
    pub fn neu_starten(&mut self) {
        let hier = self.aktuell().to_owned();
        self.neu_starten_mit(|| {});
        let zeile = |t: &Self| t.texte().into_iter().find(|x| x.ends_with(" entschieden"));
        self.bis("Ordner gelesen", |t| {
            zeile(t).is_some_and(|z| z.contains("von 3"))
        });
        let zeile = zeile(self).unwrap();
        self.weitermachen(&zeile);
        self.geladen();
        assert_eq!(self.aktuell(), hier);
    }

    /// Der helle Teil beim Zuschneiden: links, oben, rechts, unten als Anteil des Fotos.
    pub fn heller_teil(&self) -> [f32; 4] {
        assert_eq!(self.z().werkzeug, Some(Werkzeug::Zuschnitt));
        let karte::Lage { foto, ausschnitt } = karte::lage(&self.h.ctx).unwrap();
        let anteil = |p: Pos2| ((p - foto.min) / foto.size()).to_pos2();
        let (a, b) = (anteil(ausschnitt.min), anteil(ausschnitt.max));
        [a.x, a.y, b.x, b.y]
    }

    /// Entscheidet mit Ja und wartet auf das fertige Bild, das anders ist als `vorher`.
    #[track_caller]
    pub fn ja_ergibt(&mut self, vorher: Option<&RgbImage>) -> RgbImage {
        self.geladen();
        let zahl = self.ja() + 1;
        self.klick("ja");
        assert_eq!(self.ja(), zahl);
        let lesen = |t: &Self| {
            let ziel = t.ziel();
            assert!(ziel.len() <= 1, "{:?}", ziel.keys());
            let daten = ziel.into_values().next()?;
            let bild = image::load_from_memory(&daten).ok()?.into_rgb8();
            (Some(&bild) != vorher).then_some(bild)
        };
        self.bis("fertiges Bild", |t| lesen(t).is_some());
        lesen(self).unwrap()
    }

    /// Nimmt das letzte Ja mit der Rücktaste zurück. Bearbeitet bleibt das Foto dabei.
    #[track_caller]
    pub fn ja_zuruecknehmen(&mut self, bearbeitung: &Bearbeitung) {
        let zahl = self.ja() - 1;
        self.taste(Key::Backspace);
        assert_eq!((self.ja(), self.aktuell()), (zahl, "IMG_1"));
        assert_eq!(self.bearbeitung(), *bearbeitung, "durch Zurück verloren");
        self.geladen();
    }
}
