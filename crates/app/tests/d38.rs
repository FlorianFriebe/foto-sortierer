//! Fertige Bilder ansehen mit echten Dateien (D38): nachbearbeiten, entfernen, zurückholen und
//! exportieren. Nur die Dialoge von Windows beantwortet der Test.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen
#![allow(clippy::disallowed_methods)] // schreibt nur in einen Ordner, der danach verschwindet

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    time::{Duration, Instant, SystemTime},
};

use ablage::{orte::Orte, stand::Ablage};
use bild::schreiben::{Packen, packen};
use eframe::egui::{Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
use foto_sortierer_app::{
    arbeiter::{Arbeiter, werkstatt::Echt},
    auftraege::{Rueckweg, Werkzeug, export, foto::Anzeige},
    vorerst,
};
use image::{Rgb, RgbImage};
use kern::{
    auswahl::{Auswahl, Baustein},
    befehl::{Auftrag, Befehl, Hinweis},
    einstellungen::Uebergaenge,
    zustand::{self, Ansicht, Zeit, Zustand},
};
use oberflaeche::{bilder::Bilder, kennung, rahmen::Fenster};

const OHNE: Modifiers = Modifiers::NONE;
const STRG: Modifiers = Modifiers::COMMAND;

/// Dateien eines Ordners samt Unterordnern, mit Inhalt und Änderungszeit
type Dateien = BTreeMap<String, (Vec<u8>, SystemTime)>;

/// `versteckt`: auch der Papierkorb des Programms
fn dateien(ordner: &Path, versteckt: bool) -> Dateien {
    let mut alle = Dateien::new();
    let mut offen = vec![ordner.to_owned()];
    while let Some(ort) = offen.pop() {
        let Ok(eintraege) = fs::read_dir(ort) else {
            continue;
        };
        for eintrag in eintraege {
            let pfad = eintrag.unwrap().path();
            let innen = pfad.strip_prefix(ordner).unwrap().to_string_lossy();
            if innen.starts_with('.') && !versteckt {
                continue;
            }
            let innen = innen.replace('\\', "/");
            if pfad.is_dir() {
                offen.push(pfad);
                continue;
            }
            // Während das Programm schreibt, kann eine Datei eben erst verschwunden sein.
            let Ok(inhalt) = fs::read(&pfad) else {
                continue;
            };
            let Ok(zeit) = fs::metadata(&pfad).and_then(|m| m.modified()) else {
                continue;
            };
            alle.insert(innen, (inhalt, zeit));
        }
    }
    alle
}

fn namen(dateien: &Dateien) -> Vec<&str> {
    dateien.keys().map(String::as_str).collect()
}

/// Ein Foto mit Verlauf, damit ein anderer Ausschnitt anders aussieht.
fn foto(ordner: &Path, name: &str, blau: u8, tag: u32) {
    fs::create_dir_all(ordner).unwrap();
    let bild = RgbImage::from_fn(2100, 1400, |x, y| Rgb([(x / 9) as u8, (y / 6) as u8, blau]));
    let wie = Packen {
        qualitaet: 90,
        hoechstens: None,
        aufnahme: chrono::NaiveDate::from_ymd_opt(2025, 7, tag)
            .and_then(|t| t.and_hms_opt(12, 0, 0))
            .unwrap(),
    };
    fs::write(ordner.join(name), packen(&bild, &wie).unwrap().daten).unwrap();
}

struct Test {
    ordner: tempfile::TempDir,
    ctx: Context,
    fenster: Fenster,
    bilder: Bilder,
    anzeige: Anzeige,
    z: Zustand,
    arbeiter: Arbeiter,
    beginn: Instant,
    rueckweg: Rueckweg,
    zurueck: Receiver<Befehl>,
    hinweise: Vec<Hinweis>,
    geoeffnet: Vec<String>,
    /// Was spätere Pakete bauen, sagt wie im Programm nur Bescheid.
    vorerst: bool,
}

impl Test {
    fn starten(ordner: tempfile::TempDir) -> Self {
        let ctx = Context::default();
        oberflaeche::einrichten(&ctx, Default::default());
        kennung::aufzeichnen(&ctx);
        let orte = Orte::in_ordner(ordner.path().join("Programm"));
        let (ablage, mut geladen) = Ablage::laden(orte.clone());
        geladen.einstellungen.einfuehrung_gesehen = true;
        geladen.einstellungen.aussehen.uebergaenge = Uebergaenge::Aus;
        let (sender, zurueck) = channel();
        Self {
            fenster: Fenster::neu(false),
            bilder: Bilder::default(),
            anzeige: Anzeige::starten(ctx.clone()).unwrap(),
            z: Zustand::neu(
                geladen.einstellungen,
                geladen.auswahlen,
                zeit(Instant::now()),
            ),
            arbeiter: Arbeiter::starten(&orte, ablage, Echt, || {}).unwrap(),
            beginn: Instant::now(),
            rueckweg: Rueckweg::neu(sender, ctx.clone()),
            zurueck,
            hinweise: vec![],
            geoeffnet: vec![],
            ordner,
            vorerst: false,
            ctx,
        }
    }

    /// Beendet das Programm und öffnet es wieder.
    fn neu_starten(mut self) -> Self {
        let beginn = self.beginn;
        self.arbeiter
            .beenden(&mut self.z, || zeit(beginn), Duration::from_secs(20));
        let mut t = Self::starten(self.ordner);
        t.vorerst = self.vorerst;
        t.warten();
        t
    }

    /// Zwei Fotos vom Meer und eins aus den Bergen, alle behalten. „Aussuchen“ ist offen.
    fn neu() -> Self {
        let ordner = tempfile::tempdir().unwrap();
        let fotos = ordner.path().join("Fotos");
        foto(&fotos.join("Meer"), "IMG_1.jpg", 40, 12);
        foto(&fotos.join("Meer"), "IMG_2.jpg", 120, 13);
        foto(&fotos.join("Berge"), "IMG_3.jpg", 220, 14);

        let mut t = Self::starten(ordner);
        t.befehl(Befehl::NeueAuswahl);
        let wahl = ["Meer", "Berge"].map(|o| fotos.join(o)).to_vec();
        t.befehl(Befehl::OrdnerHinzufuegen(wahl));
        let ziel = t.ziel().to_string_lossy().into_owned();
        t.befehl(Befehl::ZielordnerSetzen(ziel));
        t.bis("Fotos gelesen", |t| {
            let fotos = t.z.fotos(t.a());
            fotos.len() == 3 && fotos.iter().all(|f| f.breite > 0)
        });
        t.befehl(Befehl::Starten);
        for name in ["IMG_1", "IMG_2", "IMG_3"] {
            t.bis(name, |t| {
                let aktuell = t.z.aktuell().and_then(|id| t.z.foto(id));
                aktuell.is_some_and(|f| f.name == name && t.arbeiter.foto(&f.id).is_some())
            });
            t.taste(Key::ArrowRight, OHNE);
        }
        t
    }

    /// „Ansehen“ ist offen, und alle drei Bilder liegen im Zielordner.
    fn ansehen() -> Self {
        let mut t = Self::neu();
        t.taste(Key::G, OHNE);
        assert_eq!(t.z.ansicht, Ansicht::Ansehen);
        t.bis("drei fertige Bilder", |t| {
            dateien(&t.ziel(), false).len() == 3 && !t.arbeiter.gleicht_ab(&t.a().id)
        });
        t
    }

    fn fotos(&self) -> PathBuf {
        self.ordner.path().join("Fotos")
    }

    fn ziel(&self) -> PathBuf {
        self.ordner.path().join("Bilderrahmen")
    }

    /// Hierhin wird exportiert.
    fn stick(&self) -> PathBuf {
        self.ordner.path().join("Stick")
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
                Auftrag::Exportieren(fotos) => {
                    let (auswahl, ort) = (self.a().id.clone(), self.stick());
                    fs::create_dir_all(&ort).unwrap();
                    self.befehl(Befehl::ExportierenNach {
                        auswahl,
                        fotos,
                        ort,
                    });
                }
                Auftrag::ExportSchreiben {
                    auswahl,
                    fotos,
                    ort,
                    bereit,
                } => {
                    let w = Werkzeug {
                        ctx: &self.ctx,
                        z: &self.z,
                        arbeiter: &mut self.arbeiter,
                        bilder: &mut self.bilder,
                        rueckweg: &self.rueckweg,
                        hinweise: &mut self.hinweise,
                    };
                    export::schreiben(&auswahl, &fotos, ort, bereit, &w);
                }
                Auftrag::OrdnerOeffnen(pfad) => self.geoeffnet.push(pfad),
                Auftrag::Hinweis(hinweis) => self.hinweise.push(hinweis),
                _ => {}
            }
        }
    }

    fn bild(&mut self, modifiers: Modifiers, mut events: Vec<Event>) {
        let jetzt = zeit(self.beginn);
        let auftraege = self.arbeiter.verarbeiten(&mut self.z, jetzt);
        self.erledigen(auftraege);
        while let Ok(befehl) = self.zurueck.try_recv() {
            self.befehl(befehl);
        }
        self.anzeige
            .vorbereiten(&self.ctx, &self.z, &self.arbeiter, &mut self.bilder);
        events.insert(0, Event::ModifiersChanged(modifiers));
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
        if self.vorerst {
            let (erlaubt, hinweise) = vorerst::gebaut(befehle);
            self.hinweise.extend(hinweise);
            befehle = erlaubt;
        }
        for befehl in befehle {
            self.befehl(befehl);
        }
        self.anzeige
            .nachliefern(&self.ctx, &self.z, &mut self.arbeiter, &mut self.bilder);
    }

    /// Ab jetzt bleibt der Export stehen, sobald so viele Bilder kopiert sind. Weiter geht es mit
    /// einer Nachricht an den Rückgabewert.
    fn export_anhalten(&mut self, nach: usize) -> Sender<()> {
        let (auf, zu) = channel();
        let (zu, rufe) = (Mutex::new(zu), AtomicUsize::new(0));
        let ctx = Context::default();
        // Der Export meldet, dass er bereit ist, dass er beginnt, und dann jedes Bild.
        ctx.set_repaint_observer(move |_| {
            if rufe.fetch_add(1, Ordering::SeqCst) == nach + 1 {
                let _ = zu.lock().unwrap().recv();
            }
        });
        let (sender, zurueck) = channel();
        (self.rueckweg, self.zurueck) = (Rueckweg::neu(sender, ctx), zurueck);
        auf
    }

    fn warten(&mut self) {
        for _ in 0..4 {
            self.bild(OHNE, vec![]);
        }
    }

    #[track_caller]
    fn bis(&mut self, was: &str, fertig: impl Fn(&Self) -> bool) {
        let beginn = Instant::now();
        while !fertig(self) {
            if beginn.elapsed() > Duration::from_secs(20) {
                let da = dateien(self.ordner.path(), true);
                panic!("{was}: {:?} {:?}", namen(&da), self.hinweise);
            }
            std::thread::sleep(Duration::from_millis(5));
            self.bild(OHNE, vec![]);
        }
        self.warten();
    }

    #[track_caller]
    fn klick(&mut self, teil: &str, button: PointerButton, modifiers: Modifiers) {
        let teile = kennung::aufgezeichnet(&self.ctx);
        let Some(hier) = teile.iter().find(|m| m.teil == teil) else {
            panic!("{teil} fehlt");
        };
        let pos = hier.lage.center();
        self.bild(modifiers, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            let ereignis = Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers,
            };
            self.bild(modifiers, vec![ereignis]);
        }
        self.warten();
    }

    #[track_caller]
    fn links(&mut self, teil: &str) {
        self.klick(teil, PointerButton::Primary, OHNE);
    }

    fn taste(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            let ereignis = Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            };
            self.bild(modifiers, vec![ereignis]);
        }
        self.warten();
    }

    #[track_caller]
    fn export_abwarten(&mut self, bilder: usize) {
        self.bis("Export", |t| t.z.export.is_none());
        let erwartet = Hinweis::Exportiert {
            bilder,
            fehlend: 0,
            abgebrochen: false,
        };
        assert_eq!(self.hinweise.last(), Some(&erwartet));
    }
}

