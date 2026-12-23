//! Hält den Aufbau aus dem Bauplan ein: wer wen nutzt und wer Dateien schreibt.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Erlaubte Verbindungen zwischen den Paketen, siehe docs/bauplan.md, Abschnitt 3.
const ERLAUBT: [(&str, &[&str]); 6] = [
    ("ablage", &["bild", "kern"]),
    ("app", &["ablage", "bild", "kern", "oberflaeche", "system"]),
    ("bild", &["kern"]),
    ("kern", &[]),
    ("oberflaeche", &["bild", "kern"]),
    ("system", &["kern"]),
];

/// Nur hier darf das Verbot aus clippy.toml aufgehoben werden.
const DARF_SCHREIBEN: [&str; 4] = [
    "crates/ablage/src/ausgabe",
    "crates/ablage/src/stand",
    // legt nur Testdateien an und gehört nicht zum Programm
    "crates/app/src/arbeiter/tests.rs",
    "crates/system/src/",
];

fn wurzel() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn quelltexte(ordner: &Path, liste: &mut Vec<PathBuf>) {
    for eintrag in std::fs::read_dir(ordner).unwrap() {
        let pfad = eintrag.unwrap().path();
        if pfad.is_dir() {
            quelltexte(&pfad, liste);
        } else if pfad.extension().is_some_and(|e| e == "rs") {
            liste.push(pfad);
        }
    }
}

#[test]
fn pakete_nutzen_nur_erlaubte_pakete() {
    let aus = Command::new(env!("CARGO"))
        .args(["metadata", "--no-deps", "--format-version=1", "--offline"])
        .current_dir(wurzel())
        .output()
        .unwrap();
    assert!(
        aus.status.success(),
        "{}",
        String::from_utf8_lossy(&aus.stderr)
    );
    let daten: serde_json::Value = serde_json::from_slice(&aus.stdout).unwrap();
    let pakete = daten["packages"].as_array().unwrap();

    let gefunden: BTreeSet<_> = pakete.iter().map(|p| p["name"].as_str().unwrap()).collect();
    let erwartet: BTreeSet<_> = ERLAUBT.iter().map(|(name, _)| *name).collect();
    assert_eq!(gefunden, erwartet, "Pakete weichen vom Bauplan ab");

    for paket in pakete {
        let name = paket["name"].as_str().unwrap();
        let (_, erlaubt) = ERLAUBT.iter().find(|(n, _)| *n == name).unwrap();
        for nutzt in paket["dependencies"].as_array().unwrap() {
            let nutzt = nutzt["name"].as_str().unwrap();
            assert!(
                !gefunden.contains(nutzt) || erlaubt.contains(&nutzt),
                "{name} darf {nutzt} nicht nutzen"
            );
        }
    }
}

#[test]
fn nur_ablage_und_system_duerfen_schreiben() {
    let wurzel = wurzel();
    let mut dateien = Vec::new();
    quelltexte(&wurzel.join("crates"), &mut dateien);
    assert!(dateien.len() > 6);
    for datei in dateien {
        let kurz = datei.strip_prefix(&wurzel).unwrap();
        let kurz = kurz.to_string_lossy().replace('\\', "/");
        // Tests legen sich ihre eigenen Ordner an
        if kurz.contains("/tests/") || DARF_SCHREIBEN.iter().any(|d| kurz.starts_with(d)) {
            continue;
        }
        let text = std::fs::read_to_string(&datei).unwrap();
        assert!(
            !text.contains("disallowed_methods"),
            "{kurz} hebt das Schreibverbot auf"
        );
    }
}
