//! Entscheiden, Rückgängig und Gesten im ganzen Fenster, mit echter Zeit und ohne Grafik.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

#[path = "referenz/beispiel.rs"]
#[expect(dead_code, reason = "die Referenzprüfung braucht mehr davon")]
mod beispiel;

use std::time::Instant;

use egui::{
    Color32, ColorImage, Context, Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit,
    PointerButton, Pos2, RawInput, Rect, TouchPhase, pos2, vec2,
};
use kern::{
    anwenden,
    auswahl::{
        Auswahl, Entscheidung,
        Entscheidung::{Ja, Nein},
        FotoId,
    },
    befehl::Befehl,
    einstellungen::JaWeg,
    zustand::{Ansicht, Werkzeug, Zeit, Zustand},
};
use oberflaeche::{
    ansicht::aussuchen::karte,
    bilder::{Bilder, Fassung},
    kennung::{aufgezeichnet, aufzeichnen},
    rahmen::Fenster,
};

const GROESSE: Rect = Rect {
    min: Pos2::ZERO,
    max: Pos2 {
        x: 1280.0,
        y: 768.0,
    },
};
/// Auf dem Foto
const MITTE: Pos2 = pos2(640.0, 330.0);

struct Programm {
    ctx: Context,
    fenster: Fenster,
    z: Zustand,
    bilder: Bilder,
    ms: f64,
}

impl Programm {
    fn neu(zustand: &str) -> Self {
        let ctx = Context::default();
        oberflaeche::einrichten(&ctx, Default::default());
        aufzeichnen(&ctx);
        let mut p = Self {
            bilder: beispiel::bilder(&ctx),
            fenster: Fenster::neu(true),
            z: beispiel::ausgang(zustand).unwrap().zustand,
            ctx,
            ms: 0.0,
        };
        p.bild(0.0, vec![Event::PointerMoved(MITTE)]);
        p.bild(16.0, vec![]);
        p
    }

    /// Mehr Fotos, als das Beispiel hat, damit lange genug entschieden werden kann.
    fn mit_vielen() -> Self {
        let mut p = Self::neu("aussuchen");
        for fotos in p.z.bestand.values_mut() {
            let mehr: Vec<_> = (0..12)
                .map(|i| {
                    let mut foto = fotos[0].clone();
                    foto.name = format!("{} {i}", foto.name);
                    foto.id = FotoId::neu(&format!("{}-{i}", foto.pfad.display()), i, 0);
                    let bild = ColorImage::filled([36, 24], Color32::GRAY);
                    p.bilder.setzen(&p.ctx, &foto.id, Fassung::Klein, bild);
                    foto
                })
                .collect();
            fotos.extend(mehr);
        }
        p
    }

    /// Ein Bild, so viele Millisekunden nach dem vorigen. Gibt zurück, wie lange es dauerte.
    fn bild(&mut self, nach: f64, events: Vec<Event>) -> f64 {
        self.ms += nach;
        let eingabe = RawInput {
            screen_rect: Some(GROESSE),
            time: Some(self.ms / 1000.0),
            events,
            ..Default::default()
        };
        let (fenster, z, bilder) = (&mut self.fenster, &self.z, &self.bilder);
        let mut befehle = Vec::new();
        let beginn = Instant::now();
        let mut aus = self.ctx.run_ui(eingabe, |ui| {
            befehle.extend(fenster.zeichnen(ui, z, bilder));
        });
        let netz = self.ctx.tessellate(aus.shapes, aus.pixels_per_point);
        let dauer = beginn.elapsed().as_secs_f64() * 1000.0;
        assert!(!netz.is_empty());
        aus.textures_delta.clear();
        for befehl in befehle {
            self.tun(befehl);
        }
        dauer
    }

    fn tun(&mut self, befehl: Befehl) {
        let zeit = Zeit {
            ms: self.ms as u64,
            ..self.z.jetzt
        };
        drop(anwenden(&mut self.z, befehl, zeit));
    }

    fn auswahl(&self) -> &Auswahl {
        self.z.aktiv().unwrap()
    }

    fn aktuell(&self) -> FotoId {
        self.z.aktuell().unwrap().clone()
    }

