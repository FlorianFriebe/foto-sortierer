//! Groß ansehen und Diashow mit echten Dateien und Arbeitern (D39).
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen
#![allow(clippy::disallowed_methods)] // schreibt nur in einen Ordner, der danach verschwindet

mod uebersicht;

use std::{collections::BTreeSet, fs, time::Duration};

use eframe::egui::Key;
use kern::{
    auswahl::{Entscheidung, FotoStand, Lage},
    befehl::Befehl,
    zustand::Ansicht,
};
use oberflaeche::bilder::Fassung;
use uebersicht::*;

/// So viele große Fotos hält das Programm höchstens: das eine, das davor und fünf danach.
const BEREIT: usize = 7;

fn belegt(t: &Test) -> usize {
    let texturen = t.ctx.tex_manager();
    let texturen = texturen.read();
    texturen.allocated().map(|(_, m)| m.bytes_used()).sum()
}

/// Abnahme: Diashow über 200 Bilder ohne wachsenden Speicher.
#[test]
fn diashow_ueber_200_bilder_haelt_nur_die_naechsten() {
    let ordner = tempfile::tempdir().unwrap();
    let fotos = ordner.path().join("Fotos");
    foto(&fotos, "IMG_000.jpg", 90, 12);
    for nr in 1..200 {
        let neu = fotos.join(format!("IMG_{nr:03}.jpg"));
        fs::copy(fotos.join("IMG_000.jpg"), neu).unwrap();
    }
    let mut t = Test::starten(ordner);
    t.befehl(Befehl::NeueAuswahl);
    t.befehl(Befehl::OrdnerHinzufuegen(vec![fotos]));
    let ziel = t.ziel().to_string_lossy().into_owned();
    t.befehl(Befehl::ZielordnerSetzen(ziel));
    t.bis("Fotos gelesen", |t| t.z.fotos(t.a()).len() == 200);
    t.befehl(Befehl::Starten);
    // Hier geht es ums Zeigen, nicht ums Schreiben von 200 Bildern.
    let ids: Vec<_> = t.z.fotos(t.a()).iter().map(|f| f.id.clone()).collect();
    for id in ids {
        let stand = FotoStand {
            entscheidung: Some(Entscheidung::Ja),
            ..Default::default()
        };
        t.z.auswahlen[0].fotos.insert(id, stand);
    }
    t.z.einstellungen.bedienung.diashow.dauer = 2.0;
    t.taste(Key::G, OHNE);
    t.uhr_anhalten();
    t.links("dia");
    assert!(t.z.ansehen.diashow && t.z.vollbild);

    let reihe = t.z.ansehen.reihe.clone();
    assert_eq!(reihe.len(), 200);
    let mut gesehen = BTreeSet::new();
    let mut werte = Vec::new();
    for nr in 0..=200 {
        if nr == 3 {
            // Ein langsamer Rechner braucht für die Bilder länger, als eins zu sehen ist
            std::thread::sleep(Duration::from_millis(2100));
            t.warten();
        }
        let hier = reihe[nr % 200].clone();
        // Erst messen, wenn alles bereitliegt, sonst zählt nur, wie schnell der Rechner gerade ist
        let anzahl = if nr == 0 { BEREIT - 1 } else { BEREIT };
        t.bis("Bilder bereit", |t| {
            let gross = t.arbeiter.fotos().count();
            assert!(gross <= BEREIT, "{gross} große Fotos bei Bild {nr}");
            let da = |f| t.bilder.da(f, Fassung::Original);
            t.z.ansehen.gross.as_ref() == Some(&hier)
                && t.arbeiter.fotos().filter(|(f, _)| da(f)).count() == anzahl
        });
        gesehen.insert(hier);
        werte.push(belegt(&t));
        t.voraus += 2.0;
        t.warten();
    }
    assert_eq!(gesehen.len(), 200);
    let am_meisten = |werte: &[usize]| *werte.iter().max().unwrap();
    let (anfang, ende) = (am_meisten(&werte[1..40]), am_meisten(&werte[160..]));
    println!(
        "Texturen: {} KB am Anfang, {} KB am Ende",
        anfang / 1024,
        ende / 1024
    );
    assert!(ende <= anfang + anfang / 20, "{anfang} {ende}");
}

/// Drehen in der großen Ansicht ändert das fertige Bild, nicht das Original.
#[test]
fn drehen_in_der_grossen_ansicht_schreibt_das_bild_neu() {
    let mut t = Test::ansehen();
    let originale = dateien(&t.fotos(), true);
    let vorher = dateien(&t.ziel(), false);
    let name = namen(&vorher)[0].to_owned();
    t.links("gross:0");
    let foto = t.z.ansehen.gross.clone().unwrap();
    t.links("gw:rot");
    t.taste(Key::H, OHNE);
    let b = t.z.bearbeitung(t.a(), &foto);
    assert_eq!((b.drehung, b.lage), (1, Lage::Hochkant));
    let hochkant = name.replace("Quer/", "Hochkant/");
    t.bis("neu geschrieben", |t| {
        !t.arbeiter.gleicht_ab(&t.a().id) && dateien(&t.ziel(), false).contains_key(&hochkant)
    });
    let danach = dateien(&t.ziel(), false);
    assert_eq!(danach.len(), vorher.len());
    assert!(!danach.contains_key(&name));
    assert_eq!(dateien(&t.fotos(), true), originale);
    t.taste(Key::Escape, OHNE);
    assert_eq!(t.z.ansicht, Ansicht::Ansehen);
}
