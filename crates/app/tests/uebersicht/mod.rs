//! Das Programm in „Ansehen“ mit echten Dateien (D38, D39). Nur die Dialoge von Windows beantwortet
//! der Test.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen
#![allow(clippy::disallowed_methods)] // schreibt nur in einen Ordner, der danach verschwindet
#![allow(dead_code, reason = "nicht jede Prüfung braucht alles")]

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
};
use image::{Rgb, RgbImage};
use kern::{
    auswahl::Auswahl,
    befehl::{Auftrag, Befehl, Hinweis},
    einstellungen::Uebergaenge,
    zustand::{Ansicht, Zeit, Zustand},
};
use oberflaeche::{bilder::Bilder, kennung, rahmen::Fenster};

pub const OHNE: Modifiers = Modifiers::NONE;
pub const STRG: Modifiers = Modifiers::COMMAND;

/// Dateien eines Ordners samt Unterordnern, mit Inhalt und Änderungszeit
pub type Dateien = BTreeMap<String, (Vec<u8>, SystemTime)>;

/// `versteckt`: auch der Papierkorb des Programms
pub fn dateien(ordner: &Path, versteckt: bool) -> Dateien {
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

pub fn namen(dateien: &Dateien) -> Vec<&str> {
    dateien.keys().map(String::as_str).collect()
}

/// Ein Foto mit Verlauf, damit ein anderer Ausschnitt anders aussieht.
pub fn foto(ordner: &Path, name: &str, blau: u8, tag: u32) {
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

pub struct Test {
    pub ordner: tempfile::TempDir,
    pub ctx: Context,
    pub fenster: Fenster,
    pub bilder: Bilder,
    pub anzeige: Anzeige,
    pub z: Zustand,
    pub arbeiter: Arbeiter,
    pub beginn: Instant,
    pub rueckweg: Rueckweg,
    pub zurueck: Receiver<Befehl>,
    pub hinweise: Vec<Hinweis>,
    pub geoeffnet: Vec<String>,
    /// So viele Sekunden geht die Uhr des Fensters vor.
    pub voraus: f64,
    /// Steht hier eine Zeit, läuft die Uhr des Fensters nur noch mit `voraus`.
    pub angehalten: Option<f64>,
}

impl Test {
    pub fn starten(ordner: tempfile::TempDir) -> Self {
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
            voraus: 0.0,
            angehalten: None,
            ctx,
        }
    }

    /// Beendet das Programm und öffnet es wieder.
    pub fn neu_starten(mut self) -> Self {
        let beginn = self.beginn;
        self.arbeiter
            .beenden(&mut self.z, || zeit(beginn), Duration::from_secs(20));
        let mut t = Self::starten(self.ordner);
        t.warten();
        t
    }

    /// Zwei Fotos vom Meer und eins aus den Bergen, alle behalten. „Aussuchen“ ist offen.
    pub fn neu() -> Self {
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
    pub fn ansehen() -> Self {
        let mut t = Self::neu();
        t.taste(Key::G, OHNE);
        assert_eq!(t.z.ansicht, Ansicht::Ansehen);
        t.bis("drei fertige Bilder", |t| {
            dateien(&t.ziel(), false).len() == 3 && !t.arbeiter.gleicht_ab(&t.a().id)
        });
        t
    }

    pub fn fotos(&self) -> PathBuf {
        self.ordner.path().join("Fotos")
    }

    pub fn ziel(&self) -> PathBuf {
        self.ordner.path().join("Bilderrahmen")
    }

    /// Hierhin wird exportiert.
    pub fn stick(&self) -> PathBuf {
        self.ordner.path().join("Stick")
    }

    pub fn a(&self) -> &Auswahl {
        self.z.aktiv().unwrap()
    }

    pub fn befehl(&mut self, befehl: Befehl) {
        let jetzt = zeit(self.beginn);
        let auftraege = self.arbeiter.befehl(&mut self.z, befehl, jetzt);
        self.erledigen(auftraege);
    }

    pub fn erledigen(&mut self, auftraege: Vec<Auftrag>) {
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

    fn uhr(&self) -> f64 {
        let laeuft = || self.beginn.elapsed().as_secs_f64();
        self.angehalten.unwrap_or_else(laeuft)
    }

    /// Ab jetzt vergeht für das Fenster nur noch Zeit, wenn der Test `voraus` stellt. In ganzen
    /// Sekunden, damit beim Zusammenzählen nichts gerundet wird.
    pub fn uhr_anhalten(&mut self) {
        self.angehalten = Some(self.uhr().ceil());
    }

    pub fn bild(&mut self, modifiers: Modifiers, mut events: Vec<Event>) {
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
            time: Some(self.uhr() + self.voraus),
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

    /// Ab jetzt bleibt der Export stehen, sobald so viele Bilder kopiert sind. Weiter geht es mit
    /// einer Nachricht an den Rückgabewert.
    pub fn export_anhalten(&mut self, nach: usize) -> Sender<()> {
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

    pub fn warten(&mut self) {
        for _ in 0..4 {
            self.bild(OHNE, vec![]);
        }
    }

    #[track_caller]
    pub fn bis(&mut self, was: &str, fertig: impl Fn(&Self) -> bool) {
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
    pub fn klick(&mut self, teil: &str, button: PointerButton, modifiers: Modifiers) {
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
    pub fn links(&mut self, teil: &str) {
        self.klick(teil, PointerButton::Primary, OHNE);
    }

    pub fn taste(&mut self, key: Key, modifiers: Modifiers) {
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
    pub fn export_abwarten(&mut self, bilder: usize) {
        self.bis("Export", |t| t.z.export.is_none());
        let erwartet = Hinweis::Exportiert {
            bilder,
            fehlend: 0,
            abgebrochen: false,
        };
        assert_eq!(self.hinweise.last(), Some(&erwartet));
    }
}

pub fn zeit(beginn: Instant) -> Zeit {
    Zeit {
        ms: beginn.elapsed().as_millis() as u64,
        uhr: chrono::Local::now().naive_local(),
    }
}
