//! Ordner hinzufügen.
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use kern::{
    anwenden,
    befehl::{Auftrag, Befehl},
    zustand::{Zeit, Zustand},
};

#[test]
fn viele_gezogene_fotos_lesen_ihren_ordner_nur_einmal() {
    let jetzt = Zeit {
        ms: 0,
        uhr: Default::default(),
    };
    let mut z = Zustand::neu(Default::default(), vec![], jetzt);
    drop(anwenden(&mut z, Befehl::NeueAuswahl, jetzt));
    let ort = PathBuf::from("Fotos");
    let namen = ["a.jpg", "b.JPG", "2024.08", "c.png", "Berge", "Berge/d.jpg"];
    let pfade = namen.map(|n| ort.join(n)).to_vec();
    let gelesen: Vec<_> = anwenden(&mut z, Befehl::OrdnerHinzufuegen(pfade), jetzt)
        .into_iter()
        .filter_map(|a| match a {
            Auftrag::OrdnerLesen { pfad, .. } => Some(pfad),
            _ => None,
        })
        .collect();
    let erwartet = ["a.jpg", "2024.08", "Berge", "Berge/d.jpg"].map(|n| ort.join(n));
    assert_eq!(gelesen, erwartet);
}
