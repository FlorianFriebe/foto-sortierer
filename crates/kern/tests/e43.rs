//! Vorlagen und Vorgaben für neue Auswahlen (E43).
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

use std::collections::BTreeSet;

use chrono::{Duration, NaiveDate, NaiveDateTime};
use kern::{
    anwenden,
    auswahl::*,
    befehl::{Auftrag, Befehl, Hinweis, Meldung},
    einstellungen::{Einstellungen, Vorlage},
    zustand::{FotoInfo, Zeit, Zustand},
};
use serde_json::{Value, json};

const FOTOS: &str = "D:\\Fotos\\Meer";

fn uhr() -> NaiveDateTime {
    let tag = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
    tag.and_hms_opt(20, 0, 0).unwrap()
}

struct Test {
    z: Zustand,
    ms: u64,
}

impl Test {
    fn neu() -> Self {
        Self::mit(Einstellungen {
            zielordner: "D:\\Bilderrahmen".into(),
            ..Default::default()
        })
    }

    fn mit(einstellungen: Einstellungen) -> Self {
        let z = Zustand::neu(einstellungen, vec![], Zeit { ms: 0, uhr: uhr() });
        Self { z, ms: 0 }
    }

    fn los(&mut self, befehl: Befehl) -> Vec<Auftrag> {
        self.ms += 1000;
        let uhr = uhr() + Duration::milliseconds(self.ms as i64);
        anwenden(&mut self.z, befehl, Zeit { ms: self.ms, uhr })
    }

    fn a(&self) -> &Auswahl {
        self.z.aktiv().unwrap()
    }

    fn vorlagen(&self) -> &[Vorlage] {
        &self.z.einstellungen.vorlagen
    }

    fn namen(&self) -> Vec<&str> {
        self.vorlagen().iter().map(|v| v.name.as_str()).collect()
    }

    /// Legt eine Auswahl mit einem Foto an und beginnt mit dem Aussuchen.
    fn mit_foto(&mut self) {
        self.los(Befehl::NeueAuswahl);
        let foto = FotoInfo {
            id: FotoId::neu(&format!("{FOTOS}\\IMG_1.jpg"), 1, 1),
            pfad: format!("{FOTOS}\\IMG_1.jpg").into(),
            name: "IMG_1".into(),
            breite: 3000,
            hoehe: 2000,
            zeit: uhr(),
            aufnahme_bekannt: true,
            geaendert: 1,
            aehnlich: None,
            verwackelt: false,
            vorschlag: None,
        };
        self.los(Befehl::Gemeldet(Meldung::OrdnerGelesen {
            ordner: FOTOS.into(),
            fotos: vec![foto],
            neu_fuer: Some(self.a().id.clone()),
        }));
        self.los(Befehl::Starten);
        assert!(self.z.entwurf.is_none() && self.z.aktuell().is_some());
    }
}

fn hinweise(auftraege: &[Auftrag]) -> Vec<&Hinweis> {
    let hinweise = auftraege.iter().filter_map(|a| match a {
        Auftrag::Hinweis(h) => Some(h),
        _ => None,
    });
    hinweise.collect()
}

