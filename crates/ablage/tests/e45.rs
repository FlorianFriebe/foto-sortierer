//! Abnahmetests für Paket E45: Stand aus dem Bilderrahmen-Swiper lesen.
#![allow(clippy::unwrap_used)]
#![allow(clippy::disallowed_methods)] // legt Testdateien an

mod vorgaenger;

use std::fs;
use std::path::Path;

use ablage::uebernahme::{Fund, Uebernahme, finden, uebernehmen};
use chrono::{NaiveDate, NaiveDateTime};
use kern::auswahl::{Auswahl, Datumsformat, Entscheidung, FotoStand, Lage, Rand, ZeitraumArt};
use kern::einstellungen::Thema;
use kern::uebernahme::{Fehlt, Stammt, fehlt_noch};
use kern::zuschnitt::{Zuschnitt, lage};

use vorgaenger::{FORTSCHRITT, FOTOS, abbild, anlegen, einstellungen, quelle, sicherung};

struct Test(tempfile::TempDir);

impl Test {
    fn neu() -> Self {
        let ordner = tempfile::tempdir().unwrap();
        anlegen(ordner.path(), &|ordner, name, _| {
            fs::create_dir_all(ordner).unwrap();
            fs::write(ordner.join(name), name).unwrap();
        });
        Self(ordner)
    }

    fn wurzel(&self) -> &Path {
        self.0.path()
    }

    /// Übernimmt und prüft dabei, dass beim Vorgänger alles beim Alten bleibt. Im Rest steht danach
    /// alles, was auch die Karte nennt.
    fn los(&self) -> Uebernahme {
        let mut alles = self.versuchen().unwrap();
        alles.rest.extend(fehlt_noch(&alles.auswahlen));
        alles
    }

    fn versuchen(&self) -> Result<Uebernahme, String> {
        let vorher = abbild(self.wurzel());
        let quelle = quelle(self.wurzel());
        finden(&quelle);
        let alles = uebernehmen(&quelle, &masse, jetzt());
        assert!(vorher == abbild(self.wurzel()), "nur gelesen");
        alles
    }

    fn finden(&self) -> Fund {
        finden(&quelle(self.wurzel()))
    }
}

fn masse(foto: &Path) -> Option<(u32, u32)> {
    let name = foto.file_name()?;
    let bekannt = FOTOS.iter().find(|(_, n, _)| name == *n);
    // Was auf dem Stick liegt, ist quer.
    Some(bekannt.map_or((600, 400), |(_, _, groesse)| *groesse))
}

fn jetzt() -> NaiveDateTime {
    let tag = NaiveDate::from_ymd_opt(2100, 1, 1).unwrap();
    tag.and_hms_opt(12, 0, 0).unwrap()
}

fn auswahl<'a>(alles: &'a Uebernahme, name: &str) -> &'a Auswahl {
    let namen: Vec<_> = alles.auswahlen.iter().map(|a| &a.name).collect();
    let gefunden = alles.auswahlen.iter().find(|a| a.name == name);
    gefunden.unwrap_or_else(|| panic!("{name} fehlt: {namen:?}"))
}

fn foto<'a>(a: &'a Auswahl, name: &str) -> &'a FotoStand {
    let hier = |id: &str| id.to_lowercase().contains(&name.to_lowercase());
    let (_, stand) = a.fotos.iter().find(|(id, _)| hier(id.als_text())).unwrap();
    stand
}

fn ausschnitt(a: &Auswahl, name: &str) -> Zuschnitt {
    let b = foto(a, name).bearbeitung.clone().unwrap();
    lage(
        masse(Path::new(&format!("{name}.jpg"))).unwrap(),
        &b,
        &a.rahmen,
    )
}

fn fehlt(a: &Auswahl) -> Fehlt {
    Stammt::von(&a.ordner[0]).unwrap().fehlt
}

fn nah(ist: f32, soll: f32) {
    assert!((ist - soll).abs() < 0.002, "{ist} statt {soll}");
}

fn nennt(rest: &[String], was: &str) {
    assert!(rest.iter().any(|r| r.contains(was)), "{was}: {rest:?}");
}

