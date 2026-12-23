//! Dateinamen, Zeitraum, Rahmen und Dateigröße.
#![allow(clippy::unwrap_used)]

use std::cmp::Ordering;
use std::path::PathBuf;

use chrono::NaiveDate;
use kern::auswahl::*;
use kern::groesse::{bild_mb, schaetzen};
use kern::namen::{Angaben, LAENGSTENS, dateiname, eindeutig, natuerlich, vorlage};
use kern::rahmen::{ausgabe, deckung, verhaeltnis_text};
use kern::zeitraum::{Monat, saeulen, spanne};
use kern::zuschnitt::lage;
use kern::zustand::FotoInfo;

fn tag(j: i32, m: u32, t: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(j, m, t).unwrap()
}

fn foto(name: &str, datum: bool) -> FotoInfo {
    FotoInfo {
        id: FotoId::neu(name, 1, 1),
        pfad: PathBuf::from(name),
        name: name.into(),
        breite: 3000,
        hoehe: 2000,
        zeit: tag(2025, 7, 2).and_hms_opt(9, 5, 7).unwrap(),
        aufnahme_bekannt: datum,
        geaendert: 0,
        aehnlich: None,
        verwackelt: false,
        vorschlag: None,
    }
}

#[test]
fn dateinamen_nach_tabelle() {
    use Baustein::*;
    use Trenner::*;
    // Bausteine, Trenner, eigener Text, Ort, Original, mit Datum, erwartet
    type Zeile<'a> = (
        &'a [Baustein],
        Trenner,
        &'a str,
        &'a str,
        &'a str,
        bool,
        &'a str,
    );
    let alle: &[Baustein] = &[
        Datum,
        Uhrzeit,
        Originalname,
        EigenerName,
        Nummer,
        Ordner,
        Ort,
    ];
    let tabelle: &[Zeile] = &[
        // jeder Baustein allein
        (&[Datum], Unterstrich, "", "", "IMG_1", true, "2025-07-02"),
        (&[Uhrzeit], Unterstrich, "", "", "IMG_1", true, "090507"),
        (&[Originalname], Unterstrich, "", "", "IMG_1", true, "IMG_1"),
        (&[EigenerName], Unterstrich, "Oma", "", "IMG_1", true, "Oma"),
        (&[Nummer], Unterstrich, "", "", "IMG_1", true, "007"),
        (
            &[Ordner],
            Unterstrich,
            "",
            "",
            "IMG_1",
            true,
            "Sommer am Meer",
        ),
        (&[Ort], Unterstrich, "", "Tirol", "IMG_1", true, "Tirol"),
        // die Vorlagen
        (
            &[Datum, Originalname],
            Unterstrich,
            "",
            "",
            "IMG_1",
            true,
            "2025-07-02_IMG_1",
        ),
        (
            &[EigenerName, Nummer],
            Unterstrich,
            "Oma",
            "",
            "IMG_1",
            true,
            "Oma_007",
        ),
        // Trenner und Reihenfolge
        (
            &[Datum, Nummer],
            Bindestrich,
            "",
            "",
            "x",
            true,
            "2025-07-02-007",
        ),
        (
            &[Nummer, Datum],
            Bindestrich,
            "",
            "",
            "x",
            true,
            "007-2025-07-02",
        ),
        (
            &[Ort, Nummer],
            Leerzeichen,
            "",
            "Tirol",
            "x",
            true,
            "Tirol 007",
        ),
        (
            alle,
            Unterstrich,
            "Oma",
            "Tirol",
            "IMG_1",
            true,
            "2025-07-02_090507_IMG_1_Oma_007_Sommer am Meer_Tirol",
        ),
        (
            alle,
            Leerzeichen,
            "Oma",
            "Tirol",
            "IMG_1",
            true,
            "2025-07-02 090507 IMG_1 Oma 007 Sommer am Meer Tirol",
        ),
        // Leeres fällt weg, ohne doppelte Trenner
        (
            &[Datum, Ort, Nummer],
            Unterstrich,
            "",
            "",
            "x",
            true,
            "2025-07-02_007",
        ),
        (
            &[Ort, Datum],
            Unterstrich,
            "",
            "  ",
            "x",
            true,
            "2025-07-02",
        ),
        (&[Ort], Unterstrich, "", "", "IMG_1", true, "IMG_1"),
        (&[], Unterstrich, "", "", "IMG_1", true, "IMG_1"),
        (&[], Unterstrich, "", "", "", true, "Bild"),
        (&[Ort], Unterstrich, "", "", "***", true, "Bild"),
        // ohne eigenen Namen gilt der Name der Auswahl
        (&[EigenerName], Unterstrich, "", "", "x", true, "Wohnzimmer"),
        (
            &[EigenerName],
            Unterstrich,
            "???",
            "",
            "x",
            true,
            "Wohnzimmer",
        ),
        // ohne Aufnahmedatum
        (
            &[Datum, Originalname],
            Unterstrich,
            "",
            "",
            "IMG_1",
            false,
            "IMG_1",
        ),
        (
            &[Datum, Uhrzeit],
            Unterstrich,
            "",
            "",
            "IMG_1",
            false,
            "IMG_1",
        ),
        (&[Datum, Nummer], Unterstrich, "", "", "IMG_1", false, "007"),
        (
            &[Uhrzeit, Ort],
            Bindestrich,
            "",
            "Tirol",
            "x",
            false,
            "Tirol",
        ),
        // Umlaute, andere Schriften, Emojis
        (
            &[Originalname],
            Unterstrich,
            "",
            "",
            "Größe Äpfel ß",
            true,
            "Größe Äpfel ß",
        ),
        (
            &[Ort],
            Unterstrich,
            "",
            "Côte d’Azur",
            "x",
            true,
            "Côte d’Azur",
        ),
        (&[Ort], Unterstrich, "", "東京", "x", true, "東京"),
        (&[Ort], Unterstrich, "", "Αθήνα", "x", true, "Αθήνα"),
        (
            &[EigenerName, Nummer],
            Unterstrich,
            "Strand 🏖️",
            "",
            "x",
            true,
            "Strand 🏖️_007",
        ),
        (&[EigenerName], Unterstrich, "👨‍👩‍👧", "", "x", true, "👨‍👩‍👧"),
        // verbotene Zeichen
        (&[EigenerName], Unterstrich, "a/b\\c", "", "x", true, "abc"),
        (
            &[EigenerName],
            Unterstrich,
            "12:30 Uhr?",
            "",
            "x",
            true,
            "1230 Uhr",
        ),
        (
            &[EigenerName],
            Unterstrich,
            "<\"Oma\">|*",
            "",
            "x",
            true,
            "Oma",
        ),
        (
            &[EigenerName],
            Unterstrich,
            "../../Oma",
            "",
            "x",
            true,
            "....Oma",
        ),
        (
            &[EigenerName],
            Unterstrich,
            "Zeile\nzwei\tdrei",
            "",
            "x",
            true,
            "Zeile zwei drei",
        ),
        (
            &[EigenerName],
            Unterstrich,
            "Null\0zeichen",
            "",
            "x",
            true,
            "Nullzeichen",
        ),
        // Punkt und Leerzeichen am Ende
        (&[EigenerName], Unterstrich, "Oma.", "", "x", true, "Oma"),
        (
            &[EigenerName],
            Unterstrich,
            "Oma. . .",
            "",
            "x",
            true,
            "Oma",
        ),
        (&[EigenerName], Unterstrich, "...", "", "x", true, "Bild"),
        (&[EigenerName], Unterstrich, "  Oma  ", "", "x", true, "Oma"),
        (
            &[EigenerName, Nummer],
            Unterstrich,
            "Dr. ",
            "",
            "x",
            true,
            "Dr._007",
        ),
        (
            &[EigenerName],
            Unterstrich,
            ".versteckt",
            "",
            "x",
            true,
            ".versteckt",
        ),
        // Gerätenamen
        (&[EigenerName], Unterstrich, "CON", "", "x", true, "_CON"),
        (&[EigenerName], Unterstrich, "con", "", "x", true, "_con"),
        (&[EigenerName], Unterstrich, "NUL.", "", "x", true, "_NUL"),
        (
            &[EigenerName],
            Unterstrich,
            "nul.txt",
            "",
            "x",
            true,
            "_nul.txt",
        ),
        (&[EigenerName], Unterstrich, "Aux", "", "x", true, "_Aux"),
        (&[EigenerName], Unterstrich, "prn", "", "x", true, "_prn"),
        (&[EigenerName], Unterstrich, "COM1", "", "x", true, "_COM1"),
        (&[EigenerName], Unterstrich, "lpt9", "", "x", true, "_lpt9"),
        (&[EigenerName], Unterstrich, "COM²", "", "x", true, "_COM²"),
        (&[EigenerName], Unterstrich, "COM10", "", "x", true, "COM10"),
        (&[EigenerName], Unterstrich, "COM", "", "x", true, "COM"),
        (&[EigenerName], Unterstrich, "Conny", "", "x", true, "Conny"),
        (
            &[EigenerName],
            Unterstrich,
            "console",
            "",
            "x",
            true,
            "console",
        ),
        (
            &[EigenerName, Nummer],
            Unterstrich,
            "CON",
            "",
            "x",
            true,
            "CON_007",
        ),
        (&[Originalname], Unterstrich, "", "", "AUX", true, "_AUX"),
        (&[Ort], Unterstrich, "", "Nul", "x", true, "_Nul"),
        // Trenner aus dem Text bleiben
        (
            &[Originalname, Nummer],
            Unterstrich,
            "",
            "",
            "a_b-c d",
            true,
            "a_b-c d_007",
        ),
        (
            &[Originalname],
            Unterstrich,
            "",
            "",
            "IMG.2025.07",
            true,
            "IMG.2025.07",
        ),
    ];
    assert!(tabelle.len() >= 60, "{}", tabelle.len());
    for (teile, trenner, text, ort, original, datum, erwartet) in tabelle {
        let name = NameEinst {
            teile: teile.to_vec(),
            text: (*text).into(),
            trenner: *trenner,
            start: 5,
            stellen: 3,
        };
        let foto = foto(original, *datum);
        let ist = dateiname(
            &name,
            Angaben {
                foto: &foto,
                platz: 2,
                ordner: "Sommer am Meer",
                ort,
                auswahl: "Wohnzimmer",
            },
        );
        assert_eq!(ist, *erwartet, "{teile:?} {text:?} {original:?}");
    }
}