fn zeit(beginn: Instant) -> Zeit {
    Zeit {
        ms: beginn.elapsed().as_millis() as u64,
        uhr: chrono::Local::now().naive_local(),
    }
}

/// S50: Das Bild ändert sich, die Datei heißt weiter so.
#[test]
fn nachbearbeiten_laesst_den_dateinamen() {
    let mut t = Test::ansehen();
    let originale = dateien(&t.fotos(), true);
    let vorher = dateien(&t.ziel(), false);
    t.links("nach:1");
    assert_eq!(t.z.ansicht, Ansicht::Aussuchen);
    t.befehl(Befehl::ZoomSetzen(2.0));
    t.links("go:ansehen");
    assert_eq!(t.z.ansicht, Ansicht::Ansehen);
    let name = "Quer/2025-07-13_IMG_2.jpg";
    t.bis("neu geschrieben", |t| {
        let da = dateien(&t.ziel(), false);
        da.get(name).is_some_and(|d| d.0 != vorher[name].0)
    });
    t.bis("fertig", |t| !t.arbeiter.gleicht_ab(&t.a().id));
    let nachher = dateien(&t.ziel(), false);
    assert_eq!(namen(&nachher), namen(&vorher));
    for (name, datei) in &nachher {
        assert_eq!(datei == &vorher[name], !name.contains("IMG_2"), "{name}");
    }
    assert_eq!(dateien(&t.fotos(), true), originale);
}

