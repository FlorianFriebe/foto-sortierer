//! Stand und Einstellungen überstehen Neustart, Beschädigung und Laufwerkswechsel.
#![allow(clippy::unwrap_used)]
#![allow(clippy::disallowed_methods)] // legt Testdateien an

use std::fs;
use std::path::{Path, PathBuf};

use ablage::orte::{Orte, laufwerke_anpassen};
use ablage::sperre::{Start, sperren};
use ablage::stand::{Ablage, Fremd, Takt, Was};
use chrono::{NaiveDate, NaiveDateTime};
use kern::auswahl::{Auswahl, AuswahlId, Entscheidung, FotoId, FotoStand, OrdnerWahl, Rahmen};
use kern::verlauf::Schritt;

fn uhr(minute: u32) -> NaiveDateTime {
    let tag = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
    tag.and_hms_opt(10, minute, 0).unwrap()
}

fn auswahl(id: &str, minute: u32) -> Auswahl {
    let mut a = Auswahl::neu(AuswahlId(id.into()), uhr(minute));
    a.name = format!("Auswahl {id}");
    a.ordner = vec![OrdnerWahl::neu(r"E:\Fotos\Rom")];
    for nr in 0..5 {
        a.fotos.insert(foto('E', nr), ja());
    }
    a
}

fn ja() -> FotoStand {
    FotoStand {
        entscheidung: Some(Entscheidung::Ja),
        ..FotoStand::default()
    }
}

fn foto(laufwerk: char, nr: u32) -> FotoId {
    FotoId::neu(&format!(r"{laufwerk}:\Fotos\Rom\{nr}.jpg"), 1000, 77)
}

fn json(pfad: &Path) -> serde_json::Value {
    serde_json::from_slice(&fs::read(pfad).unwrap()).unwrap()
}

#[test]
fn neustart_geht_an_derselben_stelle_weiter() {
    let ordner = tempfile::tempdir().unwrap();
    let orte = Orte::in_ordner(ordner.path().join("neu"));
    let (ablage, mut geladen) = Ablage::laden(orte.clone());
    assert!(geladen.auswahlen.is_empty() && geladen.meldungen.is_empty());
    geladen.einstellungen.zielordner = "Z".into();
    ablage
        .einstellungen_sichern(&geladen.einstellungen)
        .unwrap();
    let (a, b) = (auswahl("a", 1), auswahl("b", 2));
    ablage.auswahl_sichern(&a).unwrap();
    ablage.auswahl_sichern(&b).unwrap();
    ablage.auswahl_sichern(&a).unwrap();

    let (ablage, wieder) = Ablage::laden(orte.clone());
    assert_eq!(wieder.einstellungen, geladen.einstellungen);
    assert_eq!(wieder.auswahlen, [b, a], "zuletzt benutzte zuerst");
    assert!(wieder.meldungen.is_empty(), "{:?}", wieder.meldungen);

    // entfernt heißt: aus der Liste, aber noch da
    ablage.auswahl_ablegen(&AuswahlId("a".into())).unwrap();
    assert_eq!(Ablage::laden(orte.clone()).1.auswahlen.len(), 1);
    assert!(orte.abgelegt().join("a.json").exists());
    assert!(orte.abgelegt().join("a.vorher.json").exists());
}

