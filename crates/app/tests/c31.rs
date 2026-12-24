//! Licht und Farbe mit echten Fotos: wie schnell der Regler wirkt, und was im Zielordner
//! ankommt (C31).
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen
#![allow(clippy::disallowed_methods)] // legt Testdateien an

mod programm;

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use ablage::{orte::Orte, stand::Ablage};
use eframe::egui::{
    Context, Event, Id, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, TextureId, pos2, vec2,
};
use foto_sortierer_app::{
    arbeiter::{Arbeiter, werkstatt::Echt},
    auftraege::foto::Anzeige,
};
use kern::{
    auswahl::{Entscheidung, FotoId, Licht},
    befehl::Befehl,
    einstellungen::Uebergaenge,
    zustand::{Ansicht, Werkzeug, Zeit, Zustand},
};
use oberflaeche::{
    bilder::{Bilder, Fassung},
    rahmen::Fenster,
};

struct Probe {
    ctx: Context,
    fenster: Fenster,
    bilder: Bilder,
    anzeige: Anzeige,
    arbeiter: Arbeiter,
    z: Zustand,
    beginn: Instant,
    /// was für dieses Bild neu auf die Grafikkarte kam
    neu: Vec<TextureId>,
}

impl Probe {
    /// Mitten im Aussuchen, das erste Foto ist scharf zu sehen.
    fn neu(ort: &Path, fotos: &Path) -> Self {
        let ctx = Context::default();
        oberflaeche::einrichten(&ctx, Default::default());
        let orte = Orte::in_ordner(ort.join("programm"));
        let (ablage, geladen) = Ablage::laden(orte.clone());
        let mut einstellungen = geladen.einstellungen;
        einstellungen.einfuehrung_gesehen = true;
        einstellungen.aussehen.uebergaenge = Uebergaenge::Aus;
        let mut p = Self {
            fenster: Fenster::neu(false),
            bilder: Bilder::default(),
            anzeige: Anzeige::starten(ctx.clone()).unwrap(),
            arbeiter: Arbeiter::starten(&orte, ablage, Echt, || {}).unwrap(),
            z: Zustand::neu(einstellungen, vec![], zeit(0)),
            ctx,
            beginn: Instant::now(),
            neu: vec![],
        };
        p.los(Befehl::NeueAuswahl);
        p.los(Befehl::OrdnerHinzufuegen(vec![fotos.to_owned()]));
        let ziel = ort.join("Fertig").display().to_string();
        p.los(Befehl::ZielordnerSetzen(ziel));
        p.bis("Ordner und Maße", |p| {
            let mut fotos = p.z.bestand.values().flatten().peekable();
            fotos.peek().is_some() && fotos.all(|f| f.breite > 0)
        });
        p.los(Befehl::Starten);
        p.bis("Aussuchen", |p| p.z.ansicht == Ansicht::Aussuchen);
        p.los(Befehl::WerkzeugOeffnen(Werkzeug::Anpassen));
        p.bis("scharfes Foto", |p| p.da(Fassung::Original));
        p
    }

    fn ms(&self) -> u64 {
        self.beginn.elapsed().as_millis() as u64
    }

    fn los(&mut self, befehl: Befehl) {
        let jetzt = zeit(self.ms());
        self.arbeiter.befehl(&mut self.z, befehl, jetzt);
    }