#[test]
fn lange_namen_behalten_datum_und_nummer() {
    let mut name = NameEinst {
        teile: vec![Baustein::Datum, Baustein::EigenerName, Baustein::Nummer],
        text: "ä".repeat(300),
        ..NameEinst::default()
    };
    let foto = foto("x", true);
    let angaben = Angaben {
        foto: &foto,
        platz: 0,
        ordner: "",
        ort: "",
        auswahl: "",
    };
    let lang = dateiname(&name, angaben);
    assert_eq!(lang.chars().count(), LAENGSTENS);
    assert!(lang.starts_with("2025-07-02_ää") && lang.ends_with("ä_001"));
    name.stellen = 1;
    name.start = 99_999;
    assert!(dateiname(&name, angaben).ends_with("_99999"));

    let belegt = |n: &str| n == lang || n.ends_with("(2)");
    let frei = eindeutig(&lang, belegt);
    assert_eq!(frei.chars().count(), LAENGSTENS);
    assert!(frei.ends_with(" (3)"));
    assert_eq!(eindeutig("Oma", |_| false), "Oma");
    assert_eq!(eindeutig("Oma", |n| n == "Oma"), "Oma (2)");
}

#[test]
fn vorlagen_werden_erkannt() {
    let mut name = NameEinst::default();
    assert_eq!(vorlage(&name), Some("Datum und Originalname"));
    name.teile = vec![Baustein::Nummer];
    assert_eq!(vorlage(&name), Some("Nur Nummer"));
    name.teile.push(Baustein::Ort);
    assert_eq!(vorlage(&name), None);
}