#[test]
fn die_karte_nennt_zahlen() {
    let t = Test::neu();
    let soll = Fund {
        auswahlen: 3,
        ja: 7,
        nein: 4,
        bearbeitet: 4,
        orte: 1,
        stile: 1,
        vorlagen: 2,
        tasten: 2,
        unlesbar: vec![],
    };
    assert_eq!(t.finden(), soll);
    let leer = tempfile::tempdir().unwrap();
    assert!(finden(&quelle(leer.path())).ist_leer(), "nie gelaufen");
    assert_eq!(fs::read_dir(leer.path()).unwrap().count(), 0);
}

#[test]
fn auswahlen_kommen_mit_allem_was_entschieden_ist() {
    let t = Test::neu();
    let alles = t.los();
    assert_eq!(alles.auswahlen.len(), 3);
    let a = auswahl(&alles, "Sommer 2025");
    assert_eq!(
        a.geaendert.and_utc().timestamp() / 86_400,
        1_753_000_000 / 86_400
    );
    assert_eq!((a.rahmen.breite, a.rahmen.hoehe), (1280, 800));
    assert!(!a.volle_aufloesung);
    assert_eq!(a.ziel, Some(60));
    assert_eq!(a.ablage.ort, "", "der alte Zielordner bleibt dem Vorgänger");
    assert!(a.ablage.hoechstgroesse_an);
    nah(a.ablage.hoechstgroesse_mb, 2.0);
    let tag = |m, t| NaiveDate::from_ymd_opt(2025, m, t);
    assert_eq!(a.zeitraum.art, ZeitraumArt::Eigener);
    assert_eq!((a.zeitraum.von, a.zeitraum.bis), (tag(5, 1), tag(8, 31)));
    assert!(a.text.an && a.text.ort && a.text.notiz && a.text.datum);
    assert_eq!(a.text.datumsformat, Datumsformat::Lang);
    assert_eq!(a.text.platz, [0.5, 1.0]);

    let orte: Vec<_> = a.ordner.iter().map(|o| o.ort.as_str()).collect();
    assert_eq!(orte, ["Ostsee", "Berge"]);
    assert!(a.ordner[0].stil.is_none() && a.ordner[1].stil.is_some());
    assert_eq!(
        foto(a, "IMG_11").bearbeitung.as_ref().unwrap().textplatz,
        Some([1.0, 0.0])
    );

    // Der Platz aus dem Stil von „Berge“ gilt auch für Fotos, die erst noch behalten werden.
    let platz: Vec<_> = a.ordner.iter().map(|o| o.textplatz).collect();
    assert_eq!(platz, [None, Some([1.0, 0.0])]);

    let wie = |name| foto(a, name).entscheidung;
    for name in ["IMG_01", "IMG_02", "IMG_11", "IMG_12"] {
        assert_eq!(wie(name), Some(Entscheidung::Ja), "{name}");
    }
    for name in ["IMG_03", "IMG_13"] {
        assert_eq!(wie(name), Some(Entscheidung::Nein), "{name}");
    }
    assert_eq!(
        wie("IMG_04"),
        Some(Entscheidung::Nein),
        "im Zielordner gelöscht"
    );
    assert_eq!(a.fotos.len(), 7, "IMG_05 und IMG_06 sind offen");
    assert!(
        a.aktuell
            .as_ref()
            .unwrap()
            .als_text()
            .to_lowercase()
            .contains("img_05")
    );
    assert_eq!(a.verlauf.len(), 7, "Rückgängig geht weiter zurück");

    let oma = auswahl(&alles, "Oma");
    assert!(oma.volle_aufloesung);
    assert_eq!(oma.ziel, None);
    nah(
        oma.rahmen.breite as f32 / oma.rahmen.hoehe as f32,
        4.0 / 3.0,
    );
    assert_eq!(foto(oma, "IMG_21").bearbeitung.as_ref().unwrap().drehung, 2);
}

