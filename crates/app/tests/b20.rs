//! Ordnerseite mit echten Bildern, Maus, Tastatur und Explorer-Ereignissen.
#![allow(clippy::unwrap_used)]

use std::{
    fs,
    path::{Path, PathBuf},
};

use eframe::egui::{
    self, Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2,
};
use kern::{
    anwenden::anwenden,
    auswahl::{Auswahl, Entscheidung},
    befehl::{Auftrag, Befehl, Hinweis, Meldung},
    einstellungen::{Einstellungen, Uebergaenge},
    zustand::{Ansicht, Zeit, Zustand},
};
use oberflaeche::{
    bilder::{Bilder, Fassung},
    kennung,
    rahmen::Fenster,
};

fn foto(ordner: &Path, name: &str) -> PathBuf {
    fs::create_dir_all(ordner).unwrap();
    let pfad = ordner.join(name);
    image::RgbImage::new(30, 20).save(&pfad).unwrap();
    pfad
}

#[derive(Debug)]
struct Gezogen(PathBuf);

impl egui::DroppedFile for Gezogen {
    fn path(&self) -> &Path {
        &self.0
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        fs::read(&self.0).map_err(|e| e.to_string())
    }
}

struct Probe {
    ctx: Context,
    fenster: Fenster,
    bilder: Bilder,
    z: Zustand,
    zeit: f64,
    auftraege: Vec<Auftrag>,
    namen: std::collections::HashMap<String, String>,
}

impl Probe {
    fn neu() -> Self {
        let ctx = Context::default();
        ctx.enable_accesskit();
        oberflaeche::einrichten(&ctx, Default::default());
        kennung::aufzeichnen(&ctx);
        let mut einstellungen = Einstellungen {
            einfuehrung_gesehen: true,
            // Ohne Zielordner beginnt kein Aussuchen.
            zielordner: "D:\\Bilderrahmen".into(),
            ..Default::default()
        };
        einstellungen.aussehen.uebergaenge = Uebergaenge::Aus;
        let jetzt = Zeit {
            ms: 0,
            uhr: chrono::Local::now().naive_local(),
        };
        let mut p = Self {
            ctx,
            fenster: Fenster::neu(false),
            bilder: Bilder::default(),
            z: Zustand::neu(einstellungen, vec![], jetzt),
            zeit: 0.0,
            auftraege: vec![],
            namen: Default::default(),
        };
        p.befehl(Befehl::NeueAuswahl);
        p.warten();
        p
    }

    fn a(&self) -> &Auswahl {
        self.z.aktiv().unwrap()
    }

    // Die Suche synchron ausführen. Kein Windows-Dialog im Test.
    fn befehl(&mut self, b: Befehl) {
        let jetzt = self.z.jetzt;
        for auftrag in anwenden(&mut self.z, b, jetzt) {
            if let Auftrag::OrdnerKlaeren(pfade) = auftrag {
                let klaeren = |pfad: PathBuf| {
                    let ordner = ablage::suche::gemeinter_ordner(&pfad).to_owned();
                    (pfad, ordner)
                };
                let geklaert = pfade.into_iter().map(klaeren).collect();
                self.befehl(Befehl::Gemeldet(Meldung::OrdnerGeklaert(geklaert)));
            } else if let Auftrag::OrdnerLesen { pfad, neu_fuer } = auftrag {
                let fund = ablage::suche::ordner_lesen(&pfad, &[], &mut || true).unwrap();
                self.befehl(Befehl::Gemeldet(Meldung::OrdnerGelesen {
                    ordner: fund.ordner.to_string_lossy().into_owned(),
                    fotos: fund.fotos,
                    neu_fuer,
                }));
            } else {
                self.auftraege.push(auftrag);
            }
        }
    }