#[test]
fn namen_sortieren_wie_im_explorer() {
    let mut namen = vec!["Bild 10", "bild 2", "Bild 1", "Bild 02a", "Ast", "Bild"];
    namen.sort_by(|a, b| natuerlich(a, b));
    assert_eq!(
        namen,
        ["Ast", "Bild", "Bild 1", "bild 2", "Bild 02a", "Bild 10"]
    );
    let riesig = ["9".repeat(40), format!("1{}", "0".repeat(40))];
    assert_eq!(natuerlich(&riesig[0], &riesig[1]), Ordering::Less);
    assert_eq!(natuerlich("a", "a"), Ordering::Equal);
}

#[test]
fn monate_und_jahre_haben_scharfe_grenzen() {
    let heute = tag(2025, 3, 1);
    let mut z = Zeitraum::neu(heute);
    let drin = |z: &Zeitraum, j, m, t| z.enthaelt(tag(j, m, t), heute);
    z.art = ZeitraumArt::LetztesJahr;
    assert!(!drin(&z, 2023, 12, 31) && drin(&z, 2024, 1, 1));
    assert!(drin(&z, 2024, 12, 31) && !drin(&z, 2025, 1, 1));
    // Schaltjahr
    let februar = Monat {
        jahr: 2024,
        monat: 2,
    };
    assert_eq!(februar.letzter(), Some(tag(2024, 2, 29)));
    let m = z.aus_monaten(februar, februar);
    assert_eq!(m.art, ZeitraumArt::Monat);
    assert!(drin(&m, 2024, 2, 29) && !drin(&m, 2024, 3, 1) && !drin(&m, 2023, 2, 28));
    // Monate mit Zeitumstellung: örtliche Tage, nichts verschiebt sich
    let maerz = Monat {
        jahr: 2024,
        monat: 3,
    };
    let oktober = Monat {
        jahr: 2024,
        monat: 10,
    };
    // rückwärts gezogen
    let e = z.aus_monaten(oktober, maerz);
    assert_eq!(
        (e.von, e.bis),
        (Some(tag(2024, 3, 1)), Some(tag(2024, 10, 31)))
    );
    assert!(drin(&e, 2024, 3, 31) && drin(&e, 2024, 10, 27) && !drin(&e, 2024, 11, 1));
    // über den Jahreswechsel
    let dezember = Monat {
        jahr: 2023,
        monat: 12,
    };
    assert_eq!(dezember.letzter(), Some(tag(2023, 12, 31)));
}

