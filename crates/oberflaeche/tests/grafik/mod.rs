//! Eine Grafik für alle Prüfungen eines Laufs.
//!
//! Legt jede Prüfung ihr eigenes Gerät an, stürzt der Bildrechner von Mesa gelegentlich ab, sobald
//! mehrere gleichzeitig beginnen und enden. Ein gemeinsames Gerät ist sicher und schneller.
//!
//! Es rechnet immer nur ein Bild: `WgpuTestRenderer` wartet höchstens zehn Sekunden, und zwar auf
//! alles, was das Gerät gerade zu tun hat. Ohne Grafikkarte reicht das für mehrere Bilder zugleich
//! nicht immer.

use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use egui::{Context, FullOutput, TexturesDelta};
use egui_kittest::{
    TestRenderer,
    wgpu::{WgpuTestRenderer, create_render_state, default_wgpu_setup},
};
use egui_wgpu::{RendererOptions, WgpuSetup, WgpuSetupExisting, wgpu};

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

static EINER: Mutex<()> = Mutex::new(());

fn allein() -> MutexGuard<'static, ()> {
    // Bricht eine Prüfung ab, sollen die anderen trotzdem weiterlaufen
    EINER.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Rechner(WgpuTestRenderer);

pub fn rechner() -> Rechner {
    let _allein = allein();
    let gemeinsam = WgpuSetup::Existing(GERAET.clone());
    Rechner(WgpuTestRenderer::from_setup(gemeinsam))
}

impl TestRenderer for Rechner {
    fn handle_delta(&mut self, delta: &mut TexturesDelta) {
        let _allein = allein();
        self.0.handle_delta(delta);
    }

    fn render(&mut self, ctx: &Context, output: &FullOutput) -> Result<image::RgbaImage, String> {
        let _allein = allein();
        self.0.render(ctx, output)
    }
}