    fn bild(&mut self, mut eingabe: RawInput) {
        self.zeit += 0.02;
        eingabe.time = Some(self.zeit);
        eingabe.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 768.0)));
        let mut befehle = vec![];
        let mut ausgabe = self.ctx.run_ui(eingabe, |ui| {
            befehle = self.fenster.zeichnen(ui, &self.z, &self.bilder);
        });
        ausgabe.textures_delta.clear();
        self.namen = ausgabe
            .platform_output
            .accesskit_update
            .unwrap()
            .nodes
            .into_iter()
            .filter_map(|(_, node)| Some((node.author_id()?.to_owned(), node.label()?.to_owned())))
            .collect();
        for b in befehle {
            self.befehl(b);
        }
        for (id, art) in self.bilder.gebraucht() {
            if art == Fassung::Klein && !self.bilder.da(&id, art) {
                let bild = image::open(&self.z.foto(&id).unwrap().pfad)
                    .unwrap()
                    .to_rgb8();
                let daten = egui::ColorImage::from_rgb(
                    [bild.width() as usize, bild.height() as usize],
                    bild.as_raw(),
                );
                self.bilder.setzen(&self.ctx, &id, art, daten);
            }
        }
    }

    fn warten(&mut self) {
        for _ in 0..3 {
            self.bild(Default::default());
        }
    }

    fn ereignis(&mut self, e: Event) {
        self.bild(RawInput {
            events: vec![e],
            ..Default::default()
        });
    }

    fn ziehen(&mut self, pfade: &[&Path]) {
        self.bild(RawInput {
            hovered_files: pfade
                .iter()
                .map(|p| egui::HoveredFile {
                    path: Some(p.to_path_buf()),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        });
        assert!(self.sichtbar("Hier loslassen"));
        self.bild(RawInput {
            dropped_files: pfade
                .iter()
                .map(|p| std::sync::Arc::new(Gezogen(p.to_path_buf())) as egui::DroppedFileHandle)
                .collect(),
            ..Default::default()
        });
        self.warten();
    }

    fn sichtbar(&self, text: &str) -> bool {
        kennung::aufgezeichnet(&self.ctx)
            .iter()
            .any(|m| m.text.as_ref().is_some_and(|t| t.text == text))
    }

    fn mitte(&self, name: &str) -> Pos2 {
        kennung::aufgezeichnet(&self.ctx)
            .iter()
            .find(|m| m.teil == name || m.text.as_ref().is_some_and(|t| t.text == name))
            .unwrap_or_else(|| panic!("{name} fehlt"))
            .lage
            .center()
    }

    fn maus(&mut self, pos: Pos2, button: PointerButton, pressed: bool) {
        self.ereignis(Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }

    fn klick(&mut self, name: &str, button: PointerButton) {
        let pos = self.mitte(name);
        self.ereignis(Event::PointerMoved(pos));
        self.maus(pos, button, true);
        self.maus(pos, button, false);
        self.warten();
    }

    fn taste(&mut self, key: Key) {
        for pressed in [true, false] {
            self.ereignis(Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            });
        }
        self.warten();
    }
}

#[test]
fn ablegen_auswaehlen_entfernen_und_mit_enter_starten() {
    use PointerButton::Primary;
    let ort = tempfile::tempdir().unwrap();
    let leer = ort.path().join("Leer");
    fs::create_dir(&leer).unwrap();
    let meer = ort.path().join("Meer");
    let strand = meer.join("Strand");
    let berge = ort.path().join("Berge");
    let bild = foto(&meer, "a.jpg");
    let unten = foto(&strand, "b.png");
    let oben = foto(&berge, "c.jpg");
    let original = fs::read(&unten).unwrap();
    let mut p = Probe::neu();
    assert_eq!(p.namen["pop:dazu"], "Ordner hinzufügen");
    assert_eq!(p.namen["los"], "Aussuchen starten");
    p.taste(Key::Enter);
    p.klick("los", Primary);
    assert_eq!(p.z.ansicht, Ansicht::Ordner);
    assert!(!p.auftraege.contains(&Auftrag::Hinweis(Hinweis::KeineFotos)));
    p.klick("pop:dazu", Primary);
    assert!(p.auftraege.contains(&Auftrag::OrdnerSuchen));
    p.ziehen(&[&leer]);
    assert!(
        p.auftraege
            .contains(&Auftrag::Hinweis(Hinweis::OrdnerOhneFotos("Leer".into())))
    );
    assert!(p.a().ordner.is_empty());
    p.ziehen(&[&bild, &berge]);
    assert!(p.namen["ordner:0"].contains("Meer"));
    assert_eq!(p.namen["oweg:1"], "Berge aus der Liste nehmen");
    assert_eq!(p.z.fotos(p.a()).len(), 3);
    assert!(p.sichtbar("2 Ordner, 3 Fotos"));
    p.ziehen(&[&meer, &strand]);
    assert!(
        p.auftraege
            .contains(&Auftrag::Hinweis(Hinweis::OrdnerSchonDa("Meer".into())))
    );
    assert_eq!(p.z.fotos(p.a()).len(), 3);
    assert!(p.sichtbar("3 Ordner, 3 Fotos"));
    p.klick("oweg:2", Primary);
    assert_eq!(p.a().ordner.len(), 2);
    p.klick("ordner:0", Primary);
    assert!(p.sichtbar("1 Ordner, 1 Foto"));
    assert_eq!(p.z.fotos(p.a())[0].pfad, oben);
    p.zeit += 0.6;
    p.klick("ordner:0", Primary);
    assert!(p.sichtbar("2 Ordner, 3 Fotos"));
    p.taste(Key::Enter);
    assert_eq!(p.z.ansicht, Ansicht::Aussuchen);
    assert_eq!(p.z.fotos(p.a()).len(), 3);
    assert_eq!(fs::read(unten).unwrap(), original);
}

#[test]
fn zeitraum_und_lage_begrenzen_die_summe_und_den_start() {
    use kern::auswahl::{Sammeln, ZeitraumArt};
    let ort = tempfile::tempdir().unwrap();
    foto(ort.path(), "a.jpg");
    let mut p = Probe::neu();
    p.ziehen(&[ort.path()]);
    // Welche Lage ein Foto hat, steht erst mit den Maßen fest.
    let mut info = p.z.fotos(p.a())[0].clone();
    (info.breite, info.hoehe) = image::image_dimensions(&info.pfad).unwrap();
    p.befehl(Befehl::Gemeldet(Meldung::FotoAusgewertet(info)));
    let alle = p.a().zeitraum;
    let mut frueher = alle;
    frueher.art = ZeitraumArt::Jahr;
    frueher.jahr = 2000;
    p.befehl(Befehl::ZeitraumSetzen(frueher));
    p.warten();
    assert!(p.sichtbar("1 Ordner, 0 Fotos im Zeitraum"));
    p.taste(Key::Enter);
    assert_eq!(p.z.ansicht, Ansicht::Ordner);
    p.befehl(Befehl::ZeitraumSetzen(alle));
    p.befehl(Befehl::SammelnSetzen(Sammeln::Hochkant));
    p.warten();
    assert!(p.sichtbar("1 Ordner, 0 Fotos, nur hochkant"));
    p.befehl(Befehl::SammelnSetzen(Sammeln::Quer));
    p.warten();
    assert!(p.sichtbar("1 Ordner, 1 Foto, nur quer"));
    p.taste(Key::Enter);
    assert_eq!(p.z.ansicht, Ansicht::Aussuchen);
}

#[test]
fn doppelklick_und_menue_starten_nur_diesen_ordner() {
    use PointerButton::{Primary, Secondary};
    let ort = tempfile::tempdir().unwrap();
    let a = ort.path().join("A");
    let b = ort.path().join("B");
    foto(&a, "erstes.jpg");
    let zweites = foto(&b, "zweites.jpg");
    for menue in [false, true] {
        let mut p = Probe::neu();
        p.ziehen(&[&a, &b]);
        if menue {
            p.klick("ordner:1", Secondary);
            p.klick("Nur diesen Ordner starten", Primary);
        } else {
            p.klick("ordner:1", Primary);
            p.klick("ordner:1", Primary);
        }
        assert_eq!(p.z.ansicht, Ansicht::Aussuchen);
        assert_eq!(p.z.fotos(p.a()).len(), 1);
        assert_eq!(p.z.foto(p.z.aktuell().unwrap()).unwrap().pfad, zweites);
    }
}

#[test]
fn menue_oeffnet_neins_und_laesst_fertige_bilder_bis_zur_entscheidung() {
    use PointerButton::{Primary, Secondary};
    let ort = tempfile::tempdir().unwrap();
    foto(ort.path(), "a.jpg");
    foto(ort.path(), "b.jpg");
    let mut p = Probe::neu();
    p.ziehen(&[ort.path()]);
    p.klick("los", Primary);
    let ja = p.z.aktuell().unwrap().clone();
    p.befehl(Befehl::Entscheiden(Entscheidung::Ja));
    let nein = p.z.aktuell().unwrap().clone();
    p.befehl(Befehl::Entscheiden(Entscheidung::Nein));
    p.befehl(Befehl::AnsichtOeffnen(Ansicht::Ordner));
    p.warten();
    p.klick("ordner:0", Secondary);
    for teil in ["ordner-fotos", "nur", "neins", "vorn", "entfernen"] {
        assert!(!p.namen[teil].is_empty());
    }
    p.klick("Neins noch einmal zeigen", Primary);
    assert_eq!(p.a().entscheidung(&nein), None);
    assert_eq!(p.a().entscheidung(&ja), Some(Entscheidung::Ja));
    assert!(
        p.auftraege
            .contains(&Auftrag::Hinweis(Hinweis::WiederOffen(1)))
    );
    p.klick("ordner:0", Secondary);
    p.klick("Ganz von vorn", Primary);
    assert_eq!(p.a().entscheidung(&ja), None);
    assert!(p.a().fotos[&ja].bleibt);
    p.klick("los", Primary);
    p.befehl(Befehl::FotoZeigen(ja.clone()));
    p.befehl(Befehl::Entscheiden(Entscheidung::Nein));
    assert_eq!(p.a().entscheidung(&ja), Some(Entscheidung::Nein));
    assert!(!p.a().fotos[&ja].bleibt);
}

#[test]
fn halten_blaettern_loslassen_und_menutaste() {
    use PointerButton::Secondary;
    let ort = tempfile::tempdir().unwrap();
    foto(ort.path(), "a.jpg");
    foto(ort.path(), "b.jpg");
    let mut p = Probe::neu();
    p.ziehen(&[ort.path()]);
    let pos = p.mitte("ordner:0");
    p.ereignis(Event::PointerMoved(pos));
    p.maus(pos, Secondary, true);
    p.zeit += 0.6;
    p.warten();
    assert!(p.sichtbar("a"));
    assert_eq!(p.namen["ordner-foto"], "a");
    assert!(
        kennung::aufgezeichnet(&p.ctx)
            .iter()
            .any(|m| m.teil == "foto" && m.lage.width() > 900.0 && m.lage.height() > 600.0)
    );
    p.ereignis(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: vec2(0.0, -1.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    });
    p.warten();
    assert!(p.sichtbar("b"));
    p.maus(pos, Secondary, false);
    p.warten();
    assert!(!p.sichtbar("b") && !p.sichtbar("Fotos ansehen"));
    p.taste(Key::Tab);
    p.taste(Key::Tab);
    p.taste(Key::Menu);
    assert!(p.sichtbar("Fotos ansehen"));
    p.taste(Key::Enter);
    assert!(p.sichtbar("a"));
    p.taste(Key::ArrowRight);
    assert!(p.sichtbar("b"));
    p.taste(Key::Escape);
    assert!(!p.sichtbar("b"));
    assert_eq!(p.z.ansicht, Ansicht::Ordner);
}
