//! Beispieldaten des Prototyps: 14 Fotos, 4 Ordner, zwei Auswahlen. Und der Weg zu jedem Zustand.

#![allow(clippy::unwrap_used)] // auch im Beispiel

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use chrono::{NaiveDate, NaiveDateTime};
use egui::{ColorImage, Context};
use kern::{
    anwenden,
    auswahl::{Auswahl, AuswahlId, Entscheidung, FotoId, FotoStand, OrdnerWahl, Rahmen, TextTeil},
    befehl::{Befehl, Meldung},
    einstellungen::Einstellungen,
    zustand::{Ansicht, Bereich, FotoInfo, Werkzeug, Zeit, Zustand},
};
use oberflaeche::bilder::{Bilder, Fassung};

const ORDNER: [(&str, &str); 4] = [
    ("D:\\Fotos\\Urlaub\\Sommer am Meer", "Cinque Terre"),
    ("D:\\Fotos\\Urlaub\\Berge", "Allgäu"),
    ("C:\\Bilder\\Handy\\Garten und Wald", "Zuhause"),
    ("D:\\Fotos\\Winter", "Tirol"),
];

/// Ordner, Bild, Nummer, Aufnahmetag
type Eintrag = (usize, &'static str, u32, (i32, u32, u32));
const FOTOS: [Eintrag; 14] = [
    (0, "strand", 2034, (2025, 7, 12)),
    (0, "dorf", 2038, (2025, 7, 13)),
    (0, "segel", 2047, (2025, 7, 14)),
    (0, "segel", 2048, (2025, 7, 14)),
    (0, "segel", 2049, (2025, 7, 14)),
    (0, "turm", 2052, (2025, 7, 15)),
    (1, "see", 1210, (2024, 8, 3)),
    (1, "nebel", 2214, (2025, 9, 4)),
    (1, "ballon", 2231, (2025, 9, 9)),
    (2, "sonne", 1260, (2024, 8, 17)),
    (2, "tulpen", 1804, (2025, 4, 21)),
    (2, "wald", 2402, (2025, 10, 19)),
    (3, "nacht", 1511, (2024, 12, 7)),
    (3, "schnee", 2530, (2025, 12, 26)),
];

/// Farben des Fotos „nebel“, wie sie die Vorlage nennt. Wie sie entstehen, prüft `bild`.
pub const FARBEN: [[u8; 3]; 4] = [
    [0xae, 0x8c, 0x93],
    [0x13, 0x1a, 0x2d],
    [0x56, 0x54, 0x75],
    [0xea, 0xcf, 0xb1],
];

const NOTIZ: &str =
    "Unser erster Tag auf der Insel. Wir sind früh los und haben am Hafen gefrühstückt.";

/// Handgriffe, die nur die Oberfläche kennt. Bauteile nennt ihre Kennung.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Handgriff {
    Klick(&'static str),
    /// Maus darauf stehen lassen
    Zeigen(&'static str),
    /// drücken, ziehen und gedrückt lassen
    Ziehen(&'static str, [f32; 2]),
}

/// Alle Zustände, die es als Vorlage gibt.
pub fn namen() -> Vec<String> {
    let ordner = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/design/zustaende");
    let mut namen: Vec<_> = std::fs::read_dir(ordner)
        .unwrap()
        .filter_map(|datei| {
            let name = datei.unwrap().file_name().into_string().unwrap();
            name.strip_suffix("-hell.json").map(str::to_owned)
        })
        .collect();
    namen.sort();
    namen
}

/// Ausgangslage eines Zustands: was `kern` weiß und was danach noch in der Oberfläche passiert.
pub struct Ausgang {
    pub zustand: Zustand,
    pub danach: Vec<Handgriff>,
}

fn am(jahr: i32, monat: u32, tag: u32, stunde: u32, minute: u32) -> NaiveDateTime {
    NaiveDate::from_ymd_opt(jahr, monat, tag)
        .unwrap()
        .and_hms_opt(stunde, minute, 0)
        .unwrap()
}

/// Wie im Prototyp: „heute“ liegt im Jahr nach den meisten Fotos.
fn jetzt() -> Zeit {
    Zeit {
        ms: 0,
        uhr: am(2026, 12, 22, 20, 0),
    }
}

pub fn foto(nummer: usize) -> FotoInfo {
    let (ordner, bild, name, (jahr, monat, tag)) = FOTOS[nummer];
    let pfad = format!("{}\\IMG_{name}.jpg", ORDNER[ordner].0);
    let (breite, hoehe) = if matches!(bild, "turm" | "wald") {
        (2000, 3000)
    } else {
        (3000, 2000)
    };
    FotoInfo {
        id: FotoId::neu(&pfad, u64::from(name), 0),
        pfad: pfad.into(),
        name: format!("IMG_{name}"),
        breite,
        hoehe,
        zeit: am(jahr, monat, tag, 9 + name % 9, name % 60),
        aufnahme_bekannt: true,
        geaendert: 0,
        aehnlich: (bild == "segel").then_some(1),
        verwackelt: name == 2049,
        vorschlag: None,
    }
}

/// Bilddatei zu einem Foto, aus dem Prototyp.
pub fn bilddatei(nummer: usize) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/design/prototyp/bilder")
        .join(format!("{}.jpg", FOTOS[nummer].1))
}

type Fassungen = [(Fassung, Arc<ColorImage>); 3];

/// Alle Beispielfotos im Arbeitsspeicher. Gelesen werden sie nur einmal.
fn gelesen() -> &'static [Fassungen] {
    static GELESEN: OnceLock<Vec<Fassungen>> = OnceLock::new();
    GELESEN.get_or_init(|| {
        (0..FOTOS.len())
            .map(|i| {
                let bild = image::open(bilddatei(i)).unwrap().into_rgb8();
                let grau = bild::vorschau::dahinter(&bild, 0.0, false);
                let blass = bild::vorschau::dahinter(&bild, 0.35, true);
                // Eins für beide Größen spart Zeit
                [
                    (Fassung::Klein, bild),
                    (Fassung::KleinGrau, grau),
                    (Fassung::Dahinter, blass),
                ]
                .map(|(art, bild)| {
                    let groesse = [bild.width() as usize, bild.height() as usize];
                    (art, Arc::new(ColorImage::from_rgb(groesse, bild.as_raw())))
                })
            })
            .collect()
    })
}

/// Die Beispielfotos, wie die Arbeiter sie liefern würden, alle auf einmal.
#[allow(dead_code, reason = "der Vergleich lädt nur, was zu sehen ist")]
pub fn bilder(ctx: &Context) -> Bilder {
    let mut bilder = Bilder::default();
    for (i, fassungen) in gelesen().iter().enumerate() {
        let id = foto(i).id;
        for (art, bild) in fassungen {
            bilder.setzen(ctx, &id, *art, bild.clone());
        }
    }
    bilder.schaerfstes_setzen(Some(schaerfstes()));
    bilder
}

/// Das erste der drei fast gleichen Segelfotos.
pub fn schaerfstes() -> FotoId {
    foto(2).id
}

/// Legt ab, wonach die Ansicht beim letzten Zeichnen gefragt hat. `false`, wenn nichts fehlte.
///
/// Alle Fotos für jedes Fenster hochzuladen, dauert ohne Grafikkarte unter Windows je nach
/// Prozessor mehrere Sekunden.
#[allow(dead_code, reason = "nur für den Vergleich")]
pub fn nachladen(ctx: &Context, bilder: &mut Bilder) -> bool {
    let mut neu = false;
    for (id, art) in bilder.gebraucht() {
        let nummer = (0..FOTOS.len()).find(|i| foto(*i).id == id);
        let fassungen = nummer.map_or(&[][..], |i| &gelesen()[i][..]);
        if let Some((_, bild)) = fassungen.iter().find(|(a, _)| *a == art)
            && !bilder.da(&id, art)
        {
            bilder.setzen(ctx, &id, art, bild.clone());
            neu = true;
        }
    }
    neu
}

/// Legt den Text auf das Foto, das dran ist, und auf das nächste. `false`, wenn nichts fehlte.
#[allow(dead_code, reason = "nur für den Vergleich")]
pub fn texte_nachladen(ctx: &Context, z: &Zustand, bilder: &mut Bilder) -> bool {
    use oberflaeche::ansicht::aussuchen::text::auf_dem_foto;

    let vorn = z.aktuell().cloned();
    let danach = z.aktiv().and_then(|a| z.naechstes(a, vorn.as_ref()));
    let nebel = foto(7).id;
    if vorn.as_ref() == Some(&nebel) && bilder.farben(&nebel).is_none() {
        bilder.farben_setzen(&nebel, FARBEN.to_vec());
    }
    let mut neu = false;
    for id in vorn.into_iter().chain(danach) {
        if bilder.da(&id, Fassung::Text) {
            continue;
        }
        let (auswahl, info) = (z.aktiv().unwrap(), z.foto(&id).unwrap());
        let (groesse, wie) = ((info.breite, info.hoehe), z.bearbeitung(auswahl, &id));
        let verhaeltnis = kern::zuschnitt::lage(groesse, &wie, &auswahl.rahmen).verhaeltnis;
        let Some((_, satz)) = auf_dem_foto(z, &id) else {
            continue;
        };
        let groesse = [1.0, 1.0 / verhaeltnis].map(|w: f32| (1024.0 * w).round() as u32);
        let auflage = satz.auflage(&image::RgbImage::new(groesse[0], groesse[1]));
        let groesse = groesse.map(|w| w as usize);
        let bild = ColorImage::from_rgba_premultiplied(groesse, &auflage);
        bilder.setzen(ctx, &id, Fassung::Text, bild);
        neu = true;
    }
    neu
}

fn fotos_in(ordner: usize) -> Vec<FotoInfo> {
    (0..FOTOS.len())
        .filter(|i| FOTOS[*i].0 == ordner)
        .map(foto)
        .collect()
}

fn auswahl(
    name: &str,
    ordner: &[usize],
    ja: &[usize],
    nein: &[usize],
    aktuell: usize,
    geaendert: NaiveDateTime,
) -> Auswahl {
    let mut a = Auswahl::neu(AuswahlId(name.into()), geaendert);
    a.name = name.into();
    a.ablage.ort = "C:\\Bilder\\Bilderrahmen".into();
    a.ordner = ordner
        .iter()
        .map(|o| OrdnerWahl {
            ort: ORDNER[*o].1.into(),
            ..OrdnerWahl::neu(ORDNER[*o].0)
        })
        .collect();
    a.aktuell = Some(foto(aktuell).id);
    for (liste, entscheidung) in [(ja, Entscheidung::Ja), (nein, Entscheidung::Nein)] {
        for i in liste {
            let stand = FotoStand {
                entscheidung: Some(entscheidung),
                ..Default::default()
            };
            a.fotos.insert(foto(*i).id, stand);
        }
    }
    a
}

/// Die Startseite des Prototyps.
pub fn start() -> Zustand {
    let mut wohnzimmer = auswahl(
        "Wohnzimmer",
        &[0, 1, 2, 3],
        &[0, 1],
        &[6],
        7,
        am(2026, 12, 22, 18, 40),
    );
    wohnzimmer.ziel = Some(8);
    wohnzimmer.ziel_zuletzt = 8;
    let mut oma = auswahl(
        "Geschenk für Oma",
        &[2, 3],
        &[9, 10],
        &[],
        11,
        am(2026, 12, 20, 11, 0),
    );
    oma.rahmen = Rahmen::neu("8 Zoll", 1024, 768);

    let einstellungen = Einstellungen {
        zielordner: "C:\\Bilder\\Bilderrahmen".into(),
        einfuehrung_gesehen: true,
        ..Default::default()
    };
    let mut z = Zustand::neu(einstellungen, vec![wohnzimmer, oma], jetzt());
    for (o, (pfad, _)) in ORDNER.iter().enumerate() {
        z.bestand.insert((*pfad).into(), fotos_in(o));
    }
    z
}

/// Derselbe Weg wie in tools/design/referenz.js.
pub fn ausgang(zustand: &str) -> Option<Ausgang> {
    use Handgriff::{Klick, Zeigen, Ziehen};
    use Werkzeug::{Anpassen, Text, Zuschnitt};

    let weiter = || Befehl::Weitermachen(AuswahlId("Wohnzimmer".into()));
    let auf = |mehr: Vec<Befehl>| [vec![weiter()], mehr].concat();
    let text = |mehr: Vec<Befehl>| {
        let datum = Befehl::TextTeilTippen(TextTeil::Datum);
        [auf(vec![Befehl::WerkzeugOeffnen(Text), datum]), mehr].concat()
    };
    let serie = |mehr: Vec<Befehl>| [auf(vec![Befehl::FotoZeigen(foto(2).id)]), mehr].concat();
    let einst = |bereich| vec![Befehl::EinstellungenOeffnen(bereich)];
    let zeigt = |ansicht| auf(vec![Befehl::AnsichtOeffnen(ansicht)]);

    let (befehle, danach) = match zustand {
        "start" => (vec![], vec![]),
        "ordner-leer" => (vec![Befehl::NeueAuswahl], vec![]),
        "ordner-auswahl" => (neue_auswahl(), vec![]),
        "ordner-rahmen" => (neue_auswahl(), vec![Klick("gtab:bild")]),
        "ordner-ablage" => (neue_auswahl(), vec![Klick("gtab:ablage")]),
        "ordner-qualitaet" => (neue_auswahl(), vec![Klick("gtab:quali")]),
        "aussuchen" => (auf(vec![]), vec![]),
        "aussuchen-wischen-ja" => (auf(vec![]), vec![Ziehen("karte", [90.0, 0.0])]),
        "aussuchen-wischen-nein" => (auf(vec![]), vec![Ziehen("karte", [-90.0, 0.0])]),
        "aussuchen-hinweis" => (serie(vec![]), vec![]),
        "aussuchen-ordnerliste" => (auf(vec![]), vec![Klick("pop:ordner")]),
        "aussuchen-ohne-vorschau" => (auf(vec![Befehl::VorschauleisteUmschalten]), vec![]),
        "aussuchen-fertig" => {
            let nein = Befehl::Entscheiden(Entscheidung::Nein);
            (auf(vec![nein; 11]), vec![])
        }
        "zuschnitt-quer" => (auf(vec![Befehl::WerkzeugOeffnen(Zuschnitt)]), vec![]),
        "zuschnitt-hoch" => (
            auf(vec![
                Befehl::WerkzeugOeffnen(Zuschnitt),
                Befehl::LageWechseln,
            ]),
            vec![],
        ),
        "zuschnitt-eigenes" => (
            auf(vec![Befehl::WerkzeugOeffnen(Zuschnitt)]),
            vec![Klick("efneu")],
        ),
        "zuschnitt-horizont" => (
            auf(vec![
                Befehl::WerkzeugOeffnen(Zuschnitt),
                Befehl::HorizontZeichnen(true),
            ]),
            vec![Ziehen("karte", [300.0, 30.0])],
        ),
        "anpassen" => (auf(vec![Befehl::WerkzeugOeffnen(Anpassen)]), vec![]),
        "anpassen-vorher" => (
            auf(vec![
                Befehl::WerkzeugOeffnen(Anpassen),
                Befehl::VorherZeigen(true),
            ]),
            vec![],
        ),
        "text-datum" => (text(vec![]), vec![]),
        "text-ort" => (text(vec![Befehl::TextTeilTippen(TextTeil::Ort)]), vec![]),
        "text-notiz" => (
            text(vec![
                Befehl::TextTeilTippen(TextTeil::Notiz),
                Befehl::NotizSetzen(NOTIZ.into()),
            ]),
            vec![],
        ),
        "text-schriftart" => (text(vec![]), vec![Klick("pop:schriftart")]),
        "text-stile" => (text(vec![]), vec![Klick("pop:stile")]),
        "text-hintergrund" => (text(vec![]), vec![Klick("pop:tgrund")]),
        "text-umbruch" => (text(vec![]), vec![Klick("pop:tumbr")]),
        "text-farbe" => (text(vec![]), vec![Klick("pop:farbe_tf")]),
        "vollansicht" => (auf(vec![Befehl::Vollansicht(true)]), vec![]),
        "vollansicht-zuschnitt" => (
            auf(vec![
                Befehl::Vollansicht(true),
                Befehl::WerkzeugOeffnen(Zuschnitt),
            ]),
            vec![],
        ),
        "aehnliche" => (
            serie(vec![
                Befehl::VergleichOeffnen,
                Befehl::VergleichWaehlen(foto(2).id),
            ]),
            vec![],
        ),
        "aehnliche-gross" => (
            serie(vec![
                Befehl::VergleichOeffnen,
                Befehl::VergleichGross(Some(foto(2).id)),
            ]),
            vec![],
        ),
        "ansehen" => (zeigt(Ansicht::Ansehen), vec![]),
        "ansehen-gross" => (
            [
                zeigt(Ansicht::Ansehen),
                vec![Befehl::GrossZeigen(foto(0).id)],
            ]
            .concat(),
            vec![],
        ),
        "einstellungen-aussehen" => (einst(Bereich::Aussehen), vec![Zeigen("ek:aussehen")]),
        "einstellungen-bedien" => (einst(Bereich::Bedienung), vec![Zeigen("ek:bedien")]),
        "einstellungen-hilfe" => (einst(Bereich::SoGehts), vec![Zeigen("ek:hilfe")]),
        "einstellungen-tasten" => (einst(Bereich::Tasten), vec![Zeigen("ek:tasten")]),
        "einstellungen-neue" => (einst(Bereich::NeueAuswahlen), vec![Zeigen("ek:neue")]),
        "einstellungen-ueber" => (einst(Bereich::Ueber), vec![Zeigen("ek:ueber")]),
        _ => return None,
    };

    let mut zustand = start();
    for befehl in befehle {
        // Eine neue Auswahl bekommt ihre Kennung erst beim Anlegen
        let befehl = match befehl {
            Befehl::Gemeldet(Meldung::OrdnerGelesen { ordner, fotos, .. }) => {
                Befehl::Gemeldet(Meldung::OrdnerGelesen {
                    ordner,
                    fotos,
                    neu_fuer: zustand.aktiv().map(|a| a.id.clone()),
                })
            }
            andere => andere,
        };
        // Aufträge an die Arbeiter entfallen: Die Bilder liegen bereit
        drop(anwenden(&mut zustand, befehl, jetzt()));
    }
    Some(Ausgang { zustand, danach })
}

/// Meer, Berge und Winter hinzugefügt, wie im Prototyp.
fn neue_auswahl() -> Vec<Befehl> {
    let ordner = [0, 1, 3].map(|o| {
        Befehl::Gemeldet(Meldung::OrdnerGelesen {
            ordner: ORDNER[o].0.into(),
            fotos: fotos_in(o),
            neu_fuer: None,
        })
    });
    std::iter::once(Befehl::NeueAuswahl).chain(ordner).collect()
}