#[test]
fn rahmen_behalten_ihre_grenzen_nach_dem_neustart() {
    let ordner = tempfile::tempdir().unwrap();
    let orte = Orte::in_ordner(ordner.path());
    let (ablage, mut geladen) = Ablage::laden(orte.clone());
    let gueltig = Rahmen::neu("Rand", 100, 20_000);
    let zu_weit = Rahmen::neu("Daneben", 99, 20_001);
    let mut a = auswahl("a", 1);
    a.rahmen = gueltig.clone();
    let mut b = auswahl("b", 2);
    b.rahmen = zu_weit.clone();
    geladen.einstellungen.rahmen = vec![gueltig.clone(), zu_weit];
    ablage
        .einstellungen_sichern(&geladen.einstellungen)
        .unwrap();
    ablage.auswahl_sichern(&a).unwrap();
    ablage.auswahl_sichern(&b).unwrap();

    let (_, wieder) = Ablage::laden(orte);
    let begrenzt = Rahmen::neu("Daneben", 100, 20_000);
    assert_eq!(
        wieder.einstellungen.rahmen,
        [gueltig.clone(), begrenzt.clone()]
    );
    let rahmen = |id: &str| {
        let hier = wieder.auswahlen.iter().find(|a| a.id.0 == id);
        hier.unwrap().rahmen.clone()
    };
    assert_eq!((rahmen("a"), rahmen("b")), (gueltig, begrenzt));
}

#[test]
fn unbekannte_felder_bleiben_beim_speichern() {
    let ordner = tempfile::tempdir().unwrap();
    let orte = Orte::in_ordner(ordner.path());
    let a = auswahl("a", 1);
    let mut wert = serde_json::to_value(&a).unwrap();
    // wie von einer späteren Fassung geschrieben
    wert["version"] = 2.into();
    wert["neu"] = "eins".into();
    wert["ordner"][0]["neu"] = "zwei".into();
    wert["ablage"]["neu"] = "drei".into();
    wert["text"]["stil"]["neu"] = "vier".into();
    wert["fotos"][foto('E', 1).als_text()]["neu"] = 5.into();
    fs::create_dir_all(orte.auswahlen()).unwrap();
    fs::write(orte.auswahl(&a.id), wert.to_string()).unwrap();
    fs::write(
        orte.einstellungen(),
        r#"{"version":1,"neu":1,"aussehen":{"neu":2},"bedienung":{"neu":3}}"#,
    )
    .unwrap();

    let (ablage, geladen) = Ablage::laden(orte.clone());
    ablage.auswahl_sichern(&geladen.auswahlen[0]).unwrap();
    ablage
        .einstellungen_sichern(&geladen.einstellungen)
        .unwrap();
    assert_eq!(json(&orte.auswahl(&a.id)), wert);
    let e = json(&orte.einstellungen());
    assert_eq!((&e["neu"], &e["aussehen"]["neu"]), (&1.into(), &2.into()));
    assert_eq!(e["bedienung"]["neu"], 3);
}

#[test]
fn beschaedigter_stand_kommt_aus_voriger_fassung_oder_zielordner() {
    let ordner = tempfile::tempdir().unwrap();
    let orte = Orte::in_ordner(ordner.path().join("eigen"));
    let ziel = ordner.path().join("Rahmen");
    fs::create_dir(&ziel).unwrap();
    let (ablage, mut geladen) = Ablage::laden(orte.clone());
    geladen.einstellungen.zielordner = ziel.to_string_lossy().into();
    ablage
        .einstellungen_sichern(&geladen.einstellungen)
        .unwrap();
    let mut a = auswahl("a", 1);
    a.ablage.ort = geladen.einstellungen.zielordner;
    ablage.auswahl_sichern(&a).unwrap();
    ablage.auswahl_sichern(&a).unwrap();
    ablage.kopie_sichern(&a).unwrap();
    ablage.kopie_sichern(&auswahl("b", 1)).unwrap();

    fs::write(orte.auswahl(&a.id), "kaputt").unwrap();
    let (_, geladen) = Ablage::laden(orte.clone());
    assert_eq!(geladen.auswahlen, [a.clone()]);
    assert_eq!(geladen.meldungen.len(), 1);

    for datei in ["a.json", "a.vorher.json"] {
        fs::write(orte.auswahlen().join(datei), "kaputt").unwrap();
    }
    let (_, geladen) = Ablage::laden(orte.clone());
    assert_eq!(geladen.auswahlen, [a]);
    assert!(geladen.meldungen[0].contains("Zielordner"));
}