/// Jeder Wert weicht vom Anfang ab. Ein neues Feld fehlt hier und lässt sich nicht übersetzen.
fn alles_anders(a: &mut Auswahl) {
    a.sammeln = Sammeln::Hochkant;
    a.rahmen = Rahmen {
        name: "Oma".into(),
        breite: 1000,
        hoehe: 700,
        mehr: Mehr::new(),
    };
    a.volle_aufloesung = true;
    a.ablauf = Ablauf::Nacheinander;
    a.ziel = Some(25);
    a.ziel_zuletzt = 25;
    a.ablage = AblageEinst {
        ort: "E:\\Oma".into(),
        qualitaet: 70,
        hoechstgroesse_an: true,
        hoechstgroesse_mb: 3.5,
        getrennt: false,
        name: NameEinst {
            teile: vec![Baustein::EigenerName, Baustein::Nummer],
            text: "Oma".into(),
            trenner: Trenner::Leerzeichen,
            start: 7,
            stellen: 4,
        },
        mehr: Mehr::new(),
    };
    a.text = TextEinst {
        an: true,
        datum: false,
        ort: false,
        notiz: true,
        datumsformat: Datumsformat::Jahr,
        platz: [0.5, 0.25],
        stil: TextStil {
            schriftart: Schriftart::Elegant,
            groesse: 150,
            farbe: [1, 2, 3],
            grossbuchstaben: true,
            hintergrund: Hintergrund::Kasten,
            hintergrundfarbe: [4, 5, 6],
            staerke: 10,
            hoehe: 20,
            breite: 30,
            ausrichtung: Some(Ausrichtung::Block),
            umbruch: Umbruch::NurBeiEnter,
            mehr: Mehr::new(),
        },
        mehr: Mehr::new(),
    };
}

/// Alle Werte mit ihrem Weg, etwa `ablage.name.start`.
fn werte(weg: &str, wert: &Value, alle: &mut BTreeSet<(String, String)>) {
    match wert {
        Value::Object(felder) => {
            for (name, wert) in felder {
                werte(&format!("{weg}.{name}"), wert, alle);
            }
        }
        wert => {
            alle.insert((weg.to_owned(), wert.to_string()));
        }
    }
}

/// Die Wege, deren Werte in beiden gleich sind
fn gleiche(a: &Auswahl, b: &Auswahl) -> BTreeSet<String> {
    let [a, b] = [a, b].map(|a| {
        let mut alle = BTreeSet::new();
        werte("", &serde_json::to_value(a).unwrap(), &mut alle);
        alle
    });
    a.intersection(&b).map(|(weg, _)| weg.clone()).collect()
}

/// Was eine Vorlage von der Auswahl nicht kennt, siehe [`Vorlage::von`].
const EIGENES: [&str; 11] = [
    ".version",
    ".id",
    ".name",
    ".geaendert",
    ".folge",
    ".ordner",
    ".zeitraum",
    ".fotos",
    ".verlauf",
    ".aktuell",
    ".phase",
];

/// Kommt ein Feld dazu, auch tief in Ablage oder Text, und die Vorlage nimmt es nicht mit, steht es
/// in der neuen Auswahl noch auf Anfang und fällt hier auf.
#[test]
fn neue_auswahl_aus_vorlage_entspricht_ihr_in_jedem_feld() {
    let mut t = Test::neu();
    t.los(Befehl::NeueAuswahl);
    let anfang = t.a().clone();
    alles_anders(t.z.entwurf.as_mut().unwrap());
    let muster = t.a().clone();
    t.los(Befehl::VorlageMerken(None, "Oma".into()));

    // Nicht über „Wie zuletzt“
    t.z.einstellungen.wie_zuletzt = false;
    t.los(Befehl::NeueAuswahl);
    assert_eq!(t.a().rahmen, Rahmen::default());
    let auftraege = t.los(Befehl::VorlageAnwenden(0));
    let uebernommen = Hinweis::VorlageUebernommen("Oma".into());
    assert_eq!(hinweise(&auftraege), [&uebernommen]);
    let neu = t.a().clone();
    assert!(t.vorlagen()[0].passt_zu(&neu));

    let eigenes = |weg: &str| {
        let mut eigenes = EIGENES.iter();
        eigenes.any(|e| weg == *e || weg.starts_with(&format!("{e}."))) || weg == ".dauer_ms"
    };
    let noch_wie_am_anfang = gleiche(&anfang, &neu);
    let vergessen: Vec<_> = noch_wie_am_anfang.iter().filter(|w| !eigenes(w)).collect();
    assert!(vergessen.is_empty(), "nicht aus der Vorlage: {vergessen:?}");
    // Und genau die Werte der Vorlage
    let mut erwartet = neu.clone();
    alles_anders(&mut erwartet);
    assert_eq!(neu, erwartet);
    assert_eq!(muster.ablage, neu.ablage);
}