/// S51: Entferntes liegt im Papierkorb und kommt mit Rückgängig genauso zurück.
#[test]
fn entfernte_gehen_in_den_papierkorb_und_kommen_zurueck() {
    let mut t = Test::ansehen();
    let originale = dateien(&t.fotos(), true);
    let vorher = dateien(&t.ziel(), false);
    let strg = |t: &mut Test, teil| t.klick(teil, PointerButton::Primary, STRG);
    strg(&mut t, "gross:0");
    strg(&mut t, "gross:2");
    t.links("raus");
    t.bis("entfernt", |t| dateien(&t.ziel(), false).len() == 1);
    t.bis("fertig", |t| !t.arbeiter.gleicht_ab(&t.a().id));
    let papierkorb = dateien(&t.ziel().join(".papierkorb"), true);
    let weg = vorher.iter().filter(|(name, _)| !name.contains("IMG_2"));
    for (name, (inhalt, _)) in weg {
        let da = papierkorb.values().any(|(b, _)| b == inhalt);
        assert!(da, "{name} liegt nicht im Papierkorb");
    }
    t.taste(Key::Z, STRG);
    t.bis("wieder da", |t| dateien(&t.ziel(), false) == vorher);
    assert_eq!(dateien(&t.fotos(), true), originale);
}