    /// Was im Verlauf steht, älteste zuerst.
    fn entschieden(&self) -> Vec<Entscheidung> {
        use kern::verlauf::Schritt;
        let auswahl = self.auswahl();
        auswahl
            .verlauf
            .iter()
            .filter_map(|s| match s {
                Schritt::Entschieden { vorher, .. } => auswahl.entscheidung(&vorher.foto),
                _ => None,
            })
            .collect()
    }

    fn lage(&self, teil: &str) -> Option<Rect> {
        let teile = aufgezeichnet(&self.ctx);
        teile.iter().find(|m| m.teil == teil).map(|m| m.lage)
    }

    /// Wartet, bis sich nichts mehr bewegt.
    fn ruhen(&mut self) {
        for _ in 0..120 {
            self.bild(16.0, vec![]);
        }
    }
}

fn taste(key: Key, modifiers: Modifiers) -> Vec<Event> {
    [true, false]
        .map(|pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        })
        .into()
}

fn knopf(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// Bunte Folge, damit ein vertauschtes oder verlorenes Ja auffällt.
fn folge() -> Vec<Entscheidung> {
    (0..20)
        .map(|i| if i % 3 == 0 || i % 7 == 2 { Nein } else { Ja })
        .collect()
}

fn pfeil(e: Entscheidung) -> Key {
    match e {
        Ja => Key::ArrowRight,
        Nein => Key::ArrowLeft,
    }
}

#[test]
fn zwanzig_tasten_in_zwei_sekunden_gehen_nicht_verloren() {
    for ja_weg in [JaWeg::NachRechts, JaWeg::ZurAuswahl] {
        let mut p = Programm::mit_vielen();
        p.z.einstellungen.bedienung.ja_weg = ja_weg;
        let vorher = p.entschieden().len();
        for (i, e) in folge().into_iter().enumerate() {
            p.bild(8.0, taste(pfeil(e), Modifiers::NONE));
            // dazwischen Bilder, mal mehr, mal weniger
            for _ in 0..(i % 5) {
                p.bild(16.0, vec![]);
            }
        }
        assert!(p.ms < 2_000.0);
        assert_eq!(p.entschieden()[vorher..], folge());
    }
}

#[test]
fn mehrere_eingaben_in_einem_bild_zaehlen_alle() {
    let mut p = Programm::mit_vielen();
    let vorher = p.entschieden().len();
    let alle = folge()
        .into_iter()
        .flat_map(|e| taste(pfeil(e), Modifiers::NONE))
        .collect();
    p.bild(16.0, alle);
    assert_eq!(p.entschieden()[vorher..], folge());
}

#[test]
fn schnelles_ziehen_mit_der_maus_entscheidet_jedes_mal() {
    let mut p = Programm::mit_vielen();
    let vorher = p.entschieden().len();
    for e in folge() {
        let seite = if e == Ja { 1.0 } else { -1.0 };
        p.bild(8.0, vec![Event::PointerMoved(MITTE), knopf(MITTE, true)]);
        for schritt in 1..=6 {
            let hier = MITTE + vec2(seite * 25.0 * schritt as f32, 0.0);
            p.bild(12.0, vec![Event::PointerMoved(hier)]);
        }
        p.bild(8.0, vec![knopf(MITTE + vec2(seite * 150.0, 0.0), false)]);
    }
    assert_eq!(p.entschieden()[vorher..], folge());
}

#[test]
fn rueckgaengig_ueber_zwanzig_schritte_und_nach_neustart() {
    let mut p = Programm::mit_vielen();
    let mut weg = Vec::new();
    for e in folge() {
        weg.push(p.aktuell());
        p.bild(40.0, taste(pfeil(e), Modifiers::NONE));
    }
    let strg_z = || taste(Key::Z, Modifiers::COMMAND);
    for soll in weg.drain(10..).rev().collect::<Vec<_>>() {
        p.bild(40.0, strg_z());
        assert_eq!(p.aktuell(), soll);
        assert_eq!(p.auswahl().entscheidung(&soll), None);
    }

    // Neustart: Was gesichert wurde, reicht für den Rest
    let gesichert = serde_json::to_string(p.auswahl()).unwrap();
    let auswahl: Auswahl = serde_json::from_str(&gesichert).unwrap();
    let mut neu = Programm::mit_vielen();
    let kennung = auswahl.id.clone();
    neu.z.auswahlen = vec![auswahl];
    neu.tun(Befehl::Startseite);
    neu.tun(Befehl::Weitermachen(kennung));
    assert_eq!(neu.z.ansicht, Ansicht::Aussuchen);
    neu.bild(16.0, vec![]);
    for soll in weg.into_iter().rev() {
        neu.bild(40.0, strg_z());
        assert_eq!(neu.aktuell(), soll);
    }
}

#[test]
fn zurueckgeholtes_foto_fliegt_an_seinen_platz() {
    let mut p = Programm::neu("aussuchen");
    p.ruhen();
    let platz = p.lage("karte").unwrap();
    p.bild(16.0, taste(Key::ArrowRight, Modifiers::NONE));
    p.bild(16.0, vec![]);
    assert!(p.fenster.fluege.laeuft(), "fliegt weg");
    p.ruhen();
    assert!(!p.fenster.fluege.laeuft());
    p.bild(16.0, taste(Key::Z, Modifiers::COMMAND));
    p.bild(16.0, vec![]);
    p.bild(16.0, vec![]);
    assert!(p.fenster.fluege.laeuft(), "kommt zurück");
    assert_eq!(p.lage("karte"), None, "so lange bleibt der Platz leer");
    p.ruhen();
    assert_eq!(p.lage("karte"), Some(platz));
}

#[test]
fn wer_loslaesst_bevor_es_reicht_entscheidet_nichts() {
    let mut p = Programm::neu("aussuchen");
    let foto = p.aktuell();
    p.bild(16.0, vec![knopf(MITTE, true)]);
    p.bild(300.0, vec![Event::PointerMoved(MITTE + vec2(80.0, 0.0))]);
    let weit = karte::gewischt(&p.ctx);
    assert!((weit - 80.0 / 170.0).abs() < 1e-3, "{weit}");
    p.bild(300.0, vec![knopf(MITTE + vec2(80.0, 0.0), false)]);
    p.ruhen();
    assert_eq!(p.aktuell(), foto);
    assert_eq!(karte::gewischt(&p.ctx), 0.0);
    assert_eq!(p.lage("glow r"), None);
}

/// Spielt einen Schritt der Aufzeichnung vom Touchpad im Fenster ab, in Bildern zu 16 ms.
fn abspielen(p: &mut Programm, schritt: &str) {
    let text = include_str!("../../../tests/gesten/touchpad-1.txt");
    let mut dran = false;
    let mut beginn = 0.0;
    let mut wartend: Vec<Event> = Vec::new();
    let mut bis = 0.0;
    let ab = p.ms;
    for zeile in text.lines().filter(|z| !z.starts_with('#')) {
        let teile: Vec<_> = zeile.split(' ').collect();
        let zahl = |nr: usize| teile[nr].parse::<f32>().unwrap();
        // Aufgezeichnet wurde mit einem Foto von 150 bis 720
        let ort = || pos2(zahl(2), 76.0 + (zahl(3) - 150.0) / 570.0 * 514.0);
        let ms: f64 = teile[0].parse().unwrap();
        if teile[1] == "schritt" {
            dran = teile[2] == schritt;
            beginn = if dran { ms } else { beginn };
            bis = if dran { 16.0 } else { bis };
            continue;
        }
        if !dran {
            continue;
        }
        while ms - beginn > bis {
            let nach = ab + bis - p.ms;
            p.bild(nach, std::mem::take(&mut wartend));
            bis += 16.0;
        }
        wartend.push(match teile[1] {
            "rad" => Event::MouseWheel {
                unit: MouseWheelUnit::Line,
                delta: vec2(zahl(2), zahl(3)) / 120.0,
                phase: TouchPhase::Move,
                source: MouseWheelSource::Unknown,
                modifiers: if teile[4] == "1" {
                    Modifiers::CTRL
                } else {
                    Modifiers::NONE
                },
            },
            "ab" => knopf(ort(), true),
            "nach" => Event::PointerMoved(ort()),
            _ => knopf(p.ctx.pointer_latest_pos().unwrap_or(MITTE), false),
        });
    }
    p.bild(16.0, wartend);
    p.ruhen();
}

#[test]
fn aufgezeichnetes_wischen_entscheidet_je_schwung_ein_foto() {
    for (schritt, soll) in [
        ("1", vec![Nein, Ja, Ja, Ja, Ja, Ja, Ja]),
        ("2", vec![Nein; 7]),
    ] {
        let mut p = Programm::mit_vielen();
        let vorher = p.entschieden().len();
        abspielen(&mut p, schritt);
        assert_eq!(p.entschieden()[vorher..], soll, "Schritt {schritt}");
        assert_eq!(p.z.werkzeug, None);
    }
}

#[test]
fn aufgezeichnetes_spreizen_oeffnet_den_zuschnitt_und_zoomt() {
    let mut p = Programm::mit_vielen();
    abspielen(&mut p, "4");
    assert_eq!(p.z.werkzeug, Some(Werkzeug::Zuschnitt));
}

#[test]
fn doppeltippen_oeffnet_und_ziehen_verschiebt_den_ausschnitt() {
    let mut p = Programm::neu("aussuchen");
    for _ in 0..2 {
        p.bild(60.0, vec![knopf(MITTE, true)]);
        p.bild(60.0, vec![knopf(MITTE, false)]);
    }
    p.ruhen();
    assert_eq!(p.z.werkzeug, Some(Werkzeug::Zuschnitt));
    let vorher = karte::lage(&p.ctx).unwrap();
    // Das Foto ist im Entwurf höher als der Ausschnitt, also geht es nur hoch und runter
    p.bild(500.0, vec![knopf(MITTE, true)]);
    p.bild(16.0, vec![Event::PointerMoved(MITTE + vec2(0.0, 20.0))]);
    p.bild(16.0, vec![Event::PointerMoved(MITTE + vec2(0.0, 25.0))]);
    p.bild(16.0, vec![]);
    let nachher = karte::lage(&p.ctx).unwrap();
    assert_eq!(nachher.foto, vorher.foto);
    let um = nachher.ausschnitt.min.y - vorher.ausschnitt.min.y;
    assert!((15.0..=25.5).contains(&um), "{um}");
    p.bild(16.0, vec![knopf(MITTE + vec2(0.0, 25.0), false)]);
    p.ruhen();
    assert_eq!(
        karte::lage(&p.ctx),
        Some(nachher),
        "bleibt, wo es losgelassen wurde"
    );
}

#[test]
fn scharfes_foto_erscheint_ohne_sprung() {
    let mut p = Programm::neu("aussuchen");
    p.ruhen();
    let (foto, vorher) = (p.aktuell(), aufgezeichnet(&p.ctx));
    let scharf = ColorImage::filled([2048, 1365], Color32::GRAY);
    p.bilder.setzen(&p.ctx, &foto, Fassung::Original, scharf);
    p.bild(16.0, vec![]);
    assert_eq!(aufgezeichnet(&p.ctx), vorher);
}

#[test]
fn unlesbares_foto_nennt_den_grund_und_laesst_sich_ueberspringen() {
    let mut p = Programm::neu("aussuchen");
    let foto = p.aktuell();
    p.bilder = Bilder::default();
    p.bilder.fehler_setzen(&foto, "Die Datei ist leer.".into());
    p.bild(16.0, vec![]);
    p.bild(16.0, vec![]);
    let gesagt = aufgezeichnet(&p.ctx)
        .into_iter()
        .filter_map(|m| Some(m.text?.text))
        .collect::<Vec<_>>();
    assert!(gesagt.contains(&"Die Datei ist leer.".into()), "{gesagt:?}");
    let ort = p.lage("ueberspringen").unwrap().center();
    p.bild(16.0, vec![Event::PointerMoved(ort)]);
    p.bild(16.0, vec![knopf(ort, true)]);
    p.bild(16.0, vec![knopf(ort, false)]);
    assert_ne!(p.aktuell(), foto);
    assert_eq!(p.auswahl().entscheidung(&foto), None, "bleibt offen");
}

/// Ohne Optimierung gebaut und neben anderen Prüfungen dauert es länger, unter 8 ms bleibt es
/// trotzdem.
#[test]
fn zeichnen_dauert_unter_acht_millisekunden() {
    let mut p = Programm::mit_vielen();
    p.ruhen();
    let mut dauern = Vec::new();
    for e in folge() {
        dauern.push(p.bild(16.0, taste(pfeil(e), Modifiers::NONE)));
        for _ in 0..6 {
            dauern.push(p.bild(16.0, vec![]));
        }
    }
    dauern.sort_by(f64::total_cmp);
    let mitte = dauern[dauern.len() / 2];
    println!(
        "Mitte {mitte:.2} ms, längstes {:.2} ms",
        dauern[dauern.len() - 1]
    );
    assert!(mitte < 8.0, "{mitte:.2} ms");
}
