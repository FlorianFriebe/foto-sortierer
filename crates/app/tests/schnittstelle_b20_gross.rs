//! Große Vorschau auf der Ordnerkachel mit echten Fotos und den echten Arbeitern.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen
#![allow(clippy::disallowed_methods)] // legt Testdateien an

use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};

use ablage::{orte::Orte, stand::Ablage};
use eframe::egui::{
    self, Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, TextureId, vec2,
};
use foto_sortierer_app::{
    arbeiter::{Arbeiter, werkstatt::Echt},
    auftraege::foto::Anzeige,
};
use kern::{
    befehl::Befehl,
    einstellungen::Uebergaenge,
    zustand::{Zeit, Zustand},
};
use oberflaeche::{
    bilder::{Bilder, Fassung},
    kennung,
    rahmen::Fenster,
};

struct Probe {
    ctx: Context,
    fenster: Fenster,
    bilder: Bilder,
    anzeige: Anzeige,
    arbeiter: Arbeiter,
    z: Zustand,
    ms: u64,
    /// was im letzten Bild wirklich gezeichnet wurde, und wo
    gemalt: Vec<(TextureId, Rect)>,
}

impl Probe {
    fn neu(ort: &Path, fotos: &Path) -> Self {
        let ctx = Context::default();
        oberflaeche::einrichten(&ctx, Default::default());
        kennung::aufzeichnen(&ctx);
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
            ms: 0,
            gemalt: vec![],
        };
        p.los(Befehl::NeueAuswahl);
        p.los(Befehl::OrdnerHinzufuegen(vec![fotos.to_owned()]));
        p.bis("Ordner und Maße", |p| {
            let mut fotos = p.z.bestand.values().flatten().peekable();
            fotos.peek().is_some() && fotos.all(|f| f.breite > 0)
        });
        p
    }

    fn los(&mut self, befehl: Befehl) {
        self.arbeiter.befehl(&mut self.z, befehl, zeit(self.ms));
    }

    /// Ein Bild wie in `programm.rs`.
    fn bild(&mut self, events: Vec<Event>) {
        self.ms += 16;
        self.arbeiter.verarbeiten(&mut self.z, zeit(self.ms));
        self.anzeige
            .vorbereiten(&self.ctx, &self.z, &self.arbeiter, &mut self.bilder);
        let eingabe = RawInput {
            time: Some(self.ms as f64 / 1000.0),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 768.0))),
            events,
            ..Default::default()
        };
        let mut befehle = vec![];
        let mut aus = self.ctx.run_ui(eingabe, |ui| {
            befehle = self.fenster.zeichnen(ui, &self.z, &self.bilder);
        });
        aus.textures_delta.clear();
        self.gemalt = self
            .ctx
            .tessellate(aus.shapes, aus.pixels_per_point)
            .into_iter()
            .filter_map(|teil| match teil.primitive {
                egui::epaint::Primitive::Mesh(netz) => Some((netz.texture_id, netz.calc_bounds())),
                _ => None,
            })
            .collect();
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
            assert!(beginn.elapsed() < Duration::from_secs(20), "{was}");
            self.bild(vec![]);
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Hält die rechte Maustaste auf der ersten Kachel.
    fn halten(&mut self) {
        let teile = kennung::aufgezeichnet(&self.ctx);
        let kachel = teile.iter().find(|m| m.teil == "ordner:0").unwrap();
        let pos = kachel.lage.center();
        self.bild(vec![Event::PointerMoved(pos)]);
        self.bild(vec![Event::PointerButton {
            pos,
            button: PointerButton::Secondary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }]);
    }

    fn rad(&mut self) {
        self.bild(vec![Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: vec2(0.0, -1.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Modifiers::NONE,
        }]);
    }

    /// Wo das Foto in dieser Fassung groß zu sehen ist. Der Fächer auf der Kachel zählt nicht.
    fn gross(&self, name: &str, fassung: Fassung) -> Option<Rect> {
        let foto = self.z.bestand.values().flatten().find(|f| f.name == name);
        let id = &foto.unwrap().id;
        if !self.bilder.da(id, fassung) {
            return None;
        }
        let bild = self.bilder.holen(id, fassung)?.id;
        let mut gemalt = self.gemalt.iter();
        let hier = gemalt.find(|(t, lage)| *t == bild && lage.height() > 500.0);
        hier.map(|(_, lage)| *lage)
    }
}

fn zeit(ms: u64) -> Zeit {
    let uhr = chrono::NaiveDate::from_ymd_opt(2026, 7, 1).unwrap();
    Zeit {
        ms,
        uhr: uhr.and_hms_opt(12, 0, 0).unwrap(),
    }
}

/// Die Form lässt sich mit 360 Pixeln nicht genau treffen.
fn foto(ordner: &Path, name: &str) {
    let bild = image::RgbImage::from_fn(1501, 1003, |x, y| image::Rgb([x as u8, y as u8, 90]));
    bild.save(ordner.join(name)).unwrap();
}

#[test]
fn vorschau_wird_scharf_ohne_zu_springen() {
    let ort = tempfile::tempdir().unwrap();
    let fotos = ort.path().join("Meer");
    fs::create_dir(&fotos).unwrap();
    for name in ["a.jpg", "b.jpg", "c.jpg", "d.jpg", "e.jpg"] {
        foto(&fotos, name);
    }
    let vorher = fs::read(fotos.join("a.jpg")).unwrap();
    let mut p = Probe::neu(ort.path(), &fotos);
    p.bis("Vorschaubild", |p| {
        let a = p.z.bestand.values().flatten().next().unwrap();
        p.bilder.da(&a.id, Fassung::Klein)
    });
    p.halten();
    // Zuerst steht das Vorschaubild
    p.bis("Vorschau offen", |p| p.gross("a", Fassung::Klein).is_some());
    let lage = p.gross("a", Fassung::Klein);
    p.bis("a scharf", |p| p.gross("a", Fassung::Original).is_some());
    assert_eq!(p.gross("a", Fassung::Original), lage, "springt");
    // Weit über die geladenen Nachbarn hinaus
    for _ in 0..3 {
        p.rad();
    }
    p.bis("d scharf", |p| p.gross("d", Fassung::Original).is_some());
    assert_eq!(p.gross("d", Fassung::Original), lage, "springt");
    assert!(p.arbeiter.fotos().count() <= 4, "Speicher bleibt begrenzt");
    assert_eq!(fs::read(fotos.join("a.jpg")).unwrap(), vorher);
}

#[test]
fn laesst_sich_das_foto_nicht_laden_bleibt_das_vorschaubild() {
    let ort = tempfile::tempdir().unwrap();
    let fotos = ort.path().join("Meer");
    fs::create_dir(&fotos).unwrap();
    foto(&fotos, "a.jpg");
    let mut p = Probe::neu(ort.path(), &fotos);
    let id = p.z.bestand.values().flatten().next().unwrap().id.clone();
    p.bis("Vorschaubild", |p| p.bilder.da(&id, Fassung::Klein));
    fs::write(fotos.join("a.jpg"), "kaputt").unwrap();
    p.halten();
    p.bis("Fehler", |p| p.bilder.fehler(&id).is_some());
    for _ in 0..5 {
        p.bild(vec![]);
        assert!(p.gross("a", Fassung::Klein).is_some());
    }
}
