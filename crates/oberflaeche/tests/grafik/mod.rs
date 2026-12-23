//! Eine Grafik für alle Prüfungen eines Laufs.
//!
//! Legt jede Prüfung ihr eigenes Gerät an, stürzt der Bildrechner von Mesa gelegentlich ab, sobald
//! mehrere gleichzeitig beginnen und enden. Ein gemeinsames Gerät ist sicher und schneller.

use std::sync::LazyLock;

use egui_kittest::wgpu::{WgpuTestRenderer, create_render_state, default_wgpu_setup};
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

pub fn rechner() -> WgpuTestRenderer {
    WgpuTestRenderer::from_setup(WgpuSetup::Existing(GERAET.clone()))
}