/// S52 und S54: Markierte, sonst alle Gezeigten. Was am Zielort liegt, bleibt.
#[test]
fn exportieren_ueberschreibt_nichts() {
    let mut t = Test::ansehen();
    let fertige = dateien(&t.ziel(), false);
    let inhalt = |quer: &str| fertige[&format!("Quer/{quer}")].0.clone();
    let stick = t.stick();
    fs::create_dir_all(&stick).unwrap();
    fs::write(stick.join("2025-07-12_IMG_1.jpg"), "fremd").unwrap();

    t.klick("gross:0", PointerButton::Primary, STRG);
    t.links("export");
    t.export_abwarten(1);
    let da = dateien(&stick, true);
    let (eins, zwei) = ("2025-07-12_IMG_1.jpg", "2025-07-12_IMG_1 (2).jpg");
    assert_eq!(namen(&da), [zwei, eins]);
    assert_eq!(da[eins].0, b"fremd");
    assert_eq!(da[zwei].0, inhalt(eins));

    // Ohne Markierung alle Gezeigten, hier über das Menü am Bild
    t.taste(Key::Escape, OHNE);
    t.klick("gross:1", PointerButton::Secondary, OHNE);
    t.links("menue-export");
    t.export_abwarten(3);
    let danach = dateien(&stick, true);
    assert_eq!(danach.len(), 5);
    for (name, datei) in &da {
        assert_eq!(&danach[name], datei, "{name} bleibt, wie es war");
    }
    assert_eq!(dateien(&t.ziel(), false), fertige);

    t.links("zielordner");
    assert_eq!(t.geoeffnet, [t.ziel().to_string_lossy()]);
}