#[test]
fn eigene_daten_werden_geordnet() {
    let mut z = Zeitraum::neu(tag(2026, 1, 1));
    z.art = ZeitraumArt::Eigener;
    // Von hinter Bis: Bis zieht mit, und umgekehrt
    let spaet = z.mit_von(Some(tag(2025, 12, 24)));
    assert_eq!(spaet.bis, Some(tag(2025, 12, 24)));
    let frueh = z.mit_bis(Some(tag(2024, 1, 1)));
    assert_eq!(frueh.von, Some(tag(2024, 1, 1)));
    let offen = z.mit_von(None);
    assert!(offen.enthaelt(tag(1990, 1, 1), tag(2026, 1, 1)));
}

#[test]
fn saeulen_zaehlen_auch_leere_monate() {
    let heute = tag(2026, 1, 1);
    let mut z = Zeitraum::neu(heute);
    z.art = ZeitraumArt::Jahr;
    z.jahr = 2025;
    let tage = [
        tag(2025, 2, 1),
        tag(2024, 11, 30),
        tag(2025, 2, 28),
        tag(2024, 11, 1),
    ];
    let s = saeulen(tage, &z, heute);
    let zahlen: Vec<_> = s
        .iter()
        .map(|s| (s.monat.jahr, s.monat.monat, s.fotos, s.gewaehlt))
        .collect();
    assert_eq!(
        zahlen,
        [
            (2024, 11, 2, 0),
            (2024, 12, 0, 0),
            (2025, 1, 0, 0),
            (2025, 2, 2, 2)
        ]
    );
    assert!(saeulen([], &z, heute).is_empty());
    assert_eq!(spanne(tage), "November 2024 bis Februar 2025");
    assert_eq!(spanne([tag(2025, 3, 1), tag(2025, 3, 9)]), "März 2025");
    assert_eq!(spanne([]), "");
}

#[test]
fn verhaeltnisse_haben_namen() {
    for (b, h, name) in [
        (1920, 1080, "16:9"),
        (3840, 2160, "16:9"),
        (1366, 768, "16:9"),
        (1280, 800, "16:10"),
        (1024, 768, "4:3"),
        (768, 1024, "4:3"),
        (1024, 600, "1,71:1"),
        (1850, 1000, "1,85:1"),
        (3000, 2000, "3:2"),
        (1280, 1024, "5:4"),
        (800, 800, "1:1"),
    ] {
        assert_eq!(verhaeltnis_text(b, h), name, "{b} × {h}");
    }
}

