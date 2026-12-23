//! Ähnliche und doppelte Fotos.
#![allow(clippy::unwrap_used)]

use std::collections::HashMap;
use std::time::Instant;

use chrono::{NaiveDate, NaiveDateTime, TimeDelta};
use kern::auswahl::FotoId;
use kern::gruppen::{doppelt, gruppieren, schon_behalten};
use kern::zustand::FotoInfo;

fn zeit(sekunden: i64) -> NaiveDateTime {
    let tag = NaiveDate::from_ymd_opt(2025, 7, 12).unwrap();
    tag.and_hms_opt(14, 0, 0).unwrap() + TimeDelta::seconds(sekunden)
}

fn foto(nummer: usize, sekunden: i64) -> FotoInfo {
    let name = format!("IMG_{nummer:04}");
    FotoInfo {
        id: FotoId::neu(&name, 1, 1),
        pfad: format!("{name}.jpg").into(),
        name,
        breite: 4000,
        hoehe: 3000,
        zeit: zeit(sekunden),
        aufnahme_bekannt: true,
        geaendert: 0,
        aehnlich: None,
        verwackelt: false,
        vorschlag: None,
    }
}

fn nummern(fotos: &[FotoInfo]) -> Vec<Option<u32>> {
    fotos.iter().map(|foto| foto.aehnlich).collect()
}

/// Fotos mit Sekunde und Fingerabdruck.
fn gruppiert(angaben: &[(i64, Option<u64>)]) -> Vec<Option<u32>> {
    let mut fotos: Vec<_> = angaben
        .iter()
        .enumerate()
        .map(|(i, (sekunden, _))| foto(i, *sekunden))
        .collect();
    let abdruecke: HashMap<_, _> = fotos
        .iter()
        .zip(angaben)
        .map(|(foto, (_, abdruck))| (foto.id.clone(), *abdruck))
        .collect();
    gruppieren(&mut fotos, |id| abdruecke[id], None);
    nummern(&fotos)
}

#[test]
fn zwei_sekunden_sind_eine_serie() {
    let ohne = |sekunden: [i64; 5]| gruppiert(&sekunden.map(|s| (s, None)));
    assert_eq!(
        ohne([0, 2, 4, 7, 9]),
        [Some(0), Some(0), Some(0), Some(3), Some(3)]
    );
    assert_eq!(ohne([0, 3, 6, 9, 12]), [None; 5]);
}

#[test]
fn aehnliche_gehoeren_bis_zehn_minuten_zusammen() {
    // zehn Bit Unterschied sind noch ähnlich, elf nicht mehr
    let (zehn, elf) = (0x3ff, 0x7ff);
    assert_eq!(
        gruppiert(&[(0, Some(0)), (600, Some(zehn))]),
        [Some(0), Some(0)]
    );
    assert_eq!(gruppiert(&[(0, Some(0)), (600, Some(elf))]), [None; 2]);
    assert_eq!(gruppiert(&[(0, Some(0)), (601, Some(0))]), [None; 2]);
    assert_eq!(gruppiert(&[(0, Some(0)), (100, None)]), [None; 2]);
}

#[test]
fn gleiche_dateizeit_macht_keine_serie() {
    let mut fotos = vec![foto(0, 0), foto(1, 0)];
    fotos[1].aufnahme_bekannt = false;
    gruppieren(&mut fotos, |_| None, None);
    assert_eq!(nummern(&fotos), [None; 2]);
}

#[test]
fn angesehene_gruppe_bleibt_wie_sie_ist() {
    let mut fotos: Vec<_> = [0, 60, 61, 120, 121]
        .into_iter()
        .enumerate()
        .map(|(i, sekunden)| foto(i, sekunden))
        .collect();
    gruppieren(&mut fotos, |_| None, None);
    let vorher = [None, Some(1), Some(1), Some(3), Some(3)];
    assert_eq!(nummern(&fotos), vorher);
    // Inzwischen sind die Fingerabdrücke da: Alle fünf sehen gleich aus
    let angesehen = fotos[2].id.clone();
    gruppieren(&mut fotos, |_| Some(7), Some(&angesehen));
    assert_eq!(nummern(&fotos), vorher);
    // Nach dem Vergleichen darf sich alles ordnen
    gruppieren(&mut fotos, |_| Some(7), None);
    assert_eq!(nummern(&fotos), [Some(0); 5]);
}

#[test]
fn doppelt_nur_fast_identisch_oder_mit_gleicher_zeit() {
    assert!(doppelt(0, 1, false));
    assert!(!doppelt(0, 0b11, false));
    assert!(doppelt(0, 0b11_1111, true));
    assert!(!doppelt(0, 0b111_1111, true));
}

#[test]
fn das_aehnlichste_behaltene_foto_zaehlt() {
    let ids: Vec<_> = (0..3).map(|i| FotoId::neu(&i.to_string(), 1, 1)).collect();
    let behalten = [
        (&ids[0], (0b111, Some(zeit(0)))),
        (&ids[1], (0b1, Some(zeit(0)))),
        (&ids[2], (0b11, None)),
    ];
    assert_eq!(schon_behalten((0, Some(zeit(0))), behalten), Some(&ids[1]));
    // Unbekannte Zeiten gelten nicht als gleich
    assert_eq!(
        schon_behalten((0, None), behalten[2..].iter().copied()),
        None
    );
}

#[test]
fn fuenftausend_fotos_schnell_gruppiert() {
    let mut fotos: Vec<_> = (0..5000).map(|i| foto(i, i as i64 * 5)).collect();
    let abdruecke: HashMap<_, _> = fotos
        .iter()
        .enumerate()
        .map(|(i, foto)| {
            (
                foto.id.clone(),
                (i as u64 / 4).wrapping_mul(0x9e37_79b9_7f4a_7c15),
            )
        })
        .collect();
    let start = Instant::now();
    gruppieren(&mut fotos, |id| abdruecke.get(id).copied(), None);
    let dauer = start.elapsed();
    println!(
        "MESSWERT 5000 Fotos gruppieren: {:.1} ms",
        dauer.as_secs_f32() * 1000.0
    );
    assert!(fotos.iter().all(|foto| foto.aehnlich.is_some()));
    assert!(dauer.as_millis() <= 200, "{dauer:?}");
}
