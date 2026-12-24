//! Fertige Bilder ansehen mit echten Dateien (D38): nachbearbeiten, entfernen, zurückholen und
//! exportieren. Nur die Dialoge von Windows beantwortet der Test.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen
#![allow(clippy::disallowed_methods)] // schreibt nur in einen Ordner, der danach verschwindet

mod uebersicht;

use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};

use eframe::egui::{Key, PointerButton};
use kern::{
    auswahl::Baustein,
    befehl::Befehl,
    zustand::{Ansicht, Werkzeug},
};
use uebersicht::*;

/// S50: Das Bild ändert sich, die Datei heißt weiter so.
#[test]
fn nachbearbeiten_laesst_den_dateinamen() {
    let mut t = Test::ansehen();
    let originale = dateien(&t.fotos(), true);
    let vorher = dateien(&t.ziel(), false);
    t.links("nach:1");
    assert_eq!(t.z.ansicht, Ansicht::Aussuchen);
    t.befehl(Befehl::ZoomSetzen(2.0));
    t.links("go:ansehen");
    assert_eq!(t.z.ansicht, Ansicht::Ansehen);
    let name = "Quer/2025-07-13_IMG_2.jpg";
    t.bis("neu geschrieben", |t| {
        let da = dateien(&t.ziel(), false);
        da.get(name).is_some_and(|d| d.0 != vorher[name].0)
    });
    t.bis("fertig", |t| !t.arbeiter.gleicht_ab(&t.a().id));
    let nachher = dateien(&t.ziel(), false);
    assert_eq!(namen(&nachher), namen(&vorher));
    for (name, datei) in &nachher {
        assert_eq!(datei == &vorher[name], !name.contains("IMG_2"), "{name}");
    }
    assert_eq!(dateien(&t.fotos(), true), originale);
}

/// S51: Entferntes liegt im Papierkorb und kommt mit Rückgängig genauso zurück.
#[test]
fn entfernte_gehen_in_den_papierkorb_und_kommen_zurueck() {
    let mut t = Test::ansehen();
    let originale = dateien(&t.fotos(), true);
    let vorher = dateien(&t.ziel(), false);
    let strg = |t: &mut Test, teil| t.klick(teil, PointerButton::Primary, STRG);
    strg(&mut t, "gross:0");
    strg(&mut t, "gross:2");
    t.links("raus");
    t.bis("entfernt", |t| dateien(&t.ziel(), false).len() == 1);
    t.bis("fertig", |t| !t.arbeiter.gleicht_ab(&t.a().id));
    let papierkorb = dateien(&t.ziel().join(".papierkorb"), true);
    let weg = vorher.iter().filter(|(name, _)| !name.contains("IMG_2"));
    for (name, (inhalt, _)) in weg {
        let da = papierkorb.values().any(|(b, _)| b == inhalt);
        assert!(da, "{name} liegt nicht im Papierkorb");
    }
    t.taste(Key::Z, STRG);
    t.bis("wieder da", |t| dateien(&t.ziel(), false) == vorher);
    assert_eq!(dateien(&t.fotos(), true), originale);
}

/// S52 und S54: Markierte, sonst alle Gezeigten. Was am Zielort liegt, bleibt.
#[test]
fn exportieren_ueberschreibt_nichts() {
    let mut t = Test::ansehen();
    let fertige = dateien(&t.ziel(), false);
    let inhalt = |quer: &str| fertige[&format!("Quer/{quer}")].0.clone();
    let stick = t.stick();
    fs::create_dir_all(&stick).unwrap();
    fs::write(stick.join("2025-07-12_IMG_1.jpg"), "fremd").unwrap();

    t.klick("gross:0", PointerButton::Primary, STRG);
    t.links("export");
    t.export_abwarten(1);
    let da = dateien(&stick, true);
    let (eins, zwei) = ("2025-07-12_IMG_1.jpg", "2025-07-12_IMG_1 (2).jpg");
    assert_eq!(namen(&da), [zwei, eins]);
    assert_eq!(da[eins].0, b"fremd");
    assert_eq!(da[zwei].0, inhalt(eins));

    // Ohne Markierung alle Gezeigten, hier über das Menü am Bild
    t.taste(Key::Escape, OHNE);
    t.klick("gross:1", PointerButton::Secondary, OHNE);
    t.links("menue-export");
    t.export_abwarten(3);
    let danach = dateien(&stick, true);
    assert_eq!(danach.len(), 5);
    for (name, datei) in &da {
        assert_eq!(&danach[name], datei, "{name} bleibt, wie es war");
    }
    assert_eq!(dateien(&t.ziel(), false), fertige);

    t.links("zielordner");
    assert_eq!(t.geoeffnet, [t.ziel().to_string_lossy()]);
}