#[test]
fn ordner_und_fotos_bleiben_beim_anwenden() {
    let mut t = Test::neu();
    t.los(Befehl::NeueAuswahl);
    alles_anders(t.z.entwurf.as_mut().unwrap());
    t.los(Befehl::VorlageMerken(None, "Oma".into()));
    t.z.entwurf = None;
    t.mit_foto();
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    let vorher = t.a().clone();
    let auftraege = t.los(Befehl::VorlageAnwenden(0));
    assert!(auftraege.contains(&Auftrag::StandSichern(vorher.id.clone())));
    assert!(auftraege.contains(&Auftrag::Abgleichen(vorher.id.clone())));
    let mut erwartet = vorher.clone();
    alles_anders(&mut erwartet);
    let nachher = t.a();
    (erwartet.geaendert, erwartet.dauer_ms) = (nachher.geaendert, nachher.dauer_ms);
    (erwartet.folge, erwartet.herkunft) = (nachher.folge, nachher.herkunft.clone());
    assert_eq!(*nachher, erwartet);
    assert_eq!(nachher.ordner, vorher.ordner);
    assert_eq!(
        nachher.entscheidung(nachher.fotos.keys().next().unwrap()),
        Some(Entscheidung::Ja)
    );
}

#[test]
fn aendern_umbenennen_und_entfernen_lassen_auswahlen_in_ruhe() {
    let mut t = Test::neu();
    t.mit_foto();
    alles_anders(&mut t.z.auswahlen[0]);
    t.los(Befehl::VorlageMerken(None, "Oma".into()));
    t.los(Befehl::NeueAuswahl);
    t.los(Befehl::VorlageAnwenden(0));
    let bestehende = (t.z.auswahlen.clone(), t.z.entwurf.clone());

    // Eine dritte Auswahl ersetzt die Vorlage
    let mut dritte = Auswahl::neu(AuswahlId("dritte".into()), uhr());
    dritte.rahmen = Rahmen::neu("4K", 3840, 2160);
    dritte.text.an = true;
    t.z.auswahlen.push(dritte);
    let id = AuswahlId("dritte".into());
    for befehl in [
        Befehl::VorlageMerken(Some(id), "Oma".into()),
        Befehl::VorlageUmbenennen(0, "Groß".into()),
        Befehl::VorlageEntfernen(0),
    ] {
        let auftraege = t.los(befehl.clone());
        assert!(auftraege.contains(&Auftrag::EinstellungenSichern));
        assert_eq!(auftraege.len(), 2, "{befehl:?}: {auftraege:?}");
        if let Some(v) = t.vorlagen().first() {
            assert_eq!(v.vorgaben.rahmen.breite, 3840);
        }
        let jetzt = (t.z.auswahlen[..1].to_vec(), t.z.entwurf.clone());
        assert!(jetzt == bestehende, "{befehl:?} ändert eine Auswahl");
    }
    assert!(t.vorlagen().is_empty());
}

#[test]
fn namen_sind_eindeutig_und_nie_leer() {
    let mut t = Test::neu();
    t.los(Befehl::NeueAuswahl);
    for name in ["", " ", " Oma ", "Oma", "Flur"] {
        t.los(Befehl::VorlageMerken(None, name.into()));
    }
    assert_eq!(t.namen(), ["Vorlage", "Vorlage 2", "Oma", "Flur"]);
    // Gleicher Name beim Umbenennen: Keine geht dabei verloren
    let auftraege = t.los(Befehl::VorlageUmbenennen(3, " Oma ".into()));
    let heisst = Hinweis::VorlageUmbenannt("Oma 2".into());
    assert_eq!(hinweise(&auftraege), [&heisst]);
    for (nr, name) in [(2, "Oma"), (2, "  "), (9, "Weg")] {
        assert!(t.los(Befehl::VorlageUmbenennen(nr, name.into())).is_empty());
    }
    t.los(Befehl::VorlageUmbenennen(0, "x".repeat(200)));
    assert_eq!(t.vorlagen()[0].name.chars().count(), NAME_LAENGE);
    let auftraege = t.los(Befehl::VorlageEntfernen(2));
    let entfernt = Hinweis::VorlageEntfernt("Oma".into());
    assert_eq!(hinweise(&auftraege), [&entfernt]);
    assert_eq!(t.namen()[1..], ["Vorlage 2", "Oma 2"]);
    assert!(t.los(Befehl::VorlageEntfernen(9)).is_empty());
    assert!(t.los(Befehl::VorlageAnwenden(9)).is_empty());
}

