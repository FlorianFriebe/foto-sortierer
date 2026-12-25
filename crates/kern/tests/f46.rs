//! Übergabe mit Foto-Collage (F46): die Datei, die Auswahl daraus und was dabei offen war.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

use std::path::PathBuf;

use chrono::{Duration, NaiveDate, NaiveDateTime};
use kern::{
    anwenden,
    auswahl::*,
    befehl::{Auftrag, Befehl, Hinweis, Meldung},
    einstellungen::Einstellungen,
    uebergabe::{HOECHSTENS, Uebergabe, lesen, schreiben},
    zustand::{Ansicht, Bereich, Export, FotoInfo, Zeit, Zustand},
};
use serde_json::{Value, json};

const FOTOS: &str = "D:\\Fotos\\Meer";
const FLUR: &str = "D:\\Collagen\\Flur";

fn gueltig() -> Value {
    json!({
        "version": 1,
        "name": "Flur",
        "zielordner": FLUR,
        "seitenverhaeltnis": [15.2, 10.2],
        "anzahl": 24,
    })
}

fn mit(feld: &str, wert: Value) -> Result<Uebergabe, String> {
    let mut alles = gueltig();
    alles[feld] = wert;
    lesen(alles.to_string().as_bytes())
}

fn ohne(feld: &str) -> Result<Uebergabe, String> {
    let mut alles = gueltig();
    alles.as_object_mut().unwrap().remove(feld);
    lesen(alles.to_string().as_bytes())
}

fn flur() -> Uebergabe {
    lesen(gueltig().to_string().as_bytes()).unwrap()
}

// Die Datei

#[test]
fn alle_angaben_kommen_an_und_lassen_sich_wieder_schreiben() {
    let u = flur();
    assert_eq!((u.name.as_str(), u.zielordner.as_str()), ("Flur", FLUR));
    assert_eq!((u.seitenverhaeltnis, u.anzahl), ([15.2, 10.2], Some(24)));
    assert_eq!((u.rahmen().breite, u.rahmen().hoehe), (2400, 1611));
    assert_eq!(lesen(schreiben(&u).unwrap().as_bytes()), Ok(u.clone()));
    let ohne_anzahl = Uebergabe { anzahl: None, ..u };
    let text = schreiben(&ohne_anzahl).unwrap();
    assert!(!text.contains("anzahl"));
    assert_eq!(lesen(text.as_bytes()), Ok(ohne_anzahl.clone()));
    assert_eq!(ohne("anzahl"), Ok(ohne_anzahl.clone()));
    assert_eq!(mit("anzahl", Value::Null), Ok(ohne_anzahl));
    // Was `lesen` ablehnt, schreibt auch niemand.
    assert!(schreiben(&Uebergabe::default()).is_err());
}

#[test]
fn unbekanntes_stoert_nicht_und_eine_marke_am_anfang_auch_nicht() {
    assert_eq!(mit("farbe", json!({ "tief": [1, null] })), Ok(flur()));
    let mut inhalt = b"\xef\xbb\xbf".to_vec();
    inhalt.extend(gueltig().to_string().bytes());
    assert_eq!(lesen(&inhalt), Ok(flur()));
}

#[test]
fn was_keine_uebergabe_ist_wird_mit_grund_abgelehnt() {
    let tief = "[".repeat(HOECHSTENS);
    let mut utf16 = b"\xff\xfe".to_vec();
    utf16.extend(
        gueltig()
            .to_string()
            .encode_utf16()
            .flat_map(u16::to_le_bytes),
    );
    let faelle: [&[u8]; 9] = [
        b"",
        b"   ",
        b"\0\0\0\0",
        b"\xff\xd8\xff\xe0",
        b"[1, 2]",
        b"null",
        b"{\"version\": 1",
        tief.as_bytes(),
        &utf16,
    ];
    for inhalt in faelle {
        let grund = lesen(inhalt).unwrap_err();
        assert!(grund.contains("Übergabe von Foto-Collage"), "{grund}");
    }
    let mut gross = gueltig().to_string();
    gross.push_str(&" ".repeat(HOECHSTENS));
    assert!(lesen(gross.as_bytes()).unwrap_err().contains("zu groß"));
    let genau = &gross[..HOECHSTENS];
    assert_eq!(lesen(genau.as_bytes()), Ok(flur()));
}