/// Gleich nach dem letzten Ja ist noch nicht jedes Bild fertig. Der Export wartet darauf.
#[test]
fn export_nimmt_auch_mit_was_gerade_erst_entsteht() {
    let mut t = Test::neu();
    t.taste(Key::G, OHNE);
    t.taste(Key::A, STRG);
    t.links("export");
    t.export_abwarten(3);
    assert_eq!(dateien(&t.stick(), true).len(), 3);
}

/// Gegenprüfung zu #116: Mitten im Export zählt das Programm neu durch, und dieselben Namen gehören
/// danach zu anderen Bildern. Am Exportort liegt trotzdem jedes genau einmal.
#[test]
fn durchzaehlen_waehrend_des_exports_vertauscht_nichts() {
    let mut t = Test::neu();
    t.z.auswahlen[0].ablage.name.teile = vec![Baustein::Nummer];
    t.taste(Key::G, OHNE);
    let fertig = |t: &Test, anzahl| {
        let (da, a) = (dateien(&t.ziel(), false), t.a());
        let passt = |f: &String| da.contains_key(f);
        let bekannt = a.fotos.values().filter_map(|f| f.datei.as_ref());
        da.len() == anzahl && bekannt.filter(|f| passt(f)).count() == anzahl
    };
    t.bis("drei fertige Bilder", |t| {
        fertig(t, 3) && !t.arbeiter.gleicht_ab(&t.a().id)
    });
    t.links("raus:0");
    t.bis("zwei fertige Bilder", |t| {
        fertig(t, 2) && !t.arbeiter.gleicht_ab(&t.a().id)
    });
    let vorher = dateien(&t.ziel(), false);

    let auf = t.export_anhalten(1);
    t.taste(Key::A, STRG);
    t.links("export");
    t.bis("ein Bild kopiert", |t| {
        t.z.export.as_ref().is_some_and(|e| e.fertig == 1)
    });
    t.links("go:aussuchen");
    t.links("go:ansehen");
    // Ohne den Export wäre in dieser Zeit längst durchgezählt.
    let beginn = Instant::now();
    while beginn.elapsed() < Duration::from_millis(1500) && t.arbeiter.gleicht_ab(&t.a().id) {
        std::thread::sleep(Duration::from_millis(5));
        t.bild(OHNE, vec![]);
    }
    auf.send(()).unwrap();
    t.bis("Export", |t| t.z.export.is_none());

    let bilder = |ordner: &Path| -> Vec<_> {
        let mut alle: Vec<_> = dateien(ordner, false).into_values().map(|d| d.0).collect();
        alle.sort();
        alle
    };
    let mut soll: Vec<_> = vorher.values().map(|d| d.0.clone()).collect();
    soll.sort();
    assert!(bilder(&t.stick()) == soll, "{:?}", t.hinweise.last());
    t.export_abwarten(2);
    // Danach holt das Programm das Durchzählen nach.
    t.bis("durchgezählt", |t| {
        !t.arbeiter.gleicht_ab(&t.a().id) && fertig(t, 2)
    });
    assert_ne!(namen(&dateien(&t.ziel(), false)), namen(&vorher));
    assert!(bilder(&t.ziel()) == soll);
}