#[test]
fn neuere_fassung_wird_nie_ueberschrieben() {
    let ordner = tempfile::tempdir().unwrap();
    let orte = Orte::in_ordner(ordner.path());
    let text = r#"{"version":7,"aussehen":"ganz anders"}"#;
    fs::write(orte.einstellungen(), text).unwrap();
    let (ablage, geladen) = Ablage::laden(orte.clone());
    assert_eq!(geladen.meldungen.len(), 1);
    ablage
        .einstellungen_sichern(&geladen.einstellungen)
        .unwrap();
    assert_eq!(fs::read_to_string(orte.einstellungen()).unwrap(), text);
}

#[test]
fn kopie_wird_nicht_ohne_zielordner_angelegt() {
    let ordner = tempfile::tempdir().unwrap();
    let ablage = Ablage::laden(Orte::in_ordner(ordner.path().join("e"))).0;
    let mut a = auswahl("a", 1);
    a.ablage.ort = ordner.path().join("fehlt").to_string_lossy().into();
    ablage.kopie_sichern(&a).unwrap();
    assert!(!ordner.path().join("fehlt").exists());
}

#[test]
fn neuer_laufwerksbuchstabe_behaelt_alle_entscheidungen() {
    let mut a = auswahl("a", 1);
    a.ablage.ort = r"E:\Rahmen".into();
    a.verlauf = vec![Schritt::OrdnerZurueck {
        ordner: r"E:\Fotos\Rom".into(),
        vorher: Vec::new(),
    }];
    let da = |liste: &'static [&str]| move |p: &str| liste.contains(&p);

    // nichts verändert, solange der alte Ort da ist
    let alles = &[r"E:\Fotos\Rom", r"E:\Rahmen", r"F:\Fotos\Rom", r"F:\Rahmen"];
    assert!(!laufwerke_anpassen(&mut a, da(alles), |_, _| true));

    // zwei mögliche Orte: lieber gar nicht raten
    let zwei = &[r"F:\Fotos\Rom", r"G:\Fotos\Rom", r"E:\Rahmen"];
    assert!(!laufwerke_anpassen(&mut a, da(zwei), |_, _| true));

    let neu = &[r"F:\Fotos\Rom", r"F:\Rahmen"];
    // ein fremder gleichnamiger Ordner wird nicht zum Ziel
    assert!(laufwerke_anpassen(&mut a, da(neu), |_, _| false));
    assert_eq!(a.ordner[0].pfad, r"F:\Fotos\Rom");
    assert_eq!(a.ablage.ort, r"E:\Rahmen");
    assert!(laufwerke_anpassen(&mut a, da(neu), |_, id| id.0 == "a"));
    assert_eq!(a.ablage.ort, r"F:\Rahmen");
    assert!(matches!(&a.verlauf[0],
        Schritt::OrdnerZurueck { ordner, .. } if ordner == r"F:\Fotos\Rom"));

    for nr in 0..5 {
        assert_eq!(a.entscheidung(&foto('F', nr)), Some(Entscheidung::Ja));
    }

    // Netzwerkpfade und leere Orte haben keinen Buchstaben
    a.ordner = vec![OrdnerWahl::neu(r"\\server\Fotos")];
    a.ablage.ort = String::new();
    assert!(!laufwerke_anpassen(&mut a, da(neu), |_, _| true));
}