/// Dieselbe Rechnung wie `crop_rect` im Vorgänger.
#[test]
fn ausschnitte_zeigen_dieselbe_stelle() {
    let t = Test::neu();
    let alles = t.los();
    let a = auswahl(&alles, "Sommer 2025");
    // Querformat 600 × 400 auf 1280 × 800: volle Breite, mittig
    let z = ausschnitt(a, "IMG_01");
    nah(z.breite, 1.0);
    nah(z.hoehe, 600.0 / 1.6 / 400.0);
    nah(z.y, (1.0 - z.hoehe) / 2.0);
    // Hochkant 400 × 600, 1,3-fach, Mitte bei 0,5 und 0,4
    let z = ausschnitt(a, "IMG_02");
    let (breite, hoehe) = (375.0 / 1.3, 600.0 / 1.3);
    nah(z.breite, breite / 400.0);
    nah(z.hoehe, hoehe / 600.0);
    nah(z.x + z.breite / 2.0, 0.5);
    nah(z.y + z.hoehe / 2.0, 0.4);

    let b = foto(a, "IMG_11").bearbeitung.as_ref().unwrap();
    nah(b.begradigen, 2.5);
    assert_eq!((b.licht.hell, b.licht.kontrast), (10, -5));
    let b = foto(a, "IMG_12").bearbeitung.as_ref().unwrap();
    assert_eq!((b.lage, b.rand), (Lage::Ganz, Rand::Weiss));
}

#[test]
fn einstellungen_stile_vorlagen_und_tasten_kommen_mit() {
    let t = Test::neu();
    let e = t.los().einstellungen;
    assert_eq!(e.aussehen.thema, Thema::Dunkel);
    assert_eq!(e.aussehen.schriftgroesse, 110);
    nah(e.bedienung.diashow.dauer, 5.0);
    assert!(e.bedienung.diashow.datum);
    assert_eq!(e.rand, Rand::Schwarz);
    let stile: Vec<_> = e.stile.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(stile, ["Mein Stil"]);
    let vorlagen: Vec<_> = e.vorlagen.iter().map(|v| v.name.as_str()).collect();
    assert_eq!(vorlagen, ["Wohnzimmer", "Oma"]);
    assert!(e.vorlagen.iter().all(|v| v.vorgaben.ablage.ort.is_empty()));
    assert_eq!(e.tasten["ja"], ["J", "ArrowRight"]);
    assert_eq!(e.tasten["text"], ["X"]);
    assert_eq!(e.tasten.len(), 2);
}

/// Der Stick mit zwei entschiedenen Fotos steckt nicht. Beim zweiten Mal ist er da.
#[test]
fn fehlender_ordner_wird_genannt_und_beim_naechsten_mal_nachgeholt() {
    let t = Test::neu();
    let alles = t.los();
    assert_eq!(alles.rest.len(), 1, "{:?}", alles.rest);
    nennt(&alles.rest, "Nicht erreichbar");
    let a = auswahl(&alles, "Wohnzimmer");
    assert!(a.fotos.is_empty());
    assert_eq!(fehlt(a), Fehlt::Ordner);

    let stick = t.wurzel().join("Stick/Alt");
    fs::create_dir_all(&stick).unwrap();
    for name in ["IMG_31.jpg", "IMG_32.jpg"] {
        fs::write(stick.join(name), name).unwrap();
    }
    let nochmal = t.los();
    assert_eq!(nochmal.rest, [""; 0]);
    let b = auswahl(&nochmal, "Wohnzimmer");
    assert_eq!((b.fotos.len(), &b.id), (2, &a.id));
    assert_eq!(fehlt(b), Fehlt::Nichts);
    let ids = |u: &Uebernahme| {
        let mut ids: Vec<_> = u.auswahlen.iter().map(|a| a.id.clone()).collect();
        ids.sort();
        ids
    };
    assert_eq!(ids(&alles), ids(&nochmal), "nichts entsteht doppelt");
}

#[test]
fn kaputter_fortschritt_kommt_aus_der_sicherung() {
    let t = Test::neu();
    let ziel = t.wurzel().join("Rahmen Wohnzimmer");
    let datei = ziel.join(FORTSCHRITT);
    let halb = fs::read(&datei).unwrap();
    fs::write(&datei, &halb[..halb.len() / 2]).unwrap();
    assert_eq!(auswahl(&t.los(), "Sommer 2025").fotos.len(), 7);

    // Auch die Sicherung ist hin: Die andere Auswahl kommt trotzdem.
    fs::write(sicherung(t.wurzel(), &ziel), "{").unwrap();
    let alles = t.los();
    nennt(&alles.rest, "auch nicht aus der Sicherung");
    nennt(&t.finden().unlesbar, "auch nicht aus der Sicherung");
    assert!(auswahl(&alles, "Sommer 2025").fotos.is_empty());
    assert_eq!(auswahl(&alles, "Oma").fotos.len(), 2);
}