#[test]
fn vorlage_passt_nur_solange_alles_gleich_ist() {
    let mut t = Test::neu();
    t.los(Befehl::NeueAuswahl);
    t.los(Befehl::VorlageMerken(None, "Oma".into()));
    let passt = |t: &Test| t.vorlagen()[0].passt_zu(t.a());
    assert!(passt(&t));
    // Name und Zeitraum gehören nicht dazu
    t.los(Befehl::NameSetzen("Flur".into()));
    let mut zeitraum = t.a().zeitraum;
    zeitraum.art = ZeitraumArt::LetztesJahr;
    t.los(Befehl::ZeitraumSetzen(zeitraum));
    assert!(passt(&t));
    for befehl in [
        Befehl::RahmenSetzen(Rahmen::neu("8 Zoll", 1024, 768)),
        Befehl::ZielmengeAn(true),
        Befehl::AblaufSetzen(Ablauf::Nacheinander),
        Befehl::ZielordnerSetzen("E:\\Oma".into()),
    ] {
        t.los(befehl.clone());
        assert!(!passt(&t), "{befehl:?}");
        t.los(Befehl::VorlageAnwenden(0));
        assert!(passt(&t), "{befehl:?}");
    }
}

/// Wer mitten im zweiten Durchgang auf „In einem Durchgang“ wechselt, sucht wieder aus.
#[test]
fn vorlage_beendet_den_zweiten_durchgang() {
    let mut t = Test::neu();
    t.mit_foto();
    t.los(Befehl::VorlageMerken(None, "Zusammen".into()));
    (t.z.auswahlen[0].ablauf, t.z.auswahlen[0].phase) = (Ablauf::Nacheinander, Phase::Zuschneiden);
    t.los(Befehl::VorlageMerken(None, "Nacheinander".into()));
    t.los(Befehl::VorlageAnwenden(1));
    assert_eq!(t.a().phase, Phase::Zuschneiden);
    t.los(Befehl::VorlageAnwenden(0));
    assert_eq!(
        (t.a().ablauf, t.a().phase),
        (Ablauf::Zusammen, Phase::Aussuchen)
    );
}

/// Eine Vorlage ohne Zielordner nimmt der Auswahl ihren nicht weg.
#[test]
fn ohne_zielordner_bleibt_der_bisherige() {
    let mut t = Test::mit(Einstellungen::default());
    t.los(Befehl::NeueAuswahl);
    t.los(Befehl::VorlageMerken(None, "Ohne".into()));
    t.los(Befehl::ZielordnerSetzen("E:\\Oma".into()));
    t.los(Befehl::RahmenSetzen(Rahmen::neu("8 Zoll", 1024, 768)));
    t.los(Befehl::VorlageAnwenden(0));
    assert_eq!(t.a().ablage.ort, "E:\\Oma");
    assert_eq!(t.a().rahmen, Rahmen::default());
    assert!(t.vorlagen()[0].passt_zu(t.a()));
}

