//! Eine Grafik für alle Prüfungen eines Laufs.
//!
//! Legt jede Prüfung ihr eigenes Gerät an, stürzt der Bildrechner von Mesa gelegentlich ab, sobald
//! mehrere gleichzeitig beginnen und enden. Ein gemeinsames Gerät ist sicher und schneller.

use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::Duration;

use egui::{Context, FullOutput, TexturesDelta};
use egui_kittest::{
    TestRenderer,
    wgpu::{WgpuTestRenderer, create_render_state, default_wgpu_setup},
};
use egui_wgpu::{RendererOptions, WgpuSetup, WgpuSetupExisting, wgpu};
use image::RgbaImage;

static GERAET: LazyLock<WgpuSetupExisting> = LazyLock::new(|| {
    let grafik = create_render_state(default_wgpu_setup(), RendererOptions::PREDICTABLE);
    // Gebraucht wird die Instanz nur für Fenster, und die gibt es hier nicht
    let mut ohne_fenster = wgpu::InstanceDescriptor::new_without_display_handle();
    ohne_fenster.backends = wgpu::Backends::empty();
    WgpuSetupExisting {
        instance: wgpu::Instance::new(ohne_fenster),
        adapter: grafik.adapter,
        device: grafik.device,
        queue: grafik.queue,
    }
});

/// So lange darf das Hochladen der Fotos eines Fensters dauern, bevor das Gerät als hängend gilt.
const HOCHLADEN: Duration = Duration::from_secs(60);

/// Zeichnet auf dem gemeinsamen Gerät, ohne Grafikkarte immer nur ein Fenster zur Zeit.
///
/// `egui_kittest` wartet beim Zeichnen höchstens 10 Sekunden, und zwar auf alles, was bis dahin auf
/// dem Gerät ansteht, auch von anderen Fenstern. Unter Windows braucht der Prozessor allein für die
/// Fotos eines Fensters mehrere Sekunden. Deshalb lädt jedes Fenster seine Fotos erst hoch, wenn es
/// an der Reihe ist, und wartet darauf getrennt: Die 10 Sekunden gelten nur noch dem Zeichnen.
pub struct Rechner {
    zeichner: WgpuTestRenderer,
    /// Fotos und Schriften, die noch nicht hochgeladen sind
    ausstehend: TexturesDelta,
}

/// Legt immer nur einen Zeichner zur Zeit an.
///
/// Unter DirectX teilt wgpu die übersetzten Shader unter allen Fäden. Der Übersetzer von Windows
/// (`d3dcompiler_47.dll`) zählt deren Nutzer aber nicht fadensicher: Legen zwei Fäden gleichzeitig
/// an, wird ein Shader mitunter zu früh freigegeben, und der ganze Lauf stürzt ab. Zeichnen und
/// Freigeben rühren die Shader nicht mehr an.
pub fn rechner() -> Rechner {
    static ANLEGEN: Mutex<()> = Mutex::new(());
    let _allein = ANLEGEN.lock().unwrap_or_else(PoisonError::into_inner);
    Rechner {
        zeichner: WgpuTestRenderer::from_setup(WgpuSetup::Existing(GERAET.clone())),
        ausstehend: TexturesDelta::default(),
    }
}

impl TestRenderer for Rechner {
    fn handle_delta(&mut self, neu: &mut TexturesDelta) {
        self.ausstehend.append(std::mem::take(neu));
    }

    fn render(&mut self, ctx: &Context, ausgabe: &FullOutput) -> Result<RgbaImage, String> {
        static EINER: Mutex<()> = Mutex::new(());
        let ohne_karte = GERAET.adapter.get_info().device_type == wgpu::DeviceType::Cpu;
        let _allein = ohne_karte.then(|| EINER.lock().unwrap_or_else(PoisonError::into_inner));
        self.zeichner.handle_delta(&mut self.ausstehend);
        if ohne_karte {
            let hochgeladen = GERAET.queue.submit([]);
            GERAET
                .device
                .poll(wgpu::PollType::Wait {
                    submission_index: Some(hochgeladen),
                    timeout: Some(HOCHLADEN),
                })
                .map_err(|fehler| format!("Fotos hochladen: {fehler}"))?;
        }
        self.zeichner.render(ctx, ausgabe)
    }
}

impl Drop for Rechner {
    fn drop(&mut self) {
        // Wer nie zeichnet, lädt auch nichts hoch. egui hält Übriges sonst für vergessen
        self.ausstehend.clear();
    }
}