#[test]
fn befund_4_neuerer_stand_im_papierkorb_gewinnt_gegen_aeltere_kopie_im_zielordner() {
    let ordner = tempfile::tempdir().unwrap();
    let orte = Orte::in_ordner(ordner.path().join("eigen"));
    let ziel = ordner.path().join("Rahmen");
    fs::create_dir(&ziel).unwrap();
    let (ablage, mut geladen) = Ablage::laden(orte.clone());
    geladen.einstellungen.zielordner = ziel.to_string_lossy().into();
    ablage
        .einstellungen_sichern(&geladen.einstellungen)
        .unwrap();

    // Älterer Stand mit 0 Entscheidungen in der Zielordner-Kopie (Minute 1)
    let mut alt = Auswahl::neu(AuswahlId("a".into()), uhr(1));
    alt.name = "Auswahl a".into();
    alt.ablage.ort = geladen.einstellungen.zielordner.clone();
    ablage.kopie_sichern(&alt).unwrap();

    // Neuerer Stand mit 5 Entscheidungen im Papierkorb (Minute 5)
    let mut neu = auswahl("a", 5);
    neu.ablage.ort = geladen.einstellungen.zielordner.clone();
    ablage.auswahl_sichern(&neu).unwrap();
    ablage.auswahl_ablegen(&neu.id).unwrap();

    // Beschädigte Datei im Auswahlen-Ordner erzwingt Wiederherstellung
    fs::write(orte.auswahl(&neu.id), "kaputt").unwrap();

    let (_, wieder) = Ablage::laden(orte.clone());
    assert_eq!(wieder.auswahlen.len(), 1);
    assert_eq!(
        wieder.auswahlen[0].fotos.len(),
        5,
        "neuerer Stand aus dem Papierkorb muss gegen ältere Kopie im Zielordner gewinnen"
    );
    assert_eq!(wieder.auswahlen[0].geaendert, uhr(5));

    // Umgekehrt: ist die Zielordner-Kopie neuer (Minute 9), gewinnt sie gegen den Papierkorb
    let mut noch_neuer = auswahl("a", 9);
    noch_neuer.name = "Neuer aus Ziel".into();
    noch_neuer.ablage.ort = geladen.einstellungen.zielordner;
    ablage.kopie_sichern(&noch_neuer).unwrap();
    fs::write(orte.auswahl(&neu.id), "kaputt").unwrap();

    let (_, wieder) = Ablage::laden(orte);
    assert_eq!(wieder.auswahlen[0].name, "Neuer aus Ziel");
    assert_eq!(wieder.auswahlen[0].geaendert, uhr(9));
}

/// Eigener Ordner und Zielordner, eine gesicherte Auswahl „a“ mit fünf Ja und ihre Kopie.
fn mit_kopie(ordner: &Path) -> (Orte, PathBuf, Auswahl) {
    let orte = Orte::in_ordner(ordner.join("eigen"));
    let ziel = ordner.join("Rahmen");
    fs::create_dir(&ziel).unwrap();
    let (ablage, mut geladen) = Ablage::laden(orte.clone());
    geladen.einstellungen.zielordner = ziel.to_string_lossy().into();
    ablage
        .einstellungen_sichern(&geladen.einstellungen)
        .unwrap();
    let mut a = auswahl("a", 5);
    a.folge = 3;
    a.ablage.ort = geladen.einstellungen.zielordner;
    ablage.auswahl_sichern(&a).unwrap();
    assert_eq!(ablage.kopie_sichern(&a).unwrap(), None);
    (orte, ziel, a)
}

fn namen(ordner: &Path) -> Vec<String> {
    let eintraege = fs::read_dir(ordner).unwrap();
    let mut namen: Vec<_> = eintraege
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    namen.sort();
    namen
}

/// Befund 4 aus dem zweiten Teil des Probelaufs
#[test]
fn gerettete_auswahl_ist_auch_ohne_zielordner_nach_mehreren_starts_da() {
    let ordner = tempfile::tempdir().unwrap();
    let (orte, ziel, a) = mit_kopie(ordner.path());
    fs::write(orte.auswahl(&a.id), "kaputt").unwrap();
    let (_, geladen) = Ablage::laden(orte.clone());
    assert_eq!(geladen.auswahlen, std::slice::from_ref(&a));
    assert_eq!(geladen.meldungen.len(), 1);
    // Der Stick ist abgezogen.
    fs::rename(&ziel, ordner.path().join("weg")).unwrap();
    for _ in 0..3 {
        let (_, geladen) = Ablage::laden(orte.clone());
        assert_eq!(geladen.auswahlen, std::slice::from_ref(&a));
        assert_eq!(geladen.meldungen, [""; 0]);
    }
}

