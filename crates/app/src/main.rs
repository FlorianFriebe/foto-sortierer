//! Programmstart: Fenster öffnen und alles zusammensetzen.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::atomic::Ordering;
use std::time::Duration;

use ablage::orte::Orte;
use ablage::sperre::{Sperre, Start, sperren};
use ablage::stand::Ablage;
use eframe::egui::ViewportBuilder;
use eframe::{NativeOptions, Renderer};
use foto_sortierer_app::auftraege::programm::Umgebung;
use foto_sortierer_app::programm::{PRUEFEN, Programm};
use foto_sortierer_app::protokoll;
use kern::einstellungen::Fenstergroesse;

/// Nur fürs Messen: Beim Start wird nicht nach einer neuen Version gesucht.
const OHNE_UPDATES: &str = "FOTO_SORTIERER_OHNE_UPDATES";

/// Läuft das Programm schon, kommt dessen Fenster nach vorn und dieser Start endet.
fn einmal_starten(orte: &Orte) -> Option<Option<Sperre>> {
    // Das erste Programm hat vielleicht noch kein Fenster.
    for _ in 0..30 {
        match sperren(orte) {
            Ok(Start::Frei(sperre)) => return Some(Some(sperre)),
            Ok(Start::Laeuft(Some(nummer))) if system::fenster::nach_vorn(nummer) => return None,
            Ok(Start::Laeuft(_)) => std::thread::sleep(Duration::from_millis(100)),
            // Lässt sich nichts sperren, ist ein Start ohne Sperre besser als keiner.
            Err(_) => return Some(None),
        }
    }
    None
}

fn oeffnen(orte: &Orte, umgebung: &Umgebung, renderer: Renderer) -> eframe::Result {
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
        Box::new(|start| {
            let umgebung = umgebung.clone();
            Ok(Box::new(Programm::starten(
                orte,
                geladen,
                &start.egui_ctx,
                umgebung,
            )?))
        }),
    )
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    system::ohne_laufwerksdialoge();
    let orte = Orte::vorgabe();
    let Some(sperre) = einmal_starten(&orte) else {
        return Ok(());
    };
    let geprueft = [PRUEFEN, OHNE_UPDATES].map(std::env::var_os);
    let umgebung = Umgebung::echt(&orte, geprueft == [None, None])?;
    protokoll::einrichten(&umgebung.protokoll);
    // Ohne passende Grafik für wgpu geht es mit OpenGL (G15)
    oeffnen(&orte, &umgebung, Renderer::Wgpu)
        .or_else(|_| oeffnen(&orte, &umgebung, Renderer::Glow))?;
    if umgebung.neustart.load(Ordering::Acquire) {
        // Erst freigeben, sonst holt die neue Version nur dieses Fenster nach vorn
        drop(sperre);
        system::update::neu_starten(&umgebung.exe)?;
    }
    Ok(())
}
