//! Alle Testbilder aus tests/fotos durch den Leser, siehe die Tabelle dort.
#![allow(clippy::disallowed_methods, clippy::unwrap_used)] // Tests legen eigene Ordner an

use std::path::{Path, PathBuf};
use std::time::Instant;

use bild::aufnahme::aufnahme;
use bild::laden::{Bedarf, Foto, Fremdbild, Fremdfehler, Ladefehler, laden};
use image::RgbImage;

fn foto(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fotos")
        .join(name)
}

fn ohne_windows(_: &[u8], _: u64) -> Result<Fremdbild, Fremdfehler> {
    Err(Fremdfehler::KeinLeser)
}

fn bedarf(seite: Option<u32>) -> Bedarf<'static> {
    seite.map_or(Bedarf::Voll, Bedarf::Hoechstens)
}

fn lesen(name: &str, seite: Option<u32>) -> Result<Foto, Ladefehler> {
    laden(&foto(name), bedarf(seite), &ohne_windows)
}

/// Mitten in den vier Ecken: rot, hellgrün, blau, weiß.
fn ecken(bild: &RgbImage) -> [[u8; 3]; 4] {
    let (b, h) = bild.dimensions();
    let (x, y) = (b / 20, h / 14);
    [
        (x, y),
        (b - 1 - x, y),
        (x, h - 1 - y),
        (b - 1 - x, h - 1 - y),
    ]
    .map(|(x, y)| bild.get_pixel(x, y).0)
}

fn nah(a: [u8; 3], b: [u8; 3], grenze: u8) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= grenze)
}

fn pruefe_motiv(name: &str, bild: &RgbImage, grenze: u8) {
    let erwartet = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 255]];
    for (ist, soll) in ecken(bild).into_iter().zip(erwartet) {
        assert!(nah(ist, soll, grenze), "{name}: {ist:?} statt {soll:?}");
    }
    // Verlauf in der Mitte
    let mitte = bild.get_pixel(bild.width() / 2, bild.height() / 2).0;
    assert!(
        nah(mitte, [112, 138, 152], grenze + 2),
        "{name}: Mitte {mitte:?}"
    );
}

#[test]
fn alle_formate_und_ausrichtungen_ergeben_das_motiv() {
    let mut namen: Vec<_> = (1..=8).map(|i| format!("ausrichtung-{i}.jpg")).collect();
    namen.extend(
        [
            "mit-datum.jpg",
            "ohne-datum.jpg",
            "progressiv.jpg",
            "bild.webp",
            "bild.tiff",
            "falsche-endung.png",
        ]
        .map(String::from),
    );
    for name in namen {
        let f = lesen(&name, None).unwrap();
        assert_eq!(f.bild.dimensions(), (480, 320), "{name}");
        assert_eq!(f.groesse, (480, 320), "{name}");
        pruefe_motiv(&name, &f.bild, 6);
        let klein = lesen(&name, Some(120)).unwrap();
        assert_eq!(klein.bild.dimensions(), (120, 80), "{name}");
        assert_eq!(klein.groesse, (480, 320), "{name}");
        pruefe_motiv(&name, &klein.bild, 10);
    }
    let bmp = lesen("bild.bmp", None).unwrap();
    assert_eq!(bmp.groesse, (120, 80));
    pruefe_motiv("bild.bmp", &bmp.bild, 4);
    // GIF hat nur 256 Farben
    let gif = lesen("zwei-bilder.gif", None).unwrap();
    pruefe_motiv("zwei-bilder.gif", &gif.bild, 24);
}

#[test]
fn sonderfaelle() {
    let grau = lesen("grau.jpg", None).unwrap().bild;
    for ([r, g, b], soll) in ecken(&grau).into_iter().zip([76, 150, 29, 255]) {
        assert!(
            r == g && g == b && r.abs_diff(soll) <= 4,
            "{r} statt {soll}"
        );
    }
    pruefe_motiv("cmyk.jpg", &lesen("cmyk.jpg", None).unwrap().bild, 6);

    let hoch = lesen("hochkant.jpg", Some(240)).unwrap();
    assert_eq!(
        (hoch.groesse, hoch.bild.dimensions()),
        ((320, 480), (160, 240))
    );

    let punkt = lesen("1x1.png", Some(2048)).unwrap();
    assert_eq!(punkt.bild.dimensions(), (1, 1));
    assert_eq!(punkt.bild.get_pixel(0, 0).0, [200, 100, 50]);

    // oben durchsichtig, unten deckend: oben schwarz
    let durch = lesen("durchsichtig.png", None).unwrap().bild;
    assert!(nah(durch.get_pixel(5, 0).0, [0; 3], 2));
    assert!(nah(durch.get_pixel(5, 319).0, [0, 0, 255], 2));
}

