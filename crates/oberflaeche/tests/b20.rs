//! Ordnerseite im kleinsten Fenster: Menü, große Vorschau, Ablegen und Rollen.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

#[path = "referenz/beispiel.rs"]
#[allow(dead_code, reason = "nicht jede Prüfung braucht alles")]
mod beispiel;

use egui::{Event, HoveredFile, Key, Modifiers, PointerButton, Pos2, Rect, Vec2, pos2, vec2};
use egui_kittest::Harness;
use kern::{
    anwenden,
    befehl::Befehl,
    einstellungen::Uebergaenge,
    zustand::{Ansicht, Zustand},
};
use oberflaeche::{
    bilder::Bilder,
    kennung::{Merkmal, aufgezeichnet, aufzeichnen},
    rahmen::Fenster,
};

/// Das kleinste Fenster ohne die Titelleiste von Windows
const KLEIN: Vec2 = vec2(980.0, 588.0);

struct Programm {
    fenster: Fenster,
    z: Zustand,
    bilder: Bilder,
    befehle: Vec<Befehl>,
}

type Probe = Harness<'static, Programm>;

fn probe(zustand: &str) -> Probe {
    let mut z = beispiel::ausgang(zustand).unwrap().zustand;
    z.einstellungen.aussehen.uebergaenge = Uebergaenge::Weich;
    let programm = Programm {
        fenster: Fenster::neu(false),
        z,
        bilder: Bilder::default(),
        befehle: vec![],
    };
    let mut p = Harness::builder()
        .with_size(KLEIN)
        .with_step_dt(0.05)
        .with_max_steps(60)
        .with_context_setup(|ctx| {
            oberflaeche::einrichten(ctx, Default::default());
            aufzeichnen(ctx);
        })
        .build_ui_state(
            |ui, p: &mut Programm| {
                for befehl in p.fenster.zeichnen(ui, &p.z, &p.bilder) {
                    p.befehle.push(befehl.clone());
                    let zeit = p.z.jetzt;
                    drop(anwenden(&mut p.z, befehl, zeit));
                }
                if beispiel::nachladen(ui.ctx(), &mut p.bilder) {
                    ui.ctx().request_repaint();
                }
            },
            programm,
        );
    // `run` schlägt fehl, wenn das Fenster nicht zur Ruhe kommt
    p.run();
    p
}

fn teile(p: &Probe) -> Vec<Merkmal> {
    aufgezeichnet(&p.ctx)
}

fn lage(p: &Probe, teil: &str) -> Rect {
    let teile = teile(p);
    let hier = teile.iter().find(|m| m.teil == teil);
    hier.unwrap_or_else(|| panic!("{teil} fehlt")).lage
}

/// Kennung der letzten Kachel. Die Nummer zählt über alle Auswahlen.
fn letzte(p: &Probe) -> String {
    let teile = teile(p);
    let mut kacheln = teile.iter().filter(|m| m.teil.starts_with("ordner:"));
    kacheln.next_back().unwrap().teil.to_string()
}

fn ganz_im_bild(p: &Probe, teil: &str) {
    let lage = lage(p, teil);
    let bild = Rect::from_min_size(Pos2::ZERO, KLEIN);
    assert!(bild.contains_rect(lage), "{teil}: {lage:?}");
}

fn maus(p: &mut Probe, pos: Pos2, button: PointerButton, pressed: bool) {
    p.hover_at(pos);
    p.event(Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    });
}

const MENUE: [&str; 6] = [
    "ordner-fotos",
    "nur",
    "export",
    "neins",
    "vorn",
    "entfernen",
];

#[test]
fn menue_passt_ganz_ins_kleine_fenster() {
    // Die dritte Kachel liegt unten, das Menü geht nach oben auf
    for unten in [false, true] {
        let mut p = probe("ordner-auswahl");
        let kachel = if unten { letzte(&p) } else { "ordner:0".into() };
        let ort = lage(&p, &kachel).center();
        maus(&mut p, ort, PointerButton::Secondary, true);
        maus(&mut p, ort, PointerButton::Secondary, false);
        p.run();
        for teil in MENUE {
            ganz_im_bild(&p, teil);
        }
    }
}

#[test]
fn menue_ohne_geladene_fotos_beginnt_beim_ersten_freien_punkt() {
    let mut p = probe("ordner-auswahl");
    p.state_mut().z.bestand.clear();
    p.run();
    let ort = lage(&p, "ordner:0").center();
    maus(&mut p, ort, PointerButton::Secondary, true);
    maus(&mut p, ort, PointerButton::Secondary, false);
    p.run();
    p.state_mut().befehle.clear();
    // Enter wählt im Menü und startet nicht nebenbei alle Ordner
    p.key_press(Key::Enter);
    p.run();
    let befehle = &p.state().befehle;
    assert!(
        matches!(befehle[..], [Befehl::NurDiesenStarten(_)]),
        "{befehle:?}"
    );
}

#[test]
fn grosse_vorschau_bleibt_im_fenster_und_kommt_zur_ruhe() {
    let mut p = probe("ordner-auswahl");
    let ort = lage(&p, "ordner:0").center();
    maus(&mut p, ort, PointerButton::Secondary, true);
    p.run_steps(10);
    let gross = teile(&p)
        .into_iter()
        .filter(|m| m.teil == "foto")
        .map(|m| m.lage)
        .max_by(|a, b| a.area().total_cmp(&b.area()))
        .unwrap();
    assert!(gross.height() > 400.0, "{gross:?}");
    assert!(Rect::from_min_size(Pos2::ZERO, KLEIN).contains_rect(gross));
    maus(&mut p, ort, PointerButton::Secondary, false);
    p.run();
    assert!(teile(&p).iter().all(|m| m.lage != gross));
    assert_eq!(p.state().z.ansicht, Ansicht::Ordner);
}

#[test]
fn beim_ziehen_steht_da_wo_losgelassen_wird() {
    let mut p = probe("ordner-leer");
    p.input_mut().hovered_files.push(HoveredFile {
        path: Some("D:/Fotos/Neu".into()),
        ..Default::default()
    });
    p.step();
    let da = |m: &Merkmal| m.text.as_ref().is_some_and(|t| t.text == "Hier loslassen");
    assert!(teile(&p).iter().any(da));
}

#[test]
fn viele_ordner_rollen_und_der_startknopf_bleibt_stehen() {
    let mut p = probe("ordner-auswahl");
    for i in 0..8 {
        let mut o = p.state().z.aktiv().unwrap().ordner[0].clone();
        o.pfad = format!("D:\\Fotos\\Ein ziemlich langer Name für einen einzigen Ordner {i}");
        p.state_mut().z.entwurf.as_mut().unwrap().ordner.push(o);
    }
    p.run();
    let start = lage(&p, "los");
    ganz_im_bild(&p, "los");
    // Die neueste Kachel rollt von selbst ins Bild
    ganz_im_bild(&p, &letzte(&p));
    p.hover_at(pos2(250.0, 300.0));
    for _ in 0..40 {
        p.event(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, 200.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Modifiers::NONE,
        });
        p.step();
    }
    p.run();
    ganz_im_bild(&p, "ordner:0");
    ganz_im_bild(&p, "pop:dazu");
    assert_eq!(lage(&p, "los"), start);
}