#[test]
fn auswahl_wird_gerettet_sobald_der_zielordner_wieder_da_ist() {
    let ordner = tempfile::tempdir().unwrap();
    let (orte, ziel, a) = mit_kopie(ordner.path());
    let weg = ordner.path().join("weg");
    fs::rename(&ziel, &weg).unwrap();
    fs::write(orte.auswahl(&a.id), "kaputt").unwrap();
    let (_, geladen) = Ablage::laden(orte.clone());
    assert!(geladen.auswahlen.is_empty());
    assert!(geladen.meldungen[0].contains("nicht mehr lesbar"));
    assert_eq!(Ablage::laden(orte.clone()).1.meldungen, [""; 0]);

    fs::rename(&weg, &ziel).unwrap();
    let (ablage, geladen) = Ablage::laden(orte.clone());
    assert_eq!(geladen.auswahlen, std::slice::from_ref(&a));
    // Danach entfernt, bleibt sie weg.
    ablage.auswahl_ablegen(&a.id).unwrap();
    assert!(Ablage::laden(orte).1.auswahlen.is_empty());
}

/// Befund 3 aus dem zweiten Teil des Probelaufs
#[test]
fn neuere_kopie_gilt_und_der_aeltere_stand_bleibt_liegen() {
    let ordner = tempfile::tempdir().unwrap();
    let (orte, _, alt) = mit_kopie(ordner.path());
    let ablage = Ablage::laden(orte.clone()).0;
    let mut neu = alt.clone();
    neu.name = "Flur".into();
    neu.folge = 4;
    // Die Uhr wurde dazwischen zurückgestellt.
    neu.geaendert = uhr(1);
    ablage.kopie_sichern(&neu).unwrap();

    let (_, geladen) = Ablage::laden(orte.clone());
    assert_eq!(geladen.auswahlen, std::slice::from_ref(&neu));
    assert_eq!(geladen.meldungen.len(), 1);
    assert!(geladen.meldungen[0].contains("Flur"));
    assert!(geladen.meldungen[0].contains("sicherung-1"));
    let sicherung = json(&orte.auswahlen().join("a.sicherung-1.json"));
    assert_eq!(sicherung, serde_json::to_value(&alt).unwrap());

    let (_, geladen) = Ablage::laden(orte.clone());
    assert_eq!(geladen.auswahlen, [neu]);
    assert_eq!(geladen.meldungen, [""; 0]);
}

#[test]
fn aeltere_kopie_aendert_nichts() {
    let ordner = tempfile::tempdir().unwrap();
    let (orte, _, mut a) = mit_kopie(ordner.path());
    let ablage = Ablage::laden(orte.clone()).0;
    a.folge = 4;
    a.geaendert = uhr(1);
    ablage.auswahl_sichern(&a).unwrap();
    let vorher = namen(&orte.auswahlen());
    let (_, geladen) = Ablage::laden(orte.clone());
    assert_eq!(geladen.auswahlen, [a]);
    assert_eq!(geladen.meldungen, [""; 0]);
    assert_eq!(namen(&orte.auswahlen()), vorher);
}

/// Der Zielordner fehlte beim Start und kommt erst danach wieder.
#[test]
fn neuerer_stand_im_ziel_wird_nie_still_ersetzt() {
    let ordner = tempfile::tempdir().unwrap();
    let (orte, ziel, a) = mit_kopie(ordner.path());
    let ablage = Ablage::laden(orte.clone()).0;
    let mut dort = a.clone();
    dort.name = "Flur".into();
    dort.folge = 9;
    ablage.kopie_sichern(&dort).unwrap();
    let vorher = fs::read(Orte::kopie(&ziel)).unwrap();
    for _ in 0..2 {
        for fremd in [ablage.kopie_sichern(&a), ablage.fremder_stand(&a)] {
            let Some(Fremd::Neuer(neuer)) = fremd.unwrap() else {
                panic!("nicht als neuer erkannt");
            };
            assert_eq!((neuer.name.as_str(), neuer.folge), ("Flur", 9));
        }
    }
    assert_eq!(fs::read(Orte::kopie(&ziel)).unwrap(), vorher);
}