#[test]
fn p3_wird_nach_srgb_umgerechnet() {
    let ohne = lesen("ohne-datum.jpg", None).unwrap().bild;
    let mit = lesen("farbprofil-p3.jpg", None).unwrap().bild;
    pruefe_ecken_bleiben_rein(&mit);
    // Gerechnet mit den Zahlen des Profils: weiter weg von Grau als dieselben Zahlen in sRGB
    let buntheit = |p: [u8; 3]| p.iter().max().unwrap() - p.iter().min().unwrap();
    let ort = (110, 250);
    let (a, b) = (
        ohne.get_pixel(ort.0, ort.1).0,
        mit.get_pixel(ort.0, ort.1).0,
    );
    assert!(buntheit(b) >= buntheit(a) + 5, "{a:?} wurde {b:?}");
}

fn pruefe_ecken_bleiben_rein(bild: &RgbImage) {
    let [rot, gruen, _, weiss] = ecken(bild);
    assert!(rot[0] > 250 && rot[1] < 8, "{rot:?}");
    assert!(gruen[1] > 250 && gruen[0] < 8, "{gruen:?}");
    assert!(weiss.iter().all(|w| *w > 250), "{weiss:?}");
}

#[test]
fn aufnahmedatum() {
    let erwartet = "2025-07-12T14:30:05".parse().unwrap();
    for name in ["mit-datum.jpg", "bild.heic", "bild.avif"] {
        let a = aufnahme(&foto(name)).unwrap();
        assert_eq!((a.zeit, a.aus_foto), (erwartet, true), "{name}");
    }
    let geladen = lesen("mit-datum.jpg", Some(100)).unwrap().aufnahme;
    assert_eq!((geladen.zeit, geladen.aus_foto), (erwartet, true));
    for name in ["ohne-datum.jpg", "datum-unsinn.jpg", "kein-bild.jpg"] {
        let a = aufnahme(&foto(name)).unwrap();
        let geaendert = std::fs::metadata(foto(name)).unwrap().modified().unwrap();
        let geaendert = chrono::DateTime::<chrono::Local>::from(geaendert).naive_local();
        assert_eq!((a.zeit, a.aus_foto), (geaendert, false), "{name}");
    }
}

#[test]
fn fehler_sind_verstaendlich() {
    for (name, soll) in [
        ("beschaedigt.jpg", Ladefehler::Unvollstaendig),
        ("leer.jpg", Ladefehler::Leer),
        ("kein-bild.jpg", Ladefehler::Format),
        ("gibt-es-nicht.jpg", Ladefehler::NichtDa),
    ] {
        for seite in [None, Some(100)] {
            assert_eq!(lesen(name, seite).unwrap_err(), soll, "{name}");
        }
    }
}

#[test]
fn fehlende_erweiterung_wird_mit_link_erklaert() {
    let fehler =
        |name, f| laden(&foto(name), Bedarf::Voll, &move |_: &[u8], _| Err(f)).unwrap_err();
    for (name, format) in [("bild.heic", "HEIC"), ("bild.avif", "AVIF")] {
        let f = fehler(name, Fremdfehler::KeinLeser);
        assert_eq!(
            f.to_string(),
            format!(
                "Für {format}-Fotos braucht Windows die „HEIF-Bilderweiterungen“ aus dem Microsoft Store."
            )
        );
        assert!(f.link().unwrap().starts_with("https://apps.microsoft.com/"));
        let f = fehler(name, Fremdfehler::KeineEntschluesselung);
        assert!(
            f.link().is_some() && !f.to_string().contains("HEIF-Bild"),
            "{f}"
        );
        assert_eq!(
            fehler(name, Fremdfehler::Beschaedigt),
            Ladefehler::Beschaedigt
        );
    }
}

