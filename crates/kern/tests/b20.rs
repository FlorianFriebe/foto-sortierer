//! Ordner hinzufügen.
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use kern::{
    anwenden,
    befehl::{Auftrag, Befehl, Meldung},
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
    let klaeren = anwenden(&mut z, Befehl::OrdnerHinzufuegen(pfade.clone()), jetzt);
    assert_eq!(klaeren, [Auftrag::OrdnerKlaeren(pfade.clone())]);
    // Am Datenträger sind nur diese beiden Ordner.
    let ordner = ["2024.08", "Berge"].map(|n| ort.join(n));
    let geklaert = pfade.into_iter().map(|pfad| {
        let selbst = ordner.contains(&pfad);
        let gemeint = if selbst {
            &pfad
        } else {
            pfad.parent().unwrap()
        };
        (pfad.clone(), gemeint.to_owned())
    });
    let geklaert = Meldung::OrdnerGeklaert(geklaert.collect());
    let gelesen: Vec<_> = anwenden(&mut z, Befehl::Gemeldet(geklaert), jetzt)
        .into_iter()
        .filter_map(|a| match a {
            Auftrag::OrdnerLesen { pfad, .. } => Some(pfad),
            _ => None,
        })
        .collect();
    assert_eq!(gelesen, [&[ort][..], &ordner].concat());
}
