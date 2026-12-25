//! Programmstart: Fenster öffnen und alles zusammensetzen.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::time::Duration;

use ablage::orte::Orte;
use ablage::sperre::{Sperre, Start, sperren};
use ablage::stand::Ablage;
use eframe::egui::ViewportBuilder;
use eframe::{NativeOptions, Renderer};
use foto_sortierer_app::auftraege::uebergabe::{Weiterreichen, mitgegeben};
use foto_sortierer_app::programm::Programm;
use kern::einstellungen::Fenstergroesse;

/// Läuft das Programm schon, bekommt es die Übergabe, sein Fenster kommt nach vorn und dieser Start
/// endet.
fn einmal_starten(orte: &Orte, mit: &mut Weiterreichen) -> Option<Option<Sperre>> {
    // Das erste Programm hat vielleicht noch kein Fenster.
    while mit.weiter() {
        match sperren(orte) {
            Ok(Start::Frei(sperre)) => return Some(Some(sperre)),
            Ok(Start::Laeuft(Some(nummer)))
                if mit.angekommen(orte) && system::fenster::nach_vorn(nummer) =>
            {
                return None;
            }
            Ok(Start::Laeuft(_)) => std::thread::sleep(Duration::from_millis(100)),
            // Lässt sich nichts sperren, ist ein Start ohne Sperre besser als keiner.
            Err(_) => return Some(None),
        }
    }
    None
}

fn oeffnen(orte: &Orte, renderer: Renderer) -> eframe::Result {
    let geladen = Ablage::laden(orte.clone());
    let groesse = geladen.1.einstellungen.fenster;
    let fenster = ViewportBuilder::default()
        .with_title(oberflaeche::NAME)
        .with_inner_size([groesse.breite, groesse.hoehe])
        .with_maximized(groesse.maximiert)
        .with_min_inner_size(Fenstergroesse::KLEINSTE);
    eframe::run_native(
        oberflaeche::NAME,
        NativeOptions {
            viewport: fenster,
            renderer,
            ..Default::default()
        },
        Box::new(|start| Ok(Box::new(Programm::starten(orte, geladen, &start.egui_ctx)?))),
    )
}

fn main() -> eframe::Result {
    system::ohne_laufwerksdialoge();
    let orte = Orte::vorgabe();
    let mut mit = Weiterreichen::neu(mitgegeben());
    let Some(_sperre) = einmal_starten(&orte, &mut mit) else {
        return if mit.gescheitert() {
            Err(eframe::Error::AppCreation("Übergabe nicht möglich".into()))
        } else {
            Ok(())
        };
    };
    // Ohne passende Grafik für wgpu geht es mit OpenGL (G15)
    oeffnen(&orte, Renderer::Wgpu).or_else(|_| oeffnen(&orte, Renderer::Glow))
}