/// So sahen Vorlagen aus, bevor Text und Zielmenge dazukamen.
#[test]
fn vorlagen_von_frueher_laden_und_lassen_den_text_in_ruhe() {
    let alt = json!({
        "version": 1,
        "vorlagen": [{
            "name": "Oma",
            "vorgaben": {
                "sammeln": "Quer",
                "rahmen": { "name": "8 Zoll", "breite": 1024, "hoehe": 768 },
                "ablage": { "ort": "E:\\Oma", "qualitaet": 80 },
                "spaeter": 1,
            },
            "auch_spaeter": true,
        }],
    });
    let mut einstellungen: Einstellungen = serde_json::from_value(alt.clone()).unwrap();
    einstellungen.begrenzen();
    assert!(einstellungen.wie_zuletzt);
    let mut t = Test::mit(einstellungen);
    t.los(Befehl::NeueAuswahl);
    let entwurf = t.z.entwurf.as_mut().unwrap();
    (entwurf.text.an, entwurf.ziel, entwurf.ziel_zuletzt) = (true, Some(30), 30);
    t.los(Befehl::VorlageAnwenden(0));
    let a = t.a();
    assert_eq!((a.rahmen.breite, a.ablage.qualitaet), (1024, 80));
    assert_eq!(
        (a.sammeln, a.ablage.ort.as_str()),
        (Sammeln::Quer, "E:\\Oma")
    );
    assert_eq!((a.text.an, a.ziel, a.ziel_zuletzt), (true, Some(30), 30));
    assert!(t.vorlagen()[0].passt_zu(a));
    // Unbekanntes bleibt erhalten
    let neu = serde_json::to_value(&t.z.einstellungen).unwrap();
    assert_eq!(neu["vorlagen"][0]["auch_spaeter"], json!(true));
    assert_eq!(neu["vorlagen"][0]["vorgaben"]["spaeter"], json!(1));
}

#[test]
fn werte_einer_geaenderten_datei_bleiben_in_ihren_grenzen() {
    let mut e = Einstellungen::default();
    let mut a = Auswahl::neu(AuswahlId("a".into()), uhr());
    a.rahmen = Rahmen::neu("Winzig", 1, 1_000_000);
    a.ablage.qualitaet = 0;
    a.text.platz = [7.0, f32::NAN];
    a.text.stil.groesse = 9999;
    (a.ziel, a.ziel_zuletzt) = (Some(0), 100_000);
    e.vorlagen.push(Vorlage::von(&a, "Kaputt".into()));
    e.begrenzen();
    let v = &e.vorlagen[0];
    let r = &v.vorgaben.rahmen;
    assert_eq!((r.breite, r.hoehe), (100, 20_000));
    assert_eq!(v.vorgaben.ablage.qualitaet, 40);
    let text = v.text.as_ref().unwrap();
    assert_eq!((text.platz, text.stil.groesse), ([1.0, 0.5], 300));
    assert_eq!((v.ziel, v.ziel_zuletzt), (Some(1), Some(9999)));
}

/// Wie im Prototyp: Rahmen, Sammeln, Ablauf, Ablage und Qualität, nicht Text und Zielmenge.
#[test]
fn wie_zuletzt_oder_mit_dem_zielordner_aus_den_einstellungen() {
    let mut t = Test::neu();
    t.mit_foto();
    alles_anders(&mut t.z.auswahlen[0]);
    t.los(Befehl::NeueAuswahl);
    let (neu, letzte) = (t.a(), &t.z.auswahlen[0]);
    assert_eq!(neu.vorgaben(), letzte.vorgaben());
    assert_eq!((neu.text.an, neu.ziel), (false, None));

    t.z.entwurf = None;
    let mut einstellungen = t.z.einstellungen.clone();
    einstellungen.wie_zuletzt = false;
    t.los(Befehl::EinstellungenSetzen(Box::new(einstellungen)));
    let auftraege = t.los(Befehl::VorgabeZielordnerSuchen);
    assert_eq!(auftraege, [Auftrag::VorgabeZielordnerSuchen]);
    let auftraege = t.los(Befehl::VorgabeZielordnerSetzen("F:\\Rahmen".into()));
    assert_eq!(auftraege, [Auftrag::EinstellungenSichern]);
    t.los(Befehl::NeueAuswahl);
    let mut anfang = Auswahl::neu(AuswahlId("x".into()), uhr()).vorgaben();
    anfang.ablage.ort = "F:\\Rahmen".into();
    assert_eq!(t.a().vorgaben(), anfang);
}
