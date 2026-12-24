//! Der ganze Weg durchs Fenster mit echten Dateien: Fotos und Zielordner wählen, aussuchen, die
//! fertigen Bilder liegen im Zielordner. Nur die beiden Dialoge von Windows beantwortet der Test.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen
#![allow(clippy::disallowed_methods)] // schreibt nur in einen Ordner, der danach verschwindet

use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};

use ablage::{orte::Orte, stand::Ablage};
use bild::schreiben::{Packen, packen};
use eframe::egui::{Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
use foto_sortierer_app::{
    arbeiter::{Arbeiter, werkstatt::Echt},
    auftraege::foto::Anzeige,
};
use image::{Rgb, RgbImage};
use kern::{
    auswahl::{Auswahl, Entscheidung, ZeitraumArt},
    befehl::{Auftrag, Befehl, Hinweis, Meldung},
    einstellungen::Uebergaenge,
    vorschau::vorschau,
    zustand::{Ansicht, Zeit, Zustand},
};
use oberflaeche::{bilder::Bilder, kennung, rahmen::Fenster};

/// Der Knopf in der Meldung, die stehen bleibt
const NOCHMAL: &str = "Noch einmal";

/// Dateien eines Ordners samt Unterordnern, mit Inhalt und Änderungszeit
type Dateien = BTreeMap<String, (Vec<u8>, SystemTime)>;

/// Das Programm legt nebenher ab und benennt um. Verschwindet beim Lesen eine Datei, zählt nichts von
/// diesem Durchgang, und alles wird noch einmal gelesen. Jeder andere Fehler bleibt einer.
fn dateien(ordner: &Path) -> Dateien {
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

fn in_einem_durchgang(ordner: &Path) -> io::Result<Dateien> {
    let mut alle = Dateien::new();
    let mut offen = vec![ordner.to_owned()];
    while let Some(ort) = offen.pop() {
        let Ok(eintraege) = fs::read_dir(ort) else {
            continue;
        };
        for eintrag in eintraege {
            let pfad = eintrag?.path();
            if pfad.is_dir() {
                offen.push(pfad);
                continue;
            }
            let innen = pfad.strip_prefix(ordner).unwrap().to_string_lossy();
            if innen.starts_with('.') {
                continue; // Hier merkt sich das Programm, welche Bilder von ihm sind.
            }
            let zeit = fs::metadata(&pfad)?.modified()?;
            alle.insert(innen.replace('\\', "/"), (fs::read(&pfad)?, zeit));
        }
    }
    Ok(alle)
}

fn namen(dateien: &Dateien) -> Vec<&str> {
    dateien.keys().map(String::as_str).collect()
}

/// Ein Foto mit eigener Farbe, aufgenommen am Mittag des so vielten Juli 2025.
fn foto(ordner: &Path, name: &str, (breite, hoehe): (u32, u32), farbe: [u8; 3], tag: u32) {
    fs::create_dir_all(ordner).unwrap();
    let bild = RgbImage::from_pixel(breite, hoehe, Rgb(farbe));
    let wie = Packen {
        qualitaet: 90,
        hoechstens: None,
        aufnahme: chrono::NaiveDate::from_ymd_opt(2025, 7, tag)
            .and_then(|t| t.and_hms_opt(12, 0, 0))
            .unwrap(),
    };
    fs::write(ordner.join(name), packen(&bild, &wie).unwrap().daten).unwrap();
}

/// Das Programm wie in `app::programm`, nur ohne Fenster von Windows und ohne Dialoge.
struct Test {
    ordner: tempfile::TempDir,
    ctx: Context,
    fenster: Fenster,
    bilder: Bilder,
    anzeige: Anzeige,
    z: Zustand,
    arbeiter: Arbeiter,
    beginn: Instant,
}

impl Test {
    /// Drei Fotos liegen bereit: rot quer, grün quer, blau hochkant.
    fn neu() -> Self {
        let ordner = tempfile::tempdir().unwrap();
        let fotos = ordner.path().join("Fotos");
        foto(&fotos, "IMG_1.jpg", (2100, 1400), [200, 40, 40], 12);
        foto(&fotos, "IMG_2.jpg", (2100, 1400), [40, 200, 40], 13);
        foto(&fotos, "IMG_3.jpg", (1400, 2100), [40, 40, 200], 14);

        let ctx = Context::default();
        oberflaeche::einrichten(&ctx, Default::default());
        kennung::aufzeichnen(&ctx);
        let orte = Orte::in_ordner(ordner.path().join("Programm"));
        let (ablage, mut geladen) = Ablage::laden(orte.clone());
        geladen.einstellungen.einfuehrung_gesehen = true;
        geladen.einstellungen.aussehen.uebergaenge = Uebergaenge::Aus;
        let jetzt = zeit(Instant::now());
        let mut t = Self {
            fenster: Fenster::neu(false),
            bilder: Bilder::default(),
            anzeige: Anzeige::starten(ctx.clone()).unwrap(),
            z: Zustand::neu(geladen.einstellungen, vec![], jetzt),
            arbeiter: Arbeiter::starten(&orte, ablage, Echt, || {}).unwrap(),
            beginn: Instant::now(),
            ordner,
            ctx,
        };
        t.warten();
        t
    }

    fn fotos(&self) -> PathBuf {
        self.ordner.path().join("Fotos")
    }

    fn ziel(&self) -> PathBuf {
        self.ordner.path().join("Bilderrahmen")
    }

    fn a(&self) -> &Auswahl {
        self.z.aktiv().unwrap()
    }

    fn befehl(&mut self, befehl: Befehl) {
        let jetzt = zeit(self.beginn);
        let auftraege = self.arbeiter.befehl(&mut self.z, befehl, jetzt);
        self.erledigen(auftraege);
    }

    fn erledigen(&mut self, auftraege: Vec<Auftrag>) {
        for auftrag in auftraege {
            match auftrag {
                Auftrag::OrdnerSuchen => {
                    self.befehl(Befehl::OrdnerHinzufuegen(vec![self.fotos()]));
                }
                Auftrag::ZielordnerSuchen => {
                    let ziel = self.ziel().to_string_lossy().into_owned();
                    self.befehl(Befehl::ZielordnerSetzen(ziel));
                }
                Auftrag::ZielPruefen { auswahl, ort } => {
                    let platz = &system::platz::frei;
                    if let Err(fehler) = ablage::ausgabe::probe::pruefen(Path::new(&ort), platz) {
                        self.befehl(Befehl::Gemeldet(Meldung::ZielGestoert {
                            auswahl,
                            ort,
                            grund: Some(fehler.to_string()),
                        }));
                    }
                }
                Auftrag::Hinweis(Hinweis::NochNichtGebaut(was)) => panic!("{was} fehlt"),
                Auftrag::Hinweis(hinweis) => self.fenster.melden(vec![hinweis]),
                _ => {}
            }
        }
    }

    fn bild(&mut self, events: Vec<Event>) {
        let jetzt = zeit(self.beginn);
        let auftraege = self.arbeiter.verarbeiten(&mut self.z, jetzt);
        self.erledigen(auftraege);
        self.anzeige
            .vorbereiten(&self.ctx, &self.z, &self.arbeiter, &mut self.bilder);
        let eingabe = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 768.0))),
            time: Some(self.beginn.elapsed().as_secs_f64()),
            events,
            ..Default::default()
        };
        let mut befehle = vec![];
        let mut ausgabe = self.ctx.run_ui(eingabe, |ui| {
            befehle = self.fenster.zeichnen(ui, &self.z, &self.bilder);
        });
        ausgabe.textures_delta.clear();
        for befehl in befehle {
            self.befehl(befehl);
        }
        self.anzeige
            .nachliefern(&self.ctx, &self.z, &mut self.arbeiter, &mut self.bilder);
    }

    fn warten(&mut self) {
        for _ in 0..4 {
            self.bild(vec![]);
        }
    }

    #[track_caller]
    fn bis(&mut self, was: &str, fertig: impl Fn(&Self) -> bool) {
        let beginn = Instant::now();
        while !fertig(self) {
            if beginn.elapsed() > Duration::from_secs(20) {
                let texte: Vec<_> = kennung::aufgezeichnet(&self.ctx)
                    .into_iter()
                    .filter_map(|m| Some((m.teil, m.text?.text)))
                    .collect();
                panic!("{was}: {texte:?} {:?}", dateien(&self.ziel()).keys());
            }
            std::thread::sleep(Duration::from_millis(5));
            self.bild(vec![]);
        }
        self.warten();
    }

    fn lage(&self, teil: &str) -> Option<Rect> {
        let teile = kennung::aufgezeichnet(&self.ctx);
        let hier = teile.iter().find(|m| {
            // Knöpfe ohne eigenes Merkmal erkennt man an ihrem Text
            m.teil == teil || m.text.as_ref().is_some_and(|t| t.text == teil)
        });
        hier.map(|m| m.lage)
    }

    fn sichtbar(&self, text: &str) -> bool {
        let teile = kennung::aufgezeichnet(&self.ctx);
        teile
            .iter()
            .any(|m| m.text.as_ref().is_some_and(|t| t.text == text))
    }

    #[track_caller]
    fn klick(&mut self, teil: &str) {
        let Some(lage) = self.lage(teil) else {
            panic!("{teil} fehlt");
        };
        let pos = lage.center();
        self.bild(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.bild(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.warten();
    }

    fn taste(&mut self, key: Key) {
        for pressed in [true, false] {
            self.bild(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.warten();
    }

    /// Neue Auswahl, Ordner und Zielordner wählen, alles mit Klicks.
    fn vorbereiten(&mut self) {
        self.klick("neu");
        self.klick("pop:dazu");
        self.bis("Fotos gelesen", |t| {
            let fotos = t.z.fotos(t.a());
            fotos.len() == 3 && fotos.iter().all(|f| f.breite > 0)
        });
        self.klick("gtab:ablage");
        self.klick("zort");
        assert_eq!(self.a().ablage.ort, self.ziel().to_string_lossy());
    }

    /// Wartet, bis das Foto zu sehen ist, und entscheidet es mit einer Taste.
    #[track_caller]
    fn entscheiden(&mut self, name: &str, key: Key) {
        self.bis(name, |t| {
            let aktuell = t.z.aktuell().and_then(|id| t.z.foto(id));
            aktuell.is_some_and(|f| f.name == name && t.arbeiter.foto(&f.id).is_some())
        });
        self.taste(key);
    }

    fn ja(&self) -> usize {
        let fotos = self.a().fotos.values();
        fotos
            .filter(|f| f.entscheidung == Some(Entscheidung::Ja))
            .count()
    }
}

fn zeit(beginn: Instant) -> Zeit {
    Zeit {
        ms: beginn.elapsed().as_millis() as u64,
        uhr: chrono::Local::now().naive_local(),
    }
}

/// Maße und Farbe in der Mitte
fn gelesen(jpeg: &[u8]) -> ((u32, u32), [u8; 3]) {
    let bild = image::load_from_memory(jpeg).unwrap().to_rgb8();
    let (breite, hoehe) = bild.dimensions();
    ((breite, hoehe), bild.get_pixel(breite / 2, hoehe / 2).0)
}

#[track_caller]
fn etwa(farbe: [u8; 3], soll: [u8; 3]) {
    let nah = farbe.iter().zip(soll).all(|(a, b)| a.abs_diff(b) < 12);
    assert!(nah, "{farbe:?} statt {soll:?}");
}

#[test]
fn vom_fotoordner_bis_zum_fertigen_bild_im_zielordner() {
    let mut t = Test::neu();
    let originale = dateien(&t.fotos());
    t.klick("neu");
    t.klick("pop:dazu");
    t.bis("Fotos gelesen", |t| {
        let fotos = t.z.fotos(t.a());
        fotos.len() == 3 && fotos.iter().all(|f| f.breite > 0)
    });

    // Ohne Zielordner geht es nicht los. Stattdessen steht da, was fehlt.
    assert!(t.sichtbar("Wähl noch einen Zielordner"));
    assert!(t.lage("zort").is_none());
    t.klick("los");
    assert_eq!(t.z.ansicht, Ansicht::Ordner);
    assert!(t.sichtbar("Wähl zuerst, wohin die fertigen Bilder sollen."));
    assert!(t.sichtbar("Noch kein Ordner gewählt"));
    // Der Knopf dafür ist schon ausgewählt.
    t.taste(Key::Enter);
    assert_eq!(t.a().ablage.ort, t.ziel().to_string_lossy());
    assert!(t.sichtbar("1 Ordner, 3 Fotos"));
    t.bis("Beispiel", |t| t.sichtbar("2025-07-12_IMG_1.jpg"));
    assert!(!t.ziel().exists(), "vor dem ersten Ja entsteht nichts");
    let gezeigt = vorschau(&t.z, t.a());

    t.klick("gtab:bild");
    t.klick("prf:4");
    let rahmen = (t.a().rahmen.breite, t.a().rahmen.hoehe);
    assert_ne!(rahmen, (1920, 1080), "ein anderer als am Anfang");

    t.klick("los");
    assert_eq!(t.z.ansicht, Ansicht::Aussuchen);
    t.entscheiden("IMG_1", Key::ArrowRight);
    t.entscheiden("IMG_2", Key::ArrowLeft);
    t.entscheiden("IMG_3", Key::ArrowRight);
    assert_eq!((t.ja(), t.a().fotos.len()), (2, 3));

    t.bis("zwei fertige Bilder", |t| dateien(&t.ziel()).len() == 2);
    let fertige = dateien(&t.ziel());
    assert_eq!(
        namen(&fertige),
        ["Hochkant/2025-07-14_IMG_3.jpg", "Quer/2025-07-12_IMG_1.jpg"]
    );
    // Genau so stand es vorher in der Vorschau.
    assert_eq!(gezeigt.quer[0], "2025-07-12_IMG_1.jpg");
    assert_eq!(gezeigt.hochkant, ["2025-07-14_IMG_3.jpg"]);

    let (masse, farbe) = gelesen(&fertige["Quer/2025-07-12_IMG_1.jpg"].0);
    assert_eq!(masse, rahmen);
    etwa(farbe, [200, 40, 40]);
    let (masse, farbe) = gelesen(&fertige["Hochkant/2025-07-14_IMG_3.jpg"].0);
    assert_eq!(masse, (rahmen.1, rahmen.0));
    etwa(farbe, [40, 40, 200]);

    assert_eq!(dateien(&t.fotos()), originale, "Originale unverändert");
}

/// Ein anderer Name benennt die fertigen Bilder um. Sie entstehen nicht neu.
#[test]
fn neuer_dateiname_benennt_fertige_bilder_um() {
    let mut t = Test::neu();
    t.vorbereiten();
    t.klick("los");
    for name in ["IMG_1", "IMG_2", "IMG_3"] {
        t.entscheiden(name, Key::ArrowRight);
    }
    t.bis("drei fertige Bilder", |t| dateien(&t.ziel()).len() == 3);
    let vorher = dateien(&t.ziel());

    t.klick("go:ordner");
    assert_eq!(t.z.ansicht, Ansicht::Ordner);
    t.klick("nraus:datum");
    t.klick("nrein:name");
    let soll = vorschau(&t.z, t.a());
    t.bis("umbenannt", |t| {
        let da = dateien(&t.ziel());
        soll.quer
            .iter()
            .all(|name| da.contains_key(&format!("Quer/{name}")))
            && da.contains_key(&format!("Hochkant/{}", soll.hochkant[0]))
    });
    let nachher = dateien(&t.ziel());
    assert_eq!(nachher.len(), 3);
    let inhalte = |d: &Dateien| {
        let mut alle: Vec<_> = d.values().cloned().collect();
        alle.sort();
        alle
    };
    assert_eq!(inhalte(&vorher), inhalte(&nachher), "dieselben Dateien");
}

/// Ist der Zielordner nicht zu gebrauchen, bleibt das zu sehen. „Noch einmal“ holt nach, was
/// aussteht, ohne dass noch etwas entschieden werden muss.
#[test]
fn gesperrtes_ziel_bleibt_sichtbar_und_laesst_sich_nachholen() {
    let mut t = Test::neu();
    t.vorbereiten();
    // Wo der Zielordner entstehen soll, liegt eine Datei.
    fs::write(t.ziel(), "im Weg").unwrap();
    t.klick("los");
    t.entscheiden("IMG_1", Key::ArrowRight);
    t.bis("Meldung", |t| t.lage(NOCHMAL).is_some());
    t.entscheiden("IMG_2", Key::ArrowRight);

    // Solange es klemmt, bleibt die Meldung stehen, auch nach einem Versuch.
    t.klick(NOCHMAL);
    t.bis("wieder gemeldet", |t| t.lage(NOCHMAL).is_some());
    assert_eq!(fs::read(t.ziel()).unwrap(), b"im Weg");

    fs::remove_file(t.ziel()).unwrap();
    t.klick(NOCHMAL);
    t.bis("nachgeholt", |t| dateien(&t.ziel()).len() == 2);
    t.bis("behoben", |t| t.lage(NOCHMAL).is_none());
    assert_eq!(
        (t.ja(), t.a().fotos.len()),
        (2, 2),
        "nichts neu entschieden"
    );
    assert!(t.z.ziel_gestoert.is_empty());

    // Es gibt nur einen Weg zum Nachholen. Noch so oft gerufen, schreibt er nichts doppelt.
    let fertige = dateien(&t.ziel());
    for _ in 0..3 {
        t.befehl(Befehl::NochEinmalAblegen);
    }
    let beginn = Instant::now();
    t.bis("Zeit für einen zweiten Versuch", |_| {
        beginn.elapsed() > Duration::from_millis(700)
    });
    assert_eq!(dateien(&t.ziel()), fertige);
}

/// Schon bei der Wahl des Zielordners steht da, wenn er nicht geht.
#[test]
fn unbrauchbares_ziel_faellt_gleich_bei_der_wahl_auf() {
    let mut t = Test::neu();
    fs::write(t.ziel(), "im Weg").unwrap();
    t.vorbereiten();
    // Im Reiter „Ablage“ steht es nur dort, sonst in der Meldung.
    assert!(t.lage("znoch").is_some());
    t.bis("andere Meldungen vorbei", |t| t.lage("toast bar").is_none());
    t.klick("gtab:auswahl");
    t.bis("Meldung", |t| t.lage(NOCHMAL).is_some());
    assert!(t.lage("znoch").is_none() && t.lage("toast bar").is_some());
}

/// Zähler, Vorschau und Zielordner zeigen dasselbe, auch wenn der Zeitraum später enger wird. Die
/// Entscheidung bleibt, und das Bild kommt im aktuellen Rahmen zurück.
#[test]
fn engerer_zeitraum_gilt_auch_im_zielordner() {
    let mut t = Test::neu();
    t.vorbereiten();
    let originale = dateien(&t.fotos());
    t.klick("los");
    t.entscheiden("IMG_1", Key::ArrowRight);
    t.entscheiden("IMG_2", Key::ArrowRight);
    let fertig = |t: &Test, namen_soll: &[&str], masse| {
        let da = dateien(&t.ziel());
        namen(&da) == namen_soll && da.values().all(|(b, _)| gelesen(b).0 == masse)
    };
    let beide = ["Quer/2025-07-12_IMG_1.jpg", "Quer/2025-07-13_IMG_2.jpg"];
    t.bis("zwei fertige Bilder", |t| fertig(t, &beide, (1920, 1080)));

    t.klick("go:ordner");
    let mut zeitraum = t.a().zeitraum;
    zeitraum.art = ZeitraumArt::Eigener;
    zeitraum.von = chrono::NaiveDate::from_ymd_opt(2025, 7, 13);
    zeitraum.bis = None;
    t.befehl(Befehl::ZeitraumSetzen(zeitraum));
    t.klick("gtab:bild");
    t.klick("prf:4");
    let rahmen = (t.a().rahmen.breite, t.a().rahmen.hoehe);
    assert_ne!(rahmen, (1920, 1080));
    t.bis("nur noch eines", |t| fertig(t, &beide[1..], rahmen));
    assert_eq!(t.z.zahlen(t.a()).ja, 1);
    assert_eq!(vorschau(&t.z, t.a()).quer, ["2025-07-13_IMG_2.jpg"]);
    assert_eq!(t.ja(), 2, "die Entscheidung bleibt");

    zeitraum.art = ZeitraumArt::Alle;
    t.befehl(Befehl::ZeitraumSetzen(zeitraum));
    t.bis("wieder beide", |t| fertig(t, &beide, rahmen));
    assert_eq!(t.z.zahlen(t.a()).ja, 2);
    assert_eq!(dateien(&t.fotos()), originale);
}