#[test]
fn fassung() {
    for wert in [json!(2), json!(u64::MAX)] {
        let grund = mit("version", wert).unwrap_err();
        assert!(grund.contains("Update"), "{grund}");
    }
    // Eine neuere Fassung darf alles andere anders nennen.
    let neuer = lesen(br#"{"version": 2, "titel": "Flur"}"#);
    assert!(neuer.unwrap_err().contains("Update"));
    for wert in [
        json!(0),
        json!(-1),
        json!(1.5),
        json!("1"),
        json!([1]),
        json!(1e300),
    ] {
        let grund = mit("version", wert.clone()).unwrap_err();
        assert!(grund.contains("„version“"), "{wert}: {grund}");
    }
}

#[test]
fn pflichtfelder_muessen_da_sein_und_die_richtige_art_haben() {
    for feld in ["version", "name", "zielordner", "seitenverhaeltnis"] {
        for fehlt in [ohne(feld), mit(feld, Value::Null)] {
            let grund = fehlt.unwrap_err();
            assert!(grund.contains("fehlt") && grund.contains(feld), "{grund}");
        }
        for wert in [json!(true), json!({}), json!([])] {
            assert!(mit(feld, wert).unwrap_err().contains(feld));
        }
    }
}

#[test]
fn name() {
    let name = |text: &str| mit("name", json!(text)).map(|u| u.name);
    assert_eq!(
        name("  Oma & Opa: 50/50 „Fest“ 🎉 "),
        Ok("Oma & Opa: 50/50 „Fest“ 🎉".into())
    );
    // Pfadteile schaden nicht: Aus dem Namen entsteht nie ein Pfad.
    assert_eq!(name("..\\..\\Windows"), Ok("..\\..\\Windows".into()));
    assert_eq!(name(&"ä".repeat(80)).unwrap().chars().count(), 80);
    let boese = [
        "",
        " \u{a0} ",
        "a\nb",
        "a\0b",
        "a\u{7f}",
        "a\u{1b}[31m",
        "gpj.\u{202e}exe",
        "\u{2066}a",
        &"a".repeat(81),
        &"a".repeat(50_000),
    ];
    for text in boese {
        let grund = name(text).unwrap_err();
        assert!(
            grund.contains("Name") && grund.chars().count() < 90,
            "{grund}"
        );
    }
}

#[test]
fn zielordner() {
    let ort = |text: &str| mit("zielordner", json!(text)).map(|u| u.zielordner);
    let gut = [
        (FLUR, FLUR),
        ("d:/Collagen/Flur/", "d:\\Collagen\\Flur"),
        ("D:\\", "D:\\"),
        ("\\\\nas\\fotos", "\\\\nas\\fotos"),
        (
            "\\\\nas\\fotos\\Flur ä & (2)\\",
            "\\\\nas\\fotos\\Flur ä & (2)",
        ),
    ];
    for (text, soll) in gut {
        assert_eq!(ort(text).as_deref(), Ok(soll));
    }
    let boese = [
        "",
        " ",
        "Flur",
        "Collagen\\Flur",
        "D:Flur",
        "\\Flur",
        "..\\Flur",
        "%USERPROFILE%\\Flur",
        "https://beispiel.de/flur",
        "D:\\Collagen\\..\\Windows",
        "D:\\Collagen\\.\\Flur",
        "D:\\a\\\\b",
        "D:\\Flur.",
        "D:\\Flur \\x",
        "D:\\ Flur",
        "D:\\CON",
        "D:\\Collagen\\nul.txt",
        "D:\\Flur:versteckt",
        "D:\\Flur?",
        "D:\\a|b",
        "D:\\a\nb",
        "D:\\a\0b",
        "D:\\\u{202e}ruF",
        "\\\\nas",
        "\\\\",
        "\\\\?\\D:\\Flur",
        "\\\\.\\PhysicalDrive0",
        &format!("D:\\{}", "a".repeat(200)),
    ];
    for text in boese {
        let grund = ort(text).unwrap_err();
        assert!(grund.contains("Zielordner"), "{text:?}: {grund}");
    }
}

#[test]
fn seitenverhaeltnis() {
    let form =
        |wert: Value| mit("seitenverhaeltnis", wert).map(|u| (u.rahmen().breite, u.rahmen().hoehe));
    assert_eq!(form(json!([3, 2])), Ok((2400, 1600)));
    assert_eq!(form(json!([2, 3])), Ok((2400, 1600)));
    assert_eq!(form(json!([0.001, 0.001])), Ok((2400, 2400)));
    assert_eq!(form(json!([10, 1])), Ok((2400, 240)));
    assert_eq!(form(json!([1e300, 1.5e300])), Ok((2400, 1600)));
    let boese = [
        json!([0, 1]),
        json!([0, 0]),
        json!([-3, 2]),
        json!([-3, -2]),
        json!([10.1, 1]),
        json!([1e308, 1e-308]),
        json!([5e-324, 1]),
        json!([3]),
        json!([3, 2, 1]),
        json!(["3", "2"]),
        json!([3, null]),
        json!("3:2"),
        json!(1.5),
    ];
    for wert in boese {
        let grund = form(wert.clone()).unwrap_err();
        assert!(
            grund.to_lowercase().contains("seitenverh"),
            "{wert}: {grund}"
        );
    }
    // NaN und unendlich gibt es in JSON nicht, dann ist die ganze Datei keine.
    for zahl in ["NaN", "Infinity", "-Infinity", "1e999"] {
        let text = gueltig().to_string().replace("15.2", zahl);
        assert!(text.contains(zahl) && lesen(text.as_bytes()).is_err());
    }
}

#[test]
fn anzahl() {
    for zahl in [1, 9999] {
        assert_eq!(mit("anzahl", json!(zahl)).unwrap().anzahl, Some(zahl));
    }
    let boese = [
        json!(0),
        json!(-1),
        json!(10_000),
        json!(u64::MAX),
        json!(1.5),
        json!("24"),
        json!([]),
    ];
    for wert in boese {
        let grund = mit("anzahl", wert).unwrap_err();
        assert!(grund.contains("1 bis 9999"), "{grund}");
    }
}

// Die Auswahl daraus

fn uhr() -> NaiveDateTime {
    let tag = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
    tag.and_hms_opt(20, 0, 0).unwrap()
}

fn id(nr: i64) -> FotoId {
    FotoId::neu(&format!("{FOTOS}\\{nr}.jpg"), 1, nr)
}

struct Test {
    z: Zustand,
    ms: u64,
}

impl Test {
    fn neu() -> Self {
        let einstellungen = Einstellungen {
            zielordner: "D:\\Bilderrahmen".into(),
            ..Default::default()
        };
        let z = Zustand::neu(einstellungen, vec![], Zeit { ms: 0, uhr: uhr() });
        Self { z, ms: 0 }
    }

    /// Mitten im Aussuchen, vier fast gleiche Fotos, eins ist entschieden.
    fn beim_aussuchen() -> Self {
        let mut t = Self::neu();
        t.los(Befehl::NeueAuswahl);
        t.fotos(5);
        t.los(Befehl::Starten);
        t.los(Befehl::Entscheiden(Entscheidung::Ja));
        t.los(Befehl::NameSetzen("Bilderrahmen".into()));
        assert_eq!(t.z.ansicht, Ansicht::Aussuchen);
        t
    }

    fn fotos(&mut self, anzahl: i64) {
        let foto = |nr: i64| FotoInfo {
            id: id(nr),
            pfad: format!("{FOTOS}\\{nr}.jpg").into(),
            name: nr.to_string(),
            breite: 3000,
            hoehe: 2000,
            zeit: uhr() + Duration::seconds(nr),
            aufnahme_bekannt: true,
            geaendert: nr,
            aehnlich: (nr > 0).then_some(1),
            verwackelt: false,
            vorschlag: None,
        };
        self.los(Befehl::Gemeldet(Meldung::OrdnerGelesen {
            ordner: FOTOS.into(),
            fotos: (0..anzahl).map(foto).collect(),
            neu_fuer: Some(self.a().id.clone()),
        }));
    }

    fn los(&mut self, befehl: Befehl) -> Vec<Auftrag> {
        self.ms += 1000;
        let uhr = uhr() + Duration::milliseconds(self.ms as i64);
        anwenden(&mut self.z, befehl, Zeit { ms: self.ms, uhr })
    }

    fn kommt(&mut self, u: Uebergabe) -> Vec<Auftrag> {
        let auftraege = self.los(Befehl::UebergabeOeffnen(Box::new(u)));
        // Beim Öffnen wird nichts abgelegt, das keine offene Auswahl betrifft.
        let neu = self.z.entwurf.as_ref().map(|a| a.id.clone());
        for auftrag in &auftraege {
            if let Auftrag::Abgleichen(id) | Auftrag::Nummerieren(id) | Auftrag::StandAblegen(id) =
                auftrag
            {
                assert_ne!(Some(id), neu.as_ref());
            }
        }
        auftraege
    }

    fn a(&self) -> &Auswahl {
        self.z.aktiv().unwrap()
    }

    fn von(&self, name: &str) -> &Auswahl {
        let mut alle = self.z.entwurf.iter().chain(&self.z.auswahlen);
        alle.find(|a| a.name == name).unwrap()
    }

    fn weiter(&mut self, name: &str) {
        let id = self.von(name).id.clone();
        self.los(Befehl::Weitermachen(id));
    }

    fn zahl(&self) -> usize {
        self.z.entwurf.iter().chain(&self.z.auswahlen).count()
    }
}

/// Alles, was jemand eingestellt oder entschieden hat
fn inhalt(a: &Auswahl) -> Auswahl {
    let mut a = a.clone();
    (a.geaendert, a.dauer_ms) = (uhr(), 0);
    a.herkunft = Default::default();
    a
}

fn hinweise(auftraege: &[Auftrag]) -> Vec<Hinweis> {
    let hinweise = auftraege.iter().filter_map(|a| match a {
        Auftrag::Hinweis(h) => Some(h.clone()),
        _ => None,
    });
    hinweise.collect()
}

#[test]
fn daraus_wird_eine_fertig_eingerichtete_auswahl() {
    let mut t = Test::neu();
    let auftraege = t.kommt(flur());
    assert_eq!(hinweise(&auftraege), [Hinweis::UebergabeDa("Flur".into())]);
    // Für den Zielordner gilt dieselbe Prüfung wie von Hand.
    let a = t.a().clone();
    assert!(auftraege.contains(&Auftrag::ZielPruefen {
        auswahl: a.id.clone(),
        ort: FLUR.into(),
    }));
    assert_eq!(auftraege.len(), 2);
    assert_eq!(t.z.ansicht, Ansicht::Ordner);
    assert_eq!((a.name.as_str(), a.ablage.ort.as_str()), ("Flur", FLUR));
    assert_eq!(
        (a.rahmen.breite, a.rahmen.hoehe, a.ziel),
        (2400, 1611, Some(24))
    );
    assert!(a.volle_aufloesung && a.ordner.is_empty());

    t.fotos(3);
    t.los(Befehl::Starten);
    assert_eq!(t.z.ansicht, Ansicht::Aussuchen);
    assert_eq!((t.zahl(), t.a().name.as_str()), (1, "Flur"));
}

#[test]
fn vorgaben_fuer_den_bilderrahmen_und_die_collage_mischen_sich_nicht() {
    let mut t = Test::beim_aussuchen();
    t.los(Befehl::AnsichtOeffnen(Ansicht::Ordner));
    t.los(Befehl::RahmenSetzen(Rahmen::neu("", 1000, 700)));
    let mut ablage = t.a().ablage.clone();
    ablage.qualitaet = 61;
    t.los(Befehl::AblageSetzen(ablage));
    t.kommt(flur());
    assert_eq!(t.a().ablage.qualitaet, AblageEinst::default().qualitaet);
    t.fotos(3);
    t.los(Befehl::Starten);
    // „Wie zuletzt“ meint weiter die letzte eigene Auswahl.
    t.los(Befehl::NeueAuswahl);
    let neu = t.a();
    assert_eq!((neu.rahmen.breite, neu.ablage.qualitaet), (1000, 61));
    assert_eq!(neu.ablage.ort, "D:\\Bilderrahmen");
    assert_eq!(
        (neu.uebergabe.as_ref(), neu.volle_aufloesung),
        (None, false)
    );
}

#[test]
fn zweimal_dieselbe_datei_legt_nichts_doppelt_an() {
    let mut t = Test::neu();
    t.kommt(flur());
    let vorher = t.z.clone();
    let auftraege = t.kommt(flur());
    assert_eq!(
        auftraege,
        [Auftrag::Hinweis(Hinweis::UebergabeSchonDa("Flur".into()))]
    );
    assert_eq!(
        (&t.z.entwurf, t.z.ansicht),
        (&vorher.entwurf, vorher.ansicht)
    );

    // Auch nach dem Haus, ohne einen einzigen Ordner
    t.los(Befehl::Startseite);
    assert_eq!((t.zahl(), t.z.ansicht), (1, Ansicht::Start));
    t.kommt(flur());
    assert_eq!((t.zahl(), t.z.ansicht), (1, Ansicht::Ordner));
    assert_eq!(t.a().name, "Flur");

    // Und mitten im Aussuchen: Dort bleibt alles, wie es ist.
    t.fotos(5);
    t.los(Befehl::Starten);
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.los(Befehl::VergleichOeffnen);
    t.los(Befehl::VergleichWaehlen(id(2)));
    let (a, vergleich) = (inhalt(t.a()), t.z.vergleich.clone());
    let auftraege = t.kommt(flur());
    assert_eq!(
        hinweise(&auftraege),
        [Hinweis::UebergabeSchonDa("Flur".into())]
    );
    assert_eq!((inhalt(t.a()), &t.z.vergleich), (a.clone(), &vergleich));

    // Von der Startseite geht es dort weiter, der Stand zählt dabei nicht als neuer.
    t.los(Befehl::Startseite);
    let folge = t.a().folge;
    t.kommt(flur());
    assert_eq!((t.zahl(), t.z.ansicht), (1, Ansicht::Aussuchen));
    assert_eq!((inhalt(t.a()).fotos, t.a().folge), (a.fotos, folge));
}

#[test]
fn nur_was_die_collage_geaendert_hat_zieht_nach() {
    let mut t = Test::neu();
    t.kommt(flur());
    t.fotos(5);
    t.los(Befehl::Starten);
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.los(Befehl::NameSetzen("Mein Flur".into()));
    let vorher = inhalt(t.a());
    // Groß und klein, Schrägstriche und Einheit machen keine andere Collage daraus.
    let gleich = Uebergabe {
        zielordner: "d:\\collagen\\FLUR".into(),
        seitenverhaeltnis: [102.0, 152.0],
        anzahl: Some(30),
        ..flur()
    };
    let auftraege = t.kommt(gleich.clone());
    assert_eq!(
        hinweise(&auftraege),
        [Hinweis::UebergabeSchonDa("Mein Flur".into())]
    );
    assert_eq!(t.zahl(), 1);
    assert_eq!((t.a().name.as_str(), t.a().ziel), ("Mein Flur", Some(30)));
    assert_eq!(
        (&t.a().ablage, &t.a().fotos),
        (&vorher.ablage, &vorher.fotos)
    );
    assert_eq!(t.a().rahmen, vorher.rahmen);
    // Fertige Bilder rührt das nicht an, gesichert wird es.
    assert!(auftraege.contains(&Auftrag::StandSichern(t.a().id.clone())));
    assert!(
        !auftraege
            .iter()
            .any(|a| matches!(a, Auftrag::Abgleichen(_) | Auftrag::Nummerieren(_)))
    );

    t.kommt(Uebergabe {
        name: "Diele".into(),
        anzahl: None,
        ..gleich
    });
    assert_eq!((t.a().name.as_str(), t.a().ziel), ("Diele", None));

    // Ein anderes Verhältnis oder ein anderer Ordner ist eine andere Auswahl.
    t.kommt(Uebergabe {
        seitenverhaeltnis: [1.0, 1.0],
        ..flur()
    });
    t.kommt(Uebergabe {
        zielordner: "D:\\Collagen\\Bad".into(),
        ..flur()
    });
    assert_eq!(t.zahl(), 3);
    assert_eq!(t.von("Diele").fotos, vorher.fotos);
}

// Was gerade offen ist

#[test]
fn mitten_im_vergleich_und_beim_bearbeiten_geht_nichts_verloren() {
    let mut t = Test::beim_aussuchen();
    t.los(Befehl::VergleichOeffnen);
    t.los(Befehl::VergleichWaehlen(id(2)));
    t.los(Befehl::VergleichGross(Some(id(3))));
    let (vergleich, a) = (t.z.vergleich.clone().unwrap(), inhalt(t.a()));
    let auftraege = t.kommt(flur());
    let pausiert = t.von("Bilderrahmen");
    assert_eq!(inhalt(pausiert), a);
    assert!(auftraege.contains(&Auftrag::StandSofortSichern(pausiert.id.clone())));
    assert!(t.z.vergleich.is_none());
    t.weiter("Bilderrahmen");
    assert_eq!(t.z.vergleich.as_ref(), Some(&vergleich));
    // Nur einmal: Wer ihn danach verlässt, bekommt ihn nicht wieder.
    t.los(Befehl::Startseite);
    t.weiter("Bilderrahmen");
    assert!(t.z.vergleich.is_none());

    t.los(Befehl::Drehen(1));
    let a = inhalt(t.a());
    assert!(a.aktuell.is_some());
    t.kommt(flur());
    assert_eq!(inhalt(t.von("Bilderrahmen")), a);
    t.weiter("Bilderrahmen");
    assert_eq!(
        (t.a().aktuell.clone(), t.z.ansicht),
        (a.aktuell, Ansicht::Aussuchen)
    );
    assert_eq!(t.zahl(), 2);
}

#[test]
fn was_inzwischen_entschieden_ist_fehlt_im_pausierten_vergleich() {
    let mut t = Test::beim_aussuchen();
    t.los(Befehl::VergleichOeffnen);
    t.los(Befehl::VergleichWaehlen(id(2)));
    t.kommt(flur());
    let ja = FotoStand {
        entscheidung: Some(Entscheidung::Ja),
        ..Default::default()
    };
    t.z.auswahlen[0].fotos.insert(id(2), ja.clone());
    t.weiter("Bilderrahmen");
    let v = t.z.vergleich.clone().unwrap();
    assert_eq!((v.fotos.len(), v.gewaehlt.len()), (3, 0));

    t.kommt(flur());
    let pausiert = t.z.auswahlen.iter_mut().find(|a| a.name == "Bilderrahmen");
    let pausiert = pausiert.unwrap();
    for nr in [1, 3] {
        pausiert.fotos.insert(id(nr), ja.clone());
    }
    t.weiter("Bilderrahmen");
    assert!(
        t.z.vergleich.is_none(),
        "mit einem Foto gibt es nichts zu vergleichen"
    );
}

#[test]
fn ein_export_laeuft_weiter() {
    let mut t = Test::beim_aussuchen();
    let export = Export {
        auswahl: t.a().id.clone(),
        fotos: vec![id(0)],
        ort: PathBuf::from("E:\\Stick"),
        fertig: 0,
        wartet: false,
        bricht_ab: false,
    };
    t.z.export = Some(export.clone());
    let auftraege = t.kommt(flur());
    assert!(!auftraege.contains(&Auftrag::ExportAbbrechen));
    assert_eq!(t.z.export, Some(export));
}

#[test]
fn ein_vorbereiteter_entwurf_bleibt_auch_ohne_ordner() {
    let mut t = Test::neu();
    // Unberührt: Davon bleibt nichts liegen, wie beim Klick aufs Haus.
    t.los(Befehl::NeueAuswahl);
    t.kommt(flur());
    assert_eq!(t.zahl(), 1);
    t.los(Befehl::Startseite);

    t.los(Befehl::NeueAuswahl);
    t.los(Befehl::NameSetzen("Für Oma".into()));
    t.los(Befehl::EinstellungenOeffnen(Bereich::NeueAuswahlen));
    let bad = Uebergabe {
        name: "Bad".into(),
        zielordner: "D:\\Bad".into(),
        ..flur()
    };
    let auftraege = t.kommt(bad);
    assert_eq!(t.z.einstellungen_offen, None);
    let oma = t.von("Für Oma").id.clone();
    assert!(auftraege.contains(&Auftrag::StandSofortSichern(oma)));
    assert_eq!((t.a().name.as_str(), t.zahl()), ("Bad", 3));
    // Eine Karte ohne Ordner führt dorthin, wo sie zu wählen sind, und von dort geht es los.
    t.los(Befehl::Startseite);
    t.weiter("Bad");
    assert_eq!((t.z.ansicht, t.a().name.as_str()), (Ansicht::Ordner, "Bad"));
    t.fotos(3);
    t.los(Befehl::Starten);
    assert_eq!(
        (t.z.ansicht, t.a().name.as_str()),
        (Ansicht::Aussuchen, "Bad")
    );
}

#[test]
fn der_stand_merkt_sich_die_uebergabe_und_alte_staende_haben_keine() {
    let mut t = Test::neu();
    t.kommt(flur());
    let text = serde_json::to_string(t.a()).unwrap();
    let wieder: Auswahl = serde_json::from_str(&text).unwrap();
    assert_eq!(wieder.uebergabe, Some(flur()));
    let ohne = Auswahl::neu(AuswahlId("a".into()), uhr());
    assert!(!serde_json::to_string(&ohne).unwrap().contains("uebergabe"));
}
