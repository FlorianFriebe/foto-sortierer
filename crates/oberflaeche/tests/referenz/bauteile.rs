//! Vergleicht jedes Bauteil in jedem Zustand mit docs/design/teile.

use std::path::{Path, PathBuf};

use egui::Pos2;
use oberflaeche::kennung::aufgezeichnet;

use crate::{bilder, fenster, vergleich::vergleichen, vorlage};

#[path = "../../examples/teile/muster.rs"]
mod muster;
use muster::{GROESSE, Muster};

/// So viele Bildpunkte dürfen sichtbar anders sein: Kanten von Schrift und Fotos rechnet der Browser
/// etwas anders. Schon ein fehlender Knopf liegt darüber.
const HOECHSTENS_ANDERS: f32 = 0.01;

fn datei(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/design/teile")
        .join(name)
}

fn pruefen(art: &'static str) {
    let soll = vorlage::aus_datei(&datei(&format!("teile-{art}.json")), 0.0).unwrap();
    assert_eq!(soll.fenster, GROESSE);
    let mut fenster = fenster(
        GROESSE,
        art,
        |ui, muster: &mut Option<Muster>| {
            let grund = oberflaeche::Aussehen::von(ui.ctx()).farben.grund;
            ui.painter().rect_filled(ui.clip_rect(), 0.0, grund);
            muster
                .get_or_insert_with(|| Muster::neu(ui.ctx()))
                .zeichnen(ui, Pos2::ZERO);
        },
        None,
    );
    fenster.run();
    let ist = aufgezeichnet(&fenster.ctx);
    let bild = image::open(datei(&format!("teile-{art}.png"))).unwrap();
    let gezeichnet = fenster.render().unwrap();
    let anders = bilder::nebeneinander("teile", art, &bild.into_rgba8(), &gezeichnet);
    println!("{art}: {:.2} % der Bildpunkte weichen ab", anders * 100.0);
    assert!(
        anders < HOECHSTENS_ANDERS,
        "Bild weicht zu stark ab: {anders}"
    );
    let fehler: Vec<String> = vergleichen(&soll.teile, &ist)
        .iter()
        .map(ToString::to_string)
        .collect();
    assert!(
        fehler.is_empty(),
        "{} Abweichungen:\n{}",
        fehler.len(),
        fehler.join("\n")
    );
}

#[test]
fn bauteile_hell() {
    pruefen("hell");
}

#[test]
fn bauteile_dunkel() {
    pruefen("dunkel");
}
