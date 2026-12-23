//! Startet das Programm wirklich, auf einem Bildschirm, den es nur im Speicher gibt.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

use std::process::Command;

/// Startet mit `backend` als einziger Grafik für wgpu und sagt, womit gezeichnet wurde.
fn gezeichnet_mit(backend: &str) -> String {
    let ordner = tempfile::tempdir().unwrap();
    let aus = Command::new("xvfb-run")
        .args(["-a", "-s", "-screen 0 1400x900x24", "timeout", "60"])
        .arg(env!("CARGO_BIN_EXE_foto-sortierer"))
        .env("FOTO_SORTIERER_PRUEFEN", "1")
        .env("LOCALAPPDATA", ordner.path())
        .env("WGPU_BACKEND", backend)
        .env("LIBGL_ALWAYS_SOFTWARE", "1")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .expect("xvfb-run fehlt, siehe pruefung.yml");
    let fehler = String::from_utf8_lossy(&aus.stdout).into_owned();
    assert!(aus.status.success(), "{fehler}");
    let text = String::from_utf8(aus.stdout).unwrap();
    text.lines().next().unwrap_or_default().to_owned()
}

#[test]
fn ohne_passende_grafik_geht_es_mit_opengl() {
    assert_eq!(gezeichnet_mit("vulkan"), "wgpu");
    // DirectX gibt es unter Linux nicht, wgpu findet damit keine Grafik
    assert_eq!(gezeichnet_mit("dx12"), "OpenGL");
}