    /// Ein Bild wie in `programm.rs`.
    fn bild(&mut self, events: Vec<Event>) {
        let jetzt = zeit(self.ms());
        self.arbeiter.verarbeiten(&mut self.z, jetzt);
        self.anzeige
            .vorbereiten(&self.ctx, &self.z, &self.arbeiter, &mut self.bilder);
        let eingabe = RawInput {
            time: Some(self.beginn.elapsed().as_secs_f64()),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 768.0))),
            events,
            ..Default::default()
        };
        let mut befehle = vec![];
        let mut aus = self.ctx.run_ui(eingabe, |ui| {
            befehle = self.fenster.zeichnen(ui, &self.z, &self.bilder);
        });
        self.neu = aus.textures_delta.set.keys().copied().collect();
        aus.textures_delta.clear();
        for befehl in befehle {
            self.los(befehl);
        }
        self.anzeige
            .nachliefern(&self.ctx, &self.z, &mut self.arbeiter, &mut self.bilder);
    }

    #[track_caller]
    fn bis(&mut self, was: &str, fertig: impl Fn(&Self) -> bool) {
        let beginn = Instant::now();
        while !fertig(self) {
            assert!(beginn.elapsed() < Duration::from_secs(30), "{was}");
            self.bild(vec![]);
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn aktuell(&self) -> FotoId {
        self.z.aktuell().unwrap().clone()
    }

    fn da(&self, fassung: Fassung) -> bool {
        self.bilder.da(&self.aktuell(), fassung)
    }

    /// Kam für dieses Bild eine neue Fassung mit Licht?
    fn frisch(&self) -> bool {
        let bild = self.bilder.holen(&self.aktuell(), Fassung::Bearbeitet);
        self.da(Fassung::Bearbeitet) && bild.is_some_and(|b| self.neu.contains(&b.id))
    }

    fn licht(&self) -> Licht {
        let auswahl = self.z.aktiv().unwrap();
        self.z.bearbeitung(auswahl, &self.aktuell()).licht
    }
}

fn zeit(ms: u64) -> Zeit {
    let uhr = chrono::NaiveDate::from_ymd_opt(2026, 7, 1).unwrap();
    Zeit {
        ms,
        uhr: uhr.and_hms_opt(12, 0, 0).unwrap(),
    }
}

fn foto(ordner: &Path, name: &str, breite: u32, hoehe: u32) {
    let bild = image::RgbImage::from_fn(breite, hoehe, |x, y| {
        image::Rgb([(x / 9) as u8, (y / 7) as u8, 90])
    });
    bild.save(ordner.join(name)).unwrap();
}

fn dateien(ordner: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut alle = BTreeMap::new();
    for eintrag in fs::read_dir(ordner).into_iter().flatten() {
        let pfad = eintrag.unwrap().path();
        // Die alte Fassung liegt danach im Papierkorb des Zielordners
        if pfad.ends_with(".papierkorb") {
            continue;
        }
        if pfad.is_dir() {
            alle.extend(dateien(&pfad));
        } else if pfad.extension().is_some_and(|e| e == "jpg") {
            alle.insert(pfad.clone(), fs::read(&pfad).unwrap_or_default());
        }
    }
    alle
}

/// Vom Ziehen am Regler, bis das Foto in Anzeigegröße neu zu sehen ist.
#[test]
fn regler_wirkt_sofort_auf_das_grosse_foto() {
    let ort = tempfile::tempdir().unwrap();
    let fotos = ort.path().join("Meer");
    fs::create_dir(&fotos).unwrap();
    foto(&fotos, "a.jpg", 3000, 2000);
    let mut p = Probe::neu(ort.path(), &fotos);
    p.bild(vec![]);
    let bahn = p.ctx.read_response(Id::unique(("teil", "hell"))).unwrap();
    let bahn = bahn.rect;
    let bei = |i: usize| pos2(bahn.center().x + 5.0 + 2.0 * i as f32, bahn.center().y);
    p.bild(vec![Event::PointerMoved(bei(0))]);
    p.bild(vec![Event::PointerButton {
        pos: bei(0),
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    }]);
    p.bis("erstes Bild mit Licht", Probe::frisch);
    let groesse = p.bilder.holen(&p.aktuell(), Fassung::Bearbeitet).unwrap();
    assert_eq!(groesse.size.x, 2048.0, "in Anzeigegröße gerechnet");

    let mut zeiten: Vec<f64> = (1..=30)
        .map(|i| {
            let vorher = p.licht();
            let beginn = Instant::now();
            p.bild(vec![Event::PointerMoved(bei(i))]);
            assert_ne!(p.licht(), vorher);
            while !p.frisch() {
                assert!(beginn.elapsed() < Duration::from_secs(10));
                std::thread::sleep(Duration::from_millis(1));
                p.bild(vec![]);
            }
            beginn.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    zeiten.sort_by(f64::total_cmp);
    let mitte = zeiten[zeiten.len() / 2];
    println!(
        "Regler bis neues Bild: {mitte:.1} ms, höchstens {:.1} ms",
        zeiten[29]
    );
    // Ohne Optimierung zählt nur, dass nichts stockt
    let grenze = if cfg!(debug_assertions) { 250.0 } else { 16.0 };
    assert!(mitte <= grenze, "{mitte:.1} ms");
}

/// Was schon gespeichert ist, wird nach dem Übertragen neu geschrieben und mit „Rückgängig“ wieder
/// wie vorher. Die Originale bleiben, wie sie sind.
#[test]
fn uebertragenes_licht_kommt_in_den_fertigen_bildern_an() {
    let ort = tempfile::tempdir().unwrap();
    let fotos = ort.path().join("Meer");
    fs::create_dir(&fotos).unwrap();
    for name in ["a.jpg", "b.jpg", "c.jpg"] {
        foto(&fotos, name, 900, 600);
    }
    let originale = dateien(&fotos);
    let ziel = ort.path().join("Fertig");
    let mut p = Probe::neu(ort.path(), &fotos);
    p.los(Befehl::Entscheiden(Entscheidung::Ja));
    p.los(Befehl::Entscheiden(Entscheidung::Ja));
    p.bis("zwei fertige Bilder", |_| {
        let da = dateien(&ziel);
        da.len() == 2 && da.values().all(|d| d.ends_with(&[0xff, 0xd9]))
    });
    let vorher = dateien(&ziel);

    if p.z.werkzeug != Some(Werkzeug::Anpassen) {
        p.los(Befehl::WerkzeugOeffnen(Werkzeug::Anpassen));
    }
    p.los(Befehl::LichtSetzen(Licht {
        hell: 40,
        ..Licht::default()
    }));
    p.los(Befehl::LichtAufOrdner);
    p.bis("neu geschrieben", |_| {
        let jetzt = dateien(&ziel);
        jetzt.keys().eq(vorher.keys())
            && jetzt
                .iter()
                .all(|(pfad, d)| *d != vorher[pfad] && d.ends_with(&[0xff, 0xd9]))
    });
    for pfad in vorher.keys() {
        let mittel = |daten: &[u8]| {
            let bild = image::load_from_memory(daten).unwrap().into_rgb8();
            let summe: u64 = bild.as_raw().iter().map(|w| u64::from(*w)).sum();
            summe / bild.as_raw().len() as u64
        };
        let (alt, neu) = (mittel(&vorher[pfad]), mittel(&fs::read(pfad).unwrap()));
        assert!(neu > alt + 10, "heller: {alt} → {neu}");
    }

    p.los(Befehl::Rueckgaengig);
    p.bis("wieder wie vorher", |_| dateien(&ziel) == vorher);
    assert_eq!(dateien(&fotos), originale);
}

/// Durch die Leiste und mit Tasten, wie im echten Programm: öffnen, regeln, vergleichen, Ja.
#[test]
fn licht_aus_der_leiste_kommt_in_die_datei_und_bleibt_bei_zurueck() {
    let mut t = programm::Test::mit_messfotos("c31");
    let originale = t.originale();
    let bearbeitet = t.bearbeitung();
    let ohne = t.ja_ergibt(None);
    t.ja_zuruecknehmen(&bearbeitet);

    t.klick("Anpassen");
    assert_eq!(t.z().werkzeug, Some(Werkzeug::Anpassen));
    t.regler("hell", Key::ArrowRight, 30);
    t.regler("sat", Key::End, 1);
    t.schuss("licht");
    // „Vorher“ ist nur zum Ansehen, die Datei zeigt trotzdem die Bearbeitung.
    t.klick("Vorher");
    assert!(t.z().original);
    t.schuss("vorher");
    let bearbeitet = t.bearbeitung();
    assert_eq!(
        (bearbeitet.licht.hell, bearbeitet.licht.saettigung),
        (30, 50)
    );

    t.neu_starten();
    assert_eq!(t.bearbeitung(), bearbeitet);
    let hell = t.ja_ergibt(Some(&ohne));
    assert_eq!(hell.dimensions(), ohne.dimensions());
    let mittel = |bild: &image::RgbImage| {
        let summe: u64 = bild.as_raw().iter().map(|w| u64::from(*w)).sum();
        summe / bild.as_raw().len() as u64
    };
    assert!(mittel(&hell) > mittel(&ohne) + 10);
    // Mitten im roten Teil: mehr Sättigung zieht Rot und Grün weiter auseinander.
    let abstand = |bild: &image::RgbImage| {
        let (b, h) = bild.dimensions();
        let image::Rgb([r, g, _]) = *bild.get_pixel(b * 3 / 5, h / 3);
        i32::from(r) - i32::from(g)
    };
    assert!(abstand(&hell) > abstand(&ohne) + 10);

    // Zurück nimmt nur das Ja zurück, auch nach einem Neustart.
    t.neu_starten();
    t.ja_zuruecknehmen(&bearbeitet);
    // Auf den ganzen Ordner und mit einem Schritt wieder zurück, dieses Foto behält sein Licht.
    t.taste(Key::L);
    let alle_hell = |t: &programm::Test| {
        let a = t.a();
        let fotos = t.z().fotos(a);
        fotos
            .iter()
            .filter(|f| t.z().bearbeitung(a, &f.id).licht == bearbeitet.licht)
            .count()
    };
    assert_eq!(alle_hell(&t), 1);
    t.klick("Auf ganzen Ordner");
    assert_eq!(alle_hell(&t), 3);
    t.klick("undo");
    assert_eq!(alle_hell(&t), 1);
    assert_eq!(t.bearbeitung(), bearbeitet);
    // Zurückgesetzt entsteht wieder genau die Datei vom Anfang.
    t.klick("zurueck");
    assert_eq!(t.ja_ergibt(Some(&hell)), ohne);
    assert_eq!(t.originale(), originale);
}
