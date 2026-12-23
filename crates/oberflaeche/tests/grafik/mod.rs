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

struct Frei;
#[allow(dead_code)]
enum Sperre { Allein(MutexGuard<'static, ()>), Frei(Frei) }
fn allein() -> Sperre {
    if std::env::var("MESS_FREI").is_ok() { return Sperre::Frei(Frei); }
    Sperre::Allein(EINER.lock().unwrap_or_else(PoisonError::into_inner))
}

pub struct Rechner(WgpuTestRenderer);

pub fn rechner() -> Rechner {
    static EINMAL: std::sync::Once = std::sync::Once::new();
    EINMAL.call_once(|| println!("MESS Grafik {:?}", GERAET.adapter.get_info()));
    let _allein = allein();
    let gemeinsam = WgpuSetup::Existing(GERAET.clone());
    Rechner(WgpuTestRenderer::from_setup(gemeinsam))
}

impl TestRenderer for Rechner {
    fn handle_delta(&mut self, delta: &mut TexturesDelta) {
        let _allein = allein();
        let n: usize = delta.set.values().map(|v| v.len()).sum();
        let uhr = std::time::Instant::now();
        self.0.handle_delta(delta);
        if n > 0 { println!("MESS Bilder {n} ablegen {} ms", uhr.elapsed().as_millis()); }
    }

    fn render(&mut self, ctx: &Context, output: &FullOutput) -> Result<image::RgbaImage, String> {
        let _allein = allein();
        let warten = |sek| {
            let uhr = std::time::Instant::now();
            let art = wgpu::PollType::Wait { submission_index: None, timeout: Some(std::time::Duration::from_secs(sek)) };
            let gut = GERAET.device.poll(art).is_ok();
            (uhr.elapsed().as_millis(), gut)
        };
        let vorher = if std::env::var("MESS_GETRENNT").is_ok() {
            GERAET.queue.submit(std::iter::empty());
            warten(100)
        } else { (0, true) };
        let uhr = std::time::Instant::now();
        let formen = output.shapes.len();
        let netz = ctx.tessellate(output.shapes.clone(), ctx.pixels_per_point());
        let ecken: usize = netz.iter().map(|p| match &p.primitive { egui::epaint::Primitive::Mesh(m) => m.indices.len() / 3, _ => 0 }).sum();
        let zerlegen = uhr.elapsed().as_millis();
        let uhr = std::time::Instant::now();
        let mut bild = self.0.render(ctx, output);
        let malen = uhr.elapsed().as_millis();
        let mut nach = (0, true);
        if bild.is_err() { nach = warten(100); bild = self.0.render(ctx, output); }
        static START: LazyLock<std::time::Instant> = LazyLock::new(std::time::Instant::now);
        let seit = START.elapsed().as_secs_f32();
        let speicher = GERAET.device.generate_allocator_report().map(|b| (b.total_allocated_bytes >> 20, b.total_reserved_bytes >> 20, b.allocations.len()));
        let prozess = std::process::id();
        println!("MESS seit {seit:.1} {prozess} speicher {speicher:?}");
        println!("MESS hochladen {vorher:?} zerlegen {zerlegen} malen {malen} danach {nach:?} formen {formen} netze {} dreiecke {ecken}", netz.len());
        bild
    }
}