/// Gleich nach dem letzten Ja ist noch nicht jedes Bild fertig. Der Export wartet darauf.
#[test]
fn export_nimmt_auch_mit_was_gerade_erst_entsteht() {
    let mut t = Test::neu();
    t.taste(Key::G, OHNE);
    t.taste(Key::A, STRG);
    t.links("export");
    t.export_abwarten(3);
    assert_eq!(dateien(&t.stick(), true).len(), 3);
}

/// Gegenprüfung zu #116: Mitten im Export zählt das Programm neu durch, und dieselben Namen gehören
/// danach zu anderen Bildern. Am Exportort liegt trotzdem jedes genau einmal.
#[test]
fn durchzaehlen_waehrend_des_exports_vertauscht_nichts() {
    let mut t = Test::neu();
    t.z.auswahlen[0].ablage.name.teile = vec![Baustein::Nummer];
    t.taste(Key::G, OHNE);
    let fertig = |t: &Test, anzahl| {
        let (da, a) = (dateien(&t.ziel(), false), t.a());
        let passt = |f: &String| da.contains_key(f);
        let bekannt = a.fotos.values().filter_map(|f| f.datei.as_ref());
        da.len() == anzahl && bekannt.filter(|f| passt(f)).count() == anzahl
    };
    t.bis("drei fertige Bilder", |t| {
        fertig(t, 3) && !t.arbeiter.gleicht_ab(&t.a().id)
    });
    t.links("raus:0");
    t.bis("zwei fertige Bilder", |t| {
        fertig(t, 2) && !t.arbeiter.gleicht_ab(&t.a().id)
    });
    let vorher = dateien(&t.ziel(), false);

    let auf = t.export_anhalten(1);
    t.taste(Key::A, STRG);
    t.links("export");
    t.bis("ein Bild kopiert", |t| {
        t.z.export.as_ref().is_some_and(|e| e.fertig == 1)
    });
    t.links("go:aussuchen");
    t.links("go:ansehen");
    // Ohne den Export wäre in dieser Zeit längst durchgezählt.
    let beginn = Instant::now();
    while beginn.elapsed() < Duration::from_millis(1500) && t.arbeiter.gleicht_ab(&t.a().id) {
        std::thread::sleep(Duration::from_millis(5));
        t.bild(OHNE, vec![]);
    }
    auf.send(()).unwrap();
    t.bis("Export", |t| t.z.export.is_none());

    let bilder = |ordner: &Path| -> Vec<_> {
        let mut alle: Vec<_> = dateien(ordner, false).into_values().map(|d| d.0).collect();
        alle.sort();
        alle
    };
    let mut soll: Vec<_> = vorher.values().map(|d| d.0.clone()).collect();
    soll.sort();
    assert!(bilder(&t.stick()) == soll, "{:?}", t.hinweise.last());
    t.export_abwarten(2);
    // Danach holt das Programm das Durchzählen nach.
    t.bis("durchgezählt", |t| {
        !t.arbeiter.gleicht_ab(&t.a().id) && fertig(t, 2)
    });
    assert_ne!(namen(&dateien(&t.ziel(), false)), namen(&vorher));
    assert!(bilder(&t.ziel()) == soll);
}