/// Was Windows liefert, wird wie jedes andere Foto verkleinert und in den Farben umgerechnet.
#[test]
fn bild_von_windows() {
    let windows = |_: &[u8], _: u64| {
        Ok(Fremdbild {
            breite: 400,
            hoehe: 200,
            rgb: [200, 60, 60].repeat(400 * 200),
            farbprofil: Some(moxcms::ColorProfile::new_display_p3().encode().unwrap()),
        })
    };
    let f = laden(&foto("bild.heic"), Bedarf::Hoechstens(100), &windows).unwrap();
    assert_eq!((f.groesse, f.bild.dimensions()), ((400, 200), (100, 50)));
    let [r, g, b] = f.bild.get_pixel(50, 25).0;
    assert!(r > 210 && g < 50 && b < 60, "{r} {g} {b}");
    assert!(f.aufnahme.aus_foto);
}

/// Manche Programme lassen die Endmarke weg oder hängen Eigenes an. Das Bild ist trotzdem ganz.
#[test]
fn eigenwilliges_ende_stoert_nicht() {
    let ordner = std::env::temp_dir().join(format!("foto-sortierer-ende-{}", std::process::id()));
    std::fs::create_dir_all(&ordner).unwrap();
    for name in ["ohne-datum.jpg", "progressiv.jpg"] {
        let ganz = std::fs::read(foto(name)).unwrap();
        let ohne_marke = ganz[..ganz.len() - 2].to_vec();
        let mit_anhang = [&ganz[..], b"Anhang der Kamera"].concat();
        for daten in [ohne_marke, mit_anhang] {
            let pfad = ordner.join(name);
            std::fs::write(&pfad, daten).unwrap();
            for seite in [None, Some(120)] {
                let f = laden(&pfad, bedarf(seite), &ohne_windows).unwrap();
                pruefe_motiv(name, &f.bild, 10);
            }
        }
    }
    std::fs::remove_dir_all(&ordner).unwrap();
}

/// Angaben im Kopf, die Terabytes verlangen, dürfen keinen Speicher kosten.
#[test]
fn riesige_bilder_werden_abgelehnt() {
    let ordner = std::env::temp_dir().join(format!("foto-sortierer-riesig-{}", std::process::id()));
    std::fs::create_dir_all(&ordner).unwrap();
    let mut jpg = std::fs::read(foto("ohne-datum.jpg")).unwrap();
    let sof = jpg.windows(2).position(|w| w == [0xff, 0xc0]).unwrap();
    jpg[sof + 5..sof + 9].copy_from_slice(&[0xff, 0xdc, 0xff, 0xdc]);
    let mut bmp = std::fs::read(foto("bild.bmp")).unwrap();
    bmp[18..22].copy_from_slice(&60000_u32.to_le_bytes());
    bmp[22..26].copy_from_slice(&60000_u32.to_le_bytes());
    for (name, daten) in [("a.jpg", jpg), ("a.bmp", bmp)] {
        let pfad = ordner.join(name);
        std::fs::write(&pfad, daten).unwrap();
        let ergebnis = laden(&pfad, Bedarf::Voll, &ohne_windows);
        assert_eq!(ergebnis.unwrap_err(), Ladefehler::ZuGross, "{name}");
    }
    std::fs::remove_dir_all(&ordner).unwrap();
}