#[test]
fn fremde_dateien_im_zielordner_bleiben_unberuehrt() {
    let ordner = tempfile::tempdir().unwrap();
    let (orte, ziel, mut a) = mit_kopie(ordner.path());
    let fremd = [
        (".foto-sortierer.neu.json", "Einkaufsliste"),
        (
            ".foto-sortierer.vorher.json",
            r#"{"version":1,"auswahlen":[]}"#,
        ),
        (".foto-sortierer.vorher-2.json", r#"{"version":1}"#),
    ];
    for (name, inhalt) in fremd {
        fs::write(ziel.join(name), inhalt).unwrap();
    }
    let ablage = Ablage::laden(orte.clone()).0;
    for folge in 4..8 {
        a.folge = folge;
        ablage.kopie_sichern(&a).unwrap();
    }
    for (name, inhalt) in fremd {
        assert_eq!(fs::read_to_string(ziel.join(name)).unwrap(), inhalt);
    }
    assert_eq!(
        namen(&ziel),
        [
            ".foto-sortierer.json",
            ".foto-sortierer.neu.json",
            ".foto-sortierer.vorher-2.json",
            ".foto-sortierer.vorher-3.json",
            ".foto-sortierer.vorher.json",
        ],
        "eigene Nebenfassungen häufen sich nicht"
    );

    // Die vorige eigene Fassung hilft weiter, auch unter ihrem anderen Namen.
    fs::remove_file(ziel.join(".foto-sortierer.json")).unwrap();
    fs::write(orte.auswahl(&a.id), "kaputt").unwrap();
    let (_, geladen) = Ablage::laden(orte);
    assert_eq!(geladen.auswahlen[0].folge, 6);
    for (name, inhalt) in fremd {
        assert_eq!(fs::read_to_string(ziel.join(name)).unwrap(), inhalt);
    }
}

#[test]
fn hoechstens_alle_zwei_sekunden() {
    let a = Was::Auswahl(AuswahlId("a".into()));
    let mut takt = Takt::default();
    assert_eq!(takt.wecken(), None);
    takt.geaendert(a.clone());
    assert_eq!(takt.faellig(100), std::slice::from_ref(&a));
    for ms in 101..2100 {
        takt.geaendert(a.clone());
        assert_eq!(takt.faellig(ms), []);
    }
    assert_eq!(takt.wecken(), Some(2100));
    // eine andere Datei wartet nicht mit
    takt.geaendert(Was::Einstellungen);
    assert_eq!(takt.faellig(2099), [Was::Einstellungen]);
    assert_eq!(takt.faellig(2100), std::slice::from_ref(&a));
    assert_eq!(takt.wecken(), None);
    // Pause und Ende warten nicht
    takt.geaendert(a.clone());
    assert_eq!(takt.alles(2101), std::slice::from_ref(&a));
    takt.geaendert(a.clone());
    takt.vergessen(&a);
    assert_eq!(takt.alles(9999), []);
}

#[test]
fn zweites_programm_erfaehrt_vom_ersten() {
    let ordner = tempfile::tempdir().unwrap();
    let orte = Orte::in_ordner(ordner.path().join("neu"));
    let Start::Frei(erste) = sperren(&orte).unwrap() else {
        panic!();
    };
    let Start::Laeuft(nummer) = sperren(&orte).unwrap() else {
        panic!();
    };
    assert_eq!(nummer, Some(std::process::id()));
    drop(erste);
    assert!(matches!(sperren(&orte).unwrap(), Start::Frei(_)));
}