#[test]
fn ausgabe_fuellt_den_rahmen_und_vergroessert_nie() {
    let rahmen = Rahmen::default();
    let groesse =
        |foto, b: &Bearbeitung, voll| ausgabe(&lage(foto, b, &rahmen), foto, &rahmen, voll);
    let mut b = Bearbeitung::default();
    assert_eq!(groesse((6000, 4000), &b, false), (1920, 1080));
    assert_eq!(groesse((6000, 4000), &b, true), (6000, 3375));
    assert_eq!(groesse((800, 600), &b, false), (800, 450));
    b.lage = Lage::Hochkant;
    assert_eq!(groesse((4000, 6000), &b, false), (1080, 1920));
    b.drehung = 1;
    assert_eq!(groesse((6000, 4000), &b, false), (1080, 1920));
    // quadratisch im Querrahmen: die kurze Seite begrenzt
    b = Bearbeitung {
        form: Some([1.0, 1.0]),
        ..Bearbeitung::default()
    };
    assert_eq!(groesse((6000, 4000), &b, false), (1080, 1080));
    b = Bearbeitung {
        lage: Lage::Ganz,
        ..Bearbeitung::default()
    };
    assert_eq!(groesse((4000, 6000), &b, false), (1920, 1080));
    // vier Mal vergrößert bleiben zu wenige Pixel
    b = Bearbeitung {
        zoom: 4.0,
        ..Bearbeitung::default()
    };
    let klein = deckung(&lage((3840, 2160), &b, &rahmen), (3840, 2160), &rahmen);
    assert!((klein - 0.5).abs() < 1e-5);
}

#[test]
fn geschaetzte_groesse_passt_zu_echten_fotos() {
    let ordner = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/design/prototyp/bilder"
    );
    let fotos: Vec<_> = std::fs::read_dir(ordner)
        .unwrap()
        .map(|e| {
            let bild = image::open(e.unwrap().path()).unwrap();
            // verkleinert, damit die Spuren der alten Komprimierung verschwinden
            bild.resize(700, 700, image::imageops::FilterType::Triangle)
                .to_rgb8()
        })
        .collect();
    assert_eq!(fotos.len(), 12);
    for qualitaet in [40, 60, 75, 89, 90, 92, 100] {
        let (mut ist, mut soll) = (0.0, 0.0);
        for foto in &fotos {
            let (b, h) = foto.dimensions();
            let mut aus = Vec::new();
            let mut enc = jpeg_encoder::Encoder::new(&mut aus, qualitaet);
            if qualitaet >= 90 {
                enc.set_sampling_factor(jpeg_encoder::SamplingFactor::F_1_1);
            }
            enc.set_optimized_huffman_tables(true);
            enc.encode(foto, b as u16, h as u16, jpeg_encoder::ColorType::Rgb)
                .unwrap();
            ist += aus.len() as f32 / 1e6;
            soll += bild_mb(b, h, qualitaet);
        }
        let abweichung = soll / ist - 1.0;
        println!(
            "{qualitaet} %: {ist:.2} MB, geschätzt {soll:.2} MB, {:+.0} %",
            abweichung * 100.0
        );
        assert!(abweichung.abs() < 0.3, "{qualitaet}: {abweichung}");
    }
}

#[test]
fn hoechstgroesse_begrenzt_die_schaetzung() {
    let jetzt = tag(2026, 1, 1).and_hms_opt(0, 0, 0).unwrap();
    let mut a = Auswahl::neu(AuswahlId("x".into()), jetzt);
    let frei = schaetzen(&a, 10).unwrap();
    assert!(!frei.grenze_greift && (frei.zusammen_mb - 10.0 * frei.je_bild_mb).abs() < 1e-4);
    a.ablage.hoechstgroesse_an = true;
    a.ablage.hoechstgroesse_mb = 0.1;
    let eng = schaetzen(&a, 10).unwrap();
    assert!(eng.grenze_greift && eng.je_bild_mb == 0.1);
    a.volle_aufloesung = true;
    assert_eq!(schaetzen(&a, 10), None);
}