#[test]
fn ohne_einstellungen_gelten_die_entscheidungen() {
    let t = Test::neu();
    fs::remove_file(einstellungen(t.wurzel())).unwrap();
    let alles = t.los();
    nennt(&alles.rest, "Die Einstellungen fehlen");
    // Die Zielordner verraten die fertigen Bilder in der Sicherung.
    let ja: usize = alles
        .auswahlen
        .iter()
        .flat_map(|a| a.fotos.values())
        .filter(|f| f.entscheidung == Some(Entscheidung::Ja))
        .count();
    assert_eq!(ja, 5);
}

/// Unlesbar sind sie auch, während er speichert. Dann kommt nichts ersatzweise herüber.
#[test]
fn mit_unlesbaren_einstellungen_kommt_nichts() {
    for kaputt in ["({", "{\"app\": \"(roots:[\"}"] {
        let t = Test::neu();
        fs::write(einstellungen(t.wurzel()), kaputt).unwrap();
        let grund = t.versuchen().unwrap_err();
        assert!(grund.contains("lassen sich gerade nicht lesen"), "{grund}");
        assert_eq!(t.finden().unlesbar, [grund]);
    }
}

/// Eine kaputte Angabe nimmt die anderen nicht mit.
#[test]
fn kaputte_teile_werden_einzeln_genannt() {
    let t = Test::neu();
    let pfad = einstellungen(t.wurzel());
    let text = fs::read_to_string(&pfad).unwrap();
    let kaputt = text
        .replace("places:{", "places:[7],alt:{")
        .replace("updated:1751000000", r#"updated:\"gestern\""#);
    assert_ne!(text, kaputt);
    fs::write(&pfad, kaputt).unwrap();
    let datei = t.wurzel().join("Rahmen Wohnzimmer").join(FORTSCHRITT);
    let text = fs::read_to_string(&datei).unwrap();
    let mut stand: serde_json::Value = serde_json::from_str(&text).unwrap();
    for (pfad, eintrag) in stand["bilder"].as_object_mut().unwrap() {
        if pfad.ends_with("IMG_01.jpg") {
            eintrag["edit"] = "kaputt".into();
        } else if pfad.ends_with("IMG_03.jpg") {
            eintrag["d"] = "vielleicht".into();
        } else if pfad.ends_with("IMG_13.jpg") {
            *eintrag = 5.into();
        }
    }
    fs::write(&datei, stand.to_string()).unwrap();
    fs::remove_file(t.wurzel().join("Fotos/Berge/IMG_11.jpg")).unwrap();

    let alles = t.los();
    for was in [
        "Orte",
        "Auswahl Nummer 2",
        "beschädigter Bearbeitung",
        "unbekannter Entscheidung",
        "Beschädigte Einträge",
        "fehlt 1 entschiedenes Foto",
    ] {
        nennt(&alles.rest, was);
    }
    let a = auswahl(&alles, "Sommer 2025");
    assert_eq!(a.ordner[0].ort, "Meer", "ohne Ort gilt der Ordner");
    let ja = foto(a, "IMG_01");
    assert_eq!(ja.entscheidung, Some(Entscheidung::Ja));
    assert!(ja.bearbeitung.is_none());
    assert_eq!(a.fotos.len(), 4, "01, 02, 04 und 12");
    assert_eq!(
        auswahl(&alles, "Oma").fotos.len(),
        2,
        "auch ohne ihre Auswahl"
    );
}

/// Wer nach dem Übernehmen damit weiterarbeitet, sieht seine fertigen Bilder nicht als Fotos.
#[test]
fn fertige_bilder_des_vorgaengers_sind_keine_fotos() {
    let t = Test::neu();
    let fund = ablage::suche::ordner_lesen(t.wurzel(), &[], &mut || true).unwrap();
    assert_eq!(fund.fotos.len(), FOTOS.len());
}