/// S6: Im Menü einer Ordnerkachel, nur die Bilder aus diesem Ordner.
#[test]
fn kachelmenue_exportiert_einen_ordner() {
    let mut t = Test::ansehen();
    t.links("go:ordner");
    assert_eq!(t.z.ansicht, Ansicht::Ordner);
    let berge = t.a().ordner.iter().position(|o| o.name() == "Berge");
    let kachel = format!("ordner:{}", berge.unwrap());
    t.klick(&kachel, PointerButton::Secondary, OHNE);
    t.links("export");
    t.export_abwarten(1);
    let da = dateien(&t.stick(), true);
    assert_eq!(namen(&da), ["2025-07-14_IMG_3.jpg"]);
}

/// Der ganze Weg im Programm: aussuchen, ansehen, entfernen, zurückholen, exportieren, neu starten.
#[test]
fn vom_aussuchen_bis_nach_dem_neustart() {
    let mut t = Test::neu();
    t.vorerst = true;
    let originale = dateien(&t.fotos(), true);
    t.links("go:ansehen");
    t.bis("drei fertige Bilder", |t| {
        dateien(&t.ziel(), false).len() == 3 && !t.arbeiter.gleicht_ab(&t.a().id)
    });
    let fertige = dateien(&t.ziel(), false);

    // Was andere Pakete bauen, öffnet nichts Leeres.
    for (teil, was) in [("gross:0", "Groß ansehen"), ("dia", "Diashow")] {
        t.links(teil);
        assert_eq!(t.hinweise.last(), Some(&Hinweis::NochNichtGebaut(was)));
        assert_eq!(t.z.ansicht, Ansicht::Ansehen);
        assert!(t.z.ansehen.gross.is_none());
    }
    t.links("nach:0");
    assert_eq!(t.z.ansicht, Ansicht::Aussuchen);
    assert_eq!(t.z.werkzeug, Some(zustand::Werkzeug::Zuschnitt));
    t.links("go:ansehen");
    assert_eq!(t.z.ansicht, Ansicht::Ansehen);

    t.links("raus:0");
    t.bis("eins weniger", |t| dateien(&t.ziel(), false).len() == 2);
    t.taste(Key::Z, STRG);
    t.bis("wieder da", |t| dateien(&t.ziel(), false) == fertige);
    t.links("raus:2");
    t.bis("Berge entfernt", |t| dateien(&t.ziel(), false).len() == 2);
    t.taste(Key::A, STRG);
    t.links("export");
    t.export_abwarten(2);
    assert_eq!(dateien(&t.stick(), true).len(), 2);

    let geblieben = dateien(&t.ziel(), false);
    let mut t = t.neu_starten();
    assert_eq!(t.z.ansicht, Ansicht::Start);
    let auswahl = t.z.auswahlen[0].id.clone();
    t.arbeiter.start_ordner_lesen(&t.z);
    t.befehl(Befehl::Weitermachen(auswahl));
    t.taste(Key::G, OHNE);
    assert_eq!(t.z.ansicht, Ansicht::Ansehen);
    t.bis("zwei Bilder zu sehen", |t| t.z.gezeigte(t.a()).len() == 2);
    t.bis("fertig", |t| !t.arbeiter.gleicht_ab(&t.a().id));
    assert_eq!(
        dateien(&t.ziel(), false),
        geblieben,
        "nichts neu geschrieben"
    );
    // Es geht weiter wie vorher, und beim zweiten Export kommt nichts um.
    let vorher = dateien(&t.stick(), true);
    t.taste(Key::A, STRG);
    t.links("export");
    t.export_abwarten(2);
    let danach = dateien(&t.stick(), true);
    assert_eq!(danach.len(), 4);
    assert!(vorher.iter().all(|(name, datei)| danach[name] == *datei));
    assert_eq!(dateien(&t.fotos(), true), originale);
}