/// S6: Im Menü einer Ordnerkachel, nur die Bilder aus diesem Ordner.
#[test]
fn kachelmenue_exportiert_einen_ordner() {
    let mut t = Test::ansehen();
    t.links("go:ordner");
    assert_eq!(t.z.ansicht, Ansicht::Ordner);
    let berge = t.a().ordner.iter().position(|o| o.name() == "Berge");
    let kachel = format!("ordner:{}", berge.unwrap());
    t.klick(&kachel, PointerButton::Secondary, OHNE);
    t.links("export");
    t.export_abwarten(1);
    let da = dateien(&t.stick(), true);
    assert_eq!(namen(&da), ["2025-07-14_IMG_3.jpg"]);
}

/// Der ganze Weg im Programm: aussuchen, ansehen, entfernen, zurückholen, exportieren, neu starten.
#[test]
fn vom_aussuchen_bis_nach_dem_neustart() {
    let mut t = Test::neu();
    t.vorerst = true;
    let originale = dateien(&t.fotos(), true);
    t.links("go:ansehen");
    t.bis("drei fertige Bilder", |t| {
        dateien(&t.ziel(), false).len() == 3 && !t.arbeiter.gleicht_ab(&t.a().id)
    });
    let fertige = dateien(&t.ziel(), false);

    // Bearbeiten öffnet den Zuschnitt, aus der großen Ansicht mit Rückweg zum selben Bild.
    t.links("nach:0");
    assert_eq!(t.z.ansicht, Ansicht::Aussuchen);
    assert_eq!(t.z.werkzeug, Some(Werkzeug::Zuschnitt));
    t.links("go:ansehen");
    assert_eq!(t.z.ansicht, Ansicht::Ansehen);
    t.links("gross:1");
    let gross = t.z.ansehen.gross.clone();
    assert!(gross.is_some());
    t.taste(Key::Z, OHNE);
    assert_eq!(t.z.werkzeug, Some(Werkzeug::Zuschnitt));
    t.taste(Key::Escape, OHNE);
    assert_eq!(
        (t.z.ansicht, &t.z.ansehen.gross),
        (Ansicht::Ansehen, &gross)
    );
    t.taste(Key::Escape, OHNE);

    // Groß und als Diashow, danach geht es in der Übersicht weiter.
    for teil in ["gross:0", "dia"] {
        t.links(teil);
        assert!(t.z.ansehen.gross.is_some(), "{teil}");
        t.taste(Key::Escape, OHNE);
        assert!(t.z.ansehen.gross.is_none(), "{teil}");
    }

    t.links("raus:0");
    t.bis("eins weniger", |t| dateien(&t.ziel(), false).len() == 2);
    t.taste(Key::Z, STRG);
    t.bis("wieder da", |t| dateien(&t.ziel(), false) == fertige);
    t.links("raus:2");
    t.bis("Berge entfernt", |t| dateien(&t.ziel(), false).len() == 2);
    t.taste(Key::A, STRG);
    t.links("export");
    t.export_abwarten(2);
    assert_eq!(dateien(&t.stick(), true).len(), 2);

    let geblieben = dateien(&t.ziel(), false);
    let mut t = t.neu_starten();
    assert_eq!(t.z.ansicht, Ansicht::Start);
    let auswahl = t.z.auswahlen[0].id.clone();
    t.arbeiter.start_ordner_lesen(&t.z);
    t.befehl(Befehl::Weitermachen(auswahl));
    t.taste(Key::G, OHNE);
    assert_eq!(t.z.ansicht, Ansicht::Ansehen);
    t.bis("zwei Bilder zu sehen", |t| t.z.gezeigte(t.a()).len() == 2);
    t.bis("fertig", |t| !t.arbeiter.gleicht_ab(&t.a().id));
    assert_eq!(
        dateien(&t.ziel(), false),
        geblieben,
        "nichts neu geschrieben"
    );
    // Es geht weiter wie vorher, und beim zweiten Export kommt nichts um.
    let vorher = dateien(&t.stick(), true);
    t.taste(Key::A, STRG);
    t.links("export");
    t.export_abwarten(2);
    let danach = dateien(&t.stick(), true);
    assert_eq!(danach.len(), 4);
    assert!(vorher.iter().all(|(name, datei)| danach[name] == *datei));
    assert_eq!(dateien(&t.fotos(), true), originale);
}