/// 1000 zufällig veränderte Dateien: Fehler oder Bild, aber nie ein Absturz.
#[test]
fn veraenderte_dateien_stuerzen_nicht_ab() {
    let ordner = std::env::temp_dir().join(format!("foto-sortierer-zufall-{}", std::process::id()));
    std::fs::create_dir_all(&ordner).unwrap();
    let vorlagen: Vec<_> = [
        "ausrichtung-6.jpg",
        "progressiv.jpg",
        "cmyk.jpg",
        "farbprofil-p3.jpg",
        "durchsichtig.png",
        "bild.webp",
        "bild.bmp",
        "bild.tiff",
        "zwei-bilder.gif",
        "bild.heic",
    ]
    .iter()
    .map(|n| (*n, std::fs::read(foto(n)).unwrap()))
    .collect();
    let mut zahl = 12345_u64;
    let mut zufall = |bis: usize| {
        zahl ^= zahl << 13;
        zahl ^= zahl >> 7;
        zahl ^= zahl << 17;
        (zahl % bis as u64) as usize
    };
    let mut bilder = 0;
    for i in 0..1000 {
        let (name, vorlage) = &vorlagen[i % vorlagen.len()];
        let mut daten = vorlage.clone();
        for _ in 0..=zufall(12) {
            // Die Hälfte der Änderungen trifft den Kopf, dort sitzen die heiklen Angaben
            let bis = if zufall(2) == 0 {
                daten.len().min(700)
            } else {
                daten.len()
            };
            let ort = zufall(bis);
            daten[ort] = zufall(256) as u8;
        }
        if zufall(5) == 0 {
            daten.truncate(zufall(vorlage.len()));
        }
        let pfad = ordner.join(format!("{i}-{name}"));
        std::fs::write(&pfad, &daten).unwrap();
        if let Ok(f) = laden(&pfad, bedarf([None, Some(100)][i / 10 % 2]), &ohne_windows) {
            assert!(f.bild.width() > 0 && f.bild.height() > 0);
            bilder += 1;
        }
    }
    std::fs::remove_dir_all(&ordner).unwrap();
    println!("{bilder} von 1000 waren noch lesbar");
}

/// Grenzwert aus docs/messwerte.md, gemessen wie beim Vorgänger: gleiches Foto, mittlere von fünf.
#[test]
fn vierundzwanzig_megapixel_sind_schnell_gelesen() {
    let ordner = std::env::temp_dir().join(format!("foto-sortierer-tempo-{}", std::process::id()));
    std::fs::create_dir_all(&ordner).unwrap();
    let pfad = ordner.join("24mp.jpg");
    let mut zufall = 1_u32;
    let bild = RgbImage::from_fn(6000, 4000, |x, y| {
        zufall = zufall.wrapping_mul(1664525).wrapping_add(1013904223);
        let korn = (zufall >> 28) as u8;
        image::Rgb([
            (x / 30) as u8 + korn,
            (y / 20) as u8 + korn,
            ((x + y) / 50) as u8 + korn,
        ])
    });
    let mut daten = Vec::new();
    jpeg_encoder::Encoder::new(&mut daten, 92)
        .encode(bild.as_raw(), 6000, 4000, jpeg_encoder::ColorType::Rgb)
        .unwrap();
    std::fs::write(&pfad, daten).unwrap();
    for (seite, grenze) in [(2048, 400), (360, 400)] {
        let mut zeiten: Vec<_> = (0..5)
            .map(|_| {
                let uhr = Instant::now();
                let f = laden(&pfad, Bedarf::Hoechstens(seite), &ohne_windows).unwrap();
                assert_eq!(f.bild.width(), seite);
                uhr.elapsed().as_millis()
            })
            .collect();
        zeiten.sort_unstable();
        println!(
            "MESSWERT 24 Megapixel lesen, {seite} Punkte: {} ms",
            zeiten[2]
        );
        assert!(zeiten[2] <= grenze, "{} ms", zeiten[2]);
    }
    std::fs::remove_dir_all(&ordner).unwrap();
}

/// Zum Weiterrechnen: aufrechte Maße hinein, mindestens so viele Punkte heraus.
#[test]
fn mindestens_so_gross_wie_noetig() {
    let gefragt = std::sync::Mutex::new(Vec::new());
    let seite = |groesse| {
        gefragt.lock().unwrap().push(groesse);
        100
    };
    let f = laden(
        &foto("ausrichtung-6.jpg"),
        Bedarf::Mindestens(&seite),
        &ohne_windows,
    )
    .unwrap();
    assert_eq!(*gefragt.lock().unwrap(), [(480, 320)]);
    // 480 × 2/8
    assert_eq!((f.groesse, f.bild.dimensions()), ((480, 320), (120, 80)));
    let f = laden(
        &foto("bild.webp"),
        Bedarf::Mindestens(&|_| 100),
        &ohne_windows,
    )
    .unwrap();
    assert_eq!(f.bild.dimensions(), (480, 320));
}
