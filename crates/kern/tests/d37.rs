//! Abschluss, letzte Kontrolle und zwei Durchgänge (D37), über Befehle und ohne Dateien.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

use std::collections::BTreeMap;

use chrono::{Duration, NaiveDate, NaiveDateTime};
use kern::anwenden;
use kern::auswahl::*;
use kern::befehl::{Auftrag, Befehl, Hinweis, Meldung};
use kern::einstellungen::Einstellungen;
use kern::kontrolle::{
    Gesicht, Grund, alles_zugeschnitten, gruende, naechster_ordner, noch_zuzuschneiden,
};
use kern::zustand::{Ansicht, Filter, FotoInfo, Vorschlag, Werkzeug, Zeit, Zustand};

const MEER: &str = "D:\\Fotos\\Meer";
const BERGE: &str = "D:\\Fotos\\Berge";
const ZUSCHNITT: Option<Werkzeug> = Some(Werkzeug::Zuschnitt);

fn uhr() -> NaiveDateTime {
    let tag = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
    tag.and_hms_opt(16, 0, 0).unwrap()
}

fn foto(ordner: &str, nr: u32) -> FotoInfo {
    let pfad = format!("{ordner}\\IMG_{nr}.jpg");
    FotoInfo {
        id: FotoId::neu(&pfad, 1000 + u64::from(nr), 0),
        pfad: pfad.into(),
        name: format!("IMG_{nr}"),
        breite: 3000,
        hoehe: 2000,
        zeit: uhr() + Duration::minutes(i64::from(nr)),
        geaendert: 0,
        aufnahme_bekannt: true,
        aehnlich: None,
        verwackelt: false,
        vorschlag: None,
    }
}

fn fotos(ordner: &str, anzahl: u32) -> Vec<FotoInfo> {
    (0..anzahl).map(|nr| foto(ordner, nr)).collect()
}

struct Test {
    z: Zustand,
    ms: u64,
}

impl Test {
    fn neu(auswahlen: Vec<Auswahl>) -> Self {
        let mut einstellungen = Einstellungen {
            zielordner: "D:\\Bilderrahmen".into(),
            ..Einstellungen::default()
        };
        einstellungen.bedienung.schlauer_ausschnitt = false;
        let jetzt = Zeit { ms: 0, uhr: uhr() };
        Self {
            z: Zustand::neu(einstellungen, auswahlen, jetzt),
            ms: 0,
        }
    }

    /// Vier Fotos vom Meer, „Nacheinander“ ist gewählt.
    fn nacheinander() -> Self {
        let mut t = Self::neu(vec![]);
        t.los(Befehl::NeueAuswahl);
        t.ordner(MEER, fotos(MEER, 4), true);
        t.los(Befehl::AblaufSetzen(Ablauf::Nacheinander));
        t.los(Befehl::Starten);
        t
    }

    fn nach(&mut self, ms: u64, befehl: Befehl) -> Vec<Auftrag> {
        self.ms += ms;
        let jetzt = Zeit {
            ms: self.ms,
            uhr: uhr() + Duration::milliseconds(self.ms as i64),
        };
        anwenden(&mut self.z, befehl, jetzt)
    }

    fn los(&mut self, befehl: Befehl) -> Vec<Auftrag> {
        self.nach(1000, befehl)
    }

    fn ordner(&mut self, pfad: &str, fotos: Vec<FotoInfo>, neu: bool) {
        let neu_fuer = self.z.aktiv().map(|a| a.id.clone()).filter(|_| neu);
        self.los(Befehl::Gemeldet(Meldung::OrdnerGelesen {
            ordner: pfad.into(),
            fotos,
            neu_fuer,
        }));
    }

    fn entscheiden(&mut self, ja: &[bool]) {
        for ja in ja {
            let e = if *ja {
                Entscheidung::Ja
            } else {
                Entscheidung::Nein
            };
            self.los(Befehl::Entscheiden(e));
        }
    }

    fn a(&self) -> &Auswahl {
        self.z.aktiv().unwrap()
    }

    fn aktuell(&self) -> Option<&str> {
        let id = self.z.aktuell()?;
        self.z.foto(id).map(|f| f.name.as_str())
    }

    /// Was gerade zu sehen ist: Durchgang, Foto und Werkzeug
    fn hier(&self) -> (Phase, Option<&str>, Option<Werkzeug>) {
        (self.a().phase, self.aktuell(), self.z.werkzeug)
    }

    /// Das Programm endet und beginnt mit dem gesicherten Stand von vorn. Der Ordner ist noch nicht
    /// gelesen.
    fn neu_starten(&mut self) {
        let mut a = self.a().clone();
        let text = serde_json::to_string(&a).unwrap();
        a = serde_json::from_str(&text).unwrap();
        *self = Self::neu(vec![a]);
    }
}

#[test]
fn nacheinander_mit_pause_von_anfang_bis_ende() {
    use Phase::{Aussuchen, Zuschneiden};
    let mut t = Test::nacheinander();
    let id = t.a().id.clone();
    // Der Zuschnitt öffnet sich beim Aussuchen nie von allein
    for name in ["IMG_0", "IMG_1", "IMG_2", "IMG_3"] {
        assert_eq!(t.hier(), (Aussuchen, Some(name), None));
        t.entscheiden(&[name != "IMG_1"]);
    }
    assert_eq!(t.hier(), (Aussuchen, None, None));
    assert!(!alles_zugeschnitten(&t.z, t.a()));
    assert_eq!(noch_zuzuschneiden(&t.z, t.a()), 3);

    t.los(Befehl::ZweiterDurchgang);
    assert_eq!(t.hier(), (Zuschneiden, Some("IMG_0"), ZUSCHNITT));
    t.entscheiden(&[true]);
    assert_eq!(t.hier(), (Zuschneiden, Some("IMG_2"), ZUSCHNITT));

    // Pause auf der Startseite
    t.los(Befehl::Startseite);
    assert_eq!(t.z.werkzeug, None);
    t.los(Befehl::Weitermachen(id.clone()));
    assert_eq!(t.hier(), (Zuschneiden, Some("IMG_2"), ZUSCHNITT));

    // Zwischendurch ansehen oder etwas an der Auswahl ändern
    for ansicht in [Ansicht::Ansehen, Ansicht::Ordner] {
        t.los(Befehl::AnsichtOeffnen(ansicht));
        t.los(Befehl::AnsichtOeffnen(Ansicht::Aussuchen));
        assert_eq!(t.hier(), (Zuschneiden, Some("IMG_2"), ZUSCHNITT));
    }

    // Programm zu und wieder auf. Der Ordner ist erst später gelesen.
    t.neu_starten();
    t.los(Befehl::Weitermachen(id));
    assert_eq!(t.z.werkzeug, None, "noch kein Foto da");
    t.ordner(MEER, fotos(MEER, 4), false);
    assert_eq!(t.hier(), (Zuschneiden, Some("IMG_2"), ZUSCHNITT));

    // Nein nimmt heraus, Rückgängig geht zurück
    t.entscheiden(&[false]);
    assert_eq!(t.hier(), (Zuschneiden, Some("IMG_3"), ZUSCHNITT));
    t.los(Befehl::Rueckgaengig);
    assert_eq!(t.hier(), (Zuschneiden, Some("IMG_2"), ZUSCHNITT));
    assert_eq!(t.z.zahlen(t.a()).ja, 3);
    t.entscheiden(&[false, true]);
    assert_eq!(t.hier(), (Zuschneiden, None, None));
    assert!(alles_zugeschnitten(&t.z, t.a()));
    let zahlen = t.z.zahlen(t.a());
    assert_eq!((zahlen.ja, zahlen.nein, zahlen.offen), (2, 2, 0));
}

#[test]
fn esc_beendet_und_danach_geht_es_mit_den_uebrigen_weiter() {
    let mut t = Test::nacheinander();
    t.entscheiden(&[true, true, true, false]);
    t.los(Befehl::ZweiterDurchgang);
    t.entscheiden(&[true]);
    // Text zu, der Zuschnitt gehört zum Durchgang
    t.los(Befehl::WerkzeugOeffnen(Werkzeug::Text));
    t.los(Befehl::Schliessen);
    assert_eq!(t.hier(), (Phase::Zuschneiden, Some("IMG_1"), None));
    t.los(Befehl::Schliessen);
    assert_eq!(t.hier(), (Phase::Aussuchen, None, None));
    assert!(!alles_zugeschnitten(&t.z, t.a()));
    assert_eq!(noch_zuzuschneiden(&t.z, t.a()), 2);

    t.los(Befehl::ZweiterDurchgang);
    assert_eq!(t.hier(), (Phase::Zuschneiden, Some("IMG_1"), ZUSCHNITT));
    // Wer den Text offen hat, behält ihn beim nächsten Foto
    t.los(Befehl::WerkzeugOeffnen(Werkzeug::Text));
    t.entscheiden(&[true]);
    assert_eq!(t.z.werkzeug, Some(Werkzeug::Text));
    t.entscheiden(&[true]);
    assert!(alles_zugeschnitten(&t.z, t.a()));
    // Auch nach Esc auf der Schlussseite ist nichts mehr zu tun
    t.los(Befehl::Schliessen);
    assert!(alles_zugeschnitten(&t.z, t.a()));
    // Noch einmal beginnt von vorn
    t.los(Befehl::ZweiterDurchgang);
    assert_eq!(t.aktuell(), Some("IMG_0"));
    assert_eq!(noch_zuzuschneiden(&t.z, t.a()), 3);
}

#[test]
fn rueckgaengig_bis_ins_aussuchen_schliesst_den_zuschnitt() {
    let mut t = Test::nacheinander();
    t.entscheiden(&[true; 4]);
    t.los(Befehl::ZweiterDurchgang);
    t.los(Befehl::Rueckgaengig);
    assert_eq!(t.hier(), (Phase::Aussuchen, Some("IMG_3"), None));
    t.entscheiden(&[true]);
    assert_eq!(t.hier(), (Phase::Aussuchen, None, None));
}

#[test]
fn neue_fotos_gehen_im_zweiten_durchgang_nicht_verloren() {
    let mut t = Test::nacheinander();
    t.entscheiden(&[true, false, false, false]);
    t.los(Befehl::ZweiterDurchgang);
    // Während des Zuschneidens unterbricht ein neues Foto niemanden
    t.ordner(MEER, fotos(MEER, 5), false);
    assert_eq!(t.hier(), (Phase::Zuschneiden, Some("IMG_0"), ZUSCHNITT));
    t.entscheiden(&[true]);
    assert_eq!(t.hier(), (Phase::Aussuchen, Some("IMG_4"), None));
    t.entscheiden(&[true]);
    assert_eq!(noch_zuzuschneiden(&t.z, t.a()), 1, "nur das neue");

    // Auch auf der Schlussseite kommt es von selbst
    t.los(Befehl::ZweiterDurchgang);
    t.entscheiden(&[true]);
    assert_eq!(t.hier(), (Phase::Zuschneiden, None, None));
    t.ordner(MEER, fotos(MEER, 6), false);
    assert_eq!(t.hier(), (Phase::Aussuchen, Some("IMG_5"), None));
    // Und nach „Ganz von vorn“
    t.entscheiden(&[false]);
    t.los(Befehl::AnsichtOeffnen(Ansicht::Ordner));
    t.los(Befehl::GanzVonVorn(MEER.into()));
    t.los(Befehl::Starten);
    assert_eq!(t.hier(), (Phase::Aussuchen, Some("IMG_0"), None));
}

#[test]
fn dauer_zaehlt_nur_die_arbeit() {
    let mut t = Test::nacheinander();
    let vorher = t.a().dauer_ms;
    t.nach(5_000, Befehl::Entscheiden(Entscheidung::Ja));
    // Eine lange Pause zählt höchstens eine Minute
    t.nach(3_600_000, Befehl::Entscheiden(Entscheidung::Ja));
    t.nach(5_000, Befehl::Entscheiden(Entscheidung::Ja));
    t.nach(5_000, Befehl::Entscheiden(Entscheidung::Ja));
    assert_eq!(t.a().dauer_ms - vorher, 75_000);
    // Auf der Schlussseite bleibt sie stehen
    t.nach(
        30_000,
        Befehl::Gemeldet(Meldung::BilderMitHinweis(BTreeMap::new())),
    );
    assert_eq!(t.a().dauer_ms - vorher, 75_000);
}

#[test]
fn naechster_ordner_ist_nicht_dabei_und_hat_offene_fotos() {
    let mut t = Test::neu(vec![]);
    t.los(Befehl::NeueAuswahl);
    let leer = "D:\\Fotos\\Leer";
    let kopie = "D:\\Fotos\\Kopie";
    for (pfad, fotos) in [
        (MEER, fotos(MEER, 2)),
        (leer, fotos(leer, 1)),
        // dieselben Dateien wie im ersten Ordner
        (kopie, fotos(MEER, 2)),
        (BERGE, fotos(BERGE, 3)),
    ] {
        t.ordner(pfad, fotos, true);
    }
    // „Leer“ wird erst entschieden und dann abgewählt
    t.los(Befehl::Starten);
    assert_eq!(naechster_ordner(&t.z, t.a()), None, "alle sind dabei");
    t.entscheiden(&[false; 3]);
    t.los(Befehl::AnsichtOeffnen(Ansicht::Ordner));
    for pfad in [leer, kopie, BERGE] {
        t.los(Befehl::OrdnerUmschalten(pfad.into()));
    }
    t.los(Befehl::Starten);
    assert_eq!(t.aktuell(), None);
    let naechster = |t: &Test| naechster_ordner(&t.z, t.a()).map(|(o, n)| (o.pfad.clone(), n));
    assert_eq!(naechster(&t), Some((BERGE.into(), 3)));

    // Nur was zur Auswahl passt, zählt
    t.los(Befehl::SammelnSetzen(Sammeln::Hochkant));
    assert_eq!(naechster(&t), None);
    t.los(Befehl::SammelnSetzen(Sammeln::Beides));

    // So geht es dort weiter, und was fertig ist, bleibt
    t.los(Befehl::OrdnerUmschalten(BERGE.into()));
    t.los(Befehl::Starten);
    assert_eq!(t.z.ordner_von(t.z.aktuell().unwrap()), Some(BERGE));
    assert_eq!(t.z.zahlen(t.a()).offen, 3);
    assert_eq!(naechster(&t), None);
}

/// Eine Auswahl für 1920 × 1080 und ein Foto, an dem nichts auszusetzen ist.
fn tadellos() -> (Auswahl, FotoInfo, Bearbeitung) {
    let mut a = Auswahl::neu(AuswahlId("a".into()), uhr());
    a.rahmen = Rahmen::neu("", 1920, 1080);
    (a, foto(MEER, 1), Bearbeitung::default())
}

#[test]
fn kontrolle_nennt_jeden_grund_und_sonst_nichts() {
    let (a, gut, b) = tadellos();
    assert_eq!(gruende(&a, &gut, &b, &[], false), []);

    let ohne_datum = FotoInfo {
        aufnahme_bekannt: false,
        ..gut.clone()
    };
    let verwackelt = FotoInfo {
        verwackelt: true,
        ..gut.clone()
    };
    let klein = FotoInfo {
        breite: 1430,
        hoehe: 953,
        ..gut.clone()
    };
    let gerade_gross_genug = FotoInfo {
        breite: 1440,
        hoehe: 960,
        ..gut.clone()
    };
    assert_eq!(gruende(&a, &ohne_datum, &b, &[], false), [Grund::KeinDatum]);
    assert_eq!(gruende(&a, &verwackelt, &b, &[], false), [Grund::Unscharf]);
    assert_eq!(gruende(&a, &klein, &b, &[], false), [Grund::ZuKlein]);
    assert_eq!(gruende(&a, &gerade_gross_genug, &b, &[], false), []);
    assert_eq!(gruende(&a, &gut, &b, &[], true), [Grund::TextZuLang]);
    // Wer weit hineinzoomt, behält zu wenige Punkte
    let nah = Bearbeitung {
        zoom: 2.2,
        ..b.clone()
    };
    assert_eq!(gruende(&a, &gut, &nah, &[], false), [Grund::ZuKlein]);

    // Alles zugleich, das Wichtigste zuerst
    let schlimm = FotoInfo {
        aufnahme_bekannt: false,
        verwackelt: true,
        ..klein
    };
    let gesicht = [0.4, 0.0, 0.1, 0.2];
    assert_eq!(
        gruende(&a, &schlimm, &b, &[gesicht], true),
        [
            Grund::GesichtAngeschnitten,
            Grund::Unscharf,
            Grund::ZuKlein,
            Grund::TextZuLang,
            Grund::KeinDatum
        ]
    );
    // Solange es nicht gelesen ist, steht nichts fest
    let ungelesen = FotoInfo {
        breite: 0,
        hoehe: 0,
        ..schlimm
    };
    assert_eq!(gruende(&a, &ungelesen, &b, &[gesicht], true), []);
}

#[test]
fn gesicht_zaehlt_nur_wenn_ein_teil_fehlt() {
    let (a, foto, mitte) = tadellos();
    let pruefen = |b: &Bearbeitung, gesicht: Gesicht| {
        let gruende = gruende(&a, &foto, b, &[gesicht], false);
        gruende == [Grund::GesichtAngeschnitten]
    };
    // 3:2 auf 16:9: Oben und unten fehlen je 7,8 %
    for (oben, fehlt) in [
        (0.3, false),
        (0.08, false),
        // Knapp daneben trifft auch die Suche
        (0.07, false),
        (0.02, true),
        // Ganz draußen ist niemand angeschnitten
        (-0.13, false),
    ] {
        let gesicht = [0.4, oben, 0.1, 0.2];
        assert_eq!(pruefen(&mitte, gesicht), fehlt, "ab {oben}");
    }
    let oben = [0.4, 0.02, 0.1, 0.2];
    // Wer den Ausschnitt hochschiebt oder „Ganz“ wählt, hat es behoben
    let hoch = Bearbeitung {
        mitte: [0.5, 0.0],
        ..mitte.clone()
    };
    let ganz = Bearbeitung {
        lage: Lage::Ganz,
        ..mitte.clone()
    };
    assert!(!pruefen(&hoch, oben) && !pruefen(&ganz, oben));
    // Auf den Kopf gedreht liegt es unten, der Ausschnitt bleibt oben
    let gedreht = Bearbeitung { drehung: 2, ..hoch };
    assert!(pruefen(&gedreht, oben));
    // Begradigt fehlen die Ecken
    let schief = Bearbeitung {
        begradigen: 20.0,
        ..ganz
    };
    assert!(pruefen(&schief, [0.0, 0.0, 0.3, 0.45]) && !pruefen(&schief, [0.45, 0.4, 0.1, 0.2]));
}

#[test]
fn kontrolle_zeigt_nur_bilder_mit_hinweis() {
    let mut t = Test::nacheinander();
    t.entscheiden(&[true, true, false, true]);
    let ids: Vec<_> = t.z.fotos(t.a()).iter().map(|f| f.id.clone()).collect();
    let hinweise = BTreeMap::from([
        (ids[1].clone(), vec![Grund::ZuKlein]),
        (ids[2].clone(), vec![Grund::KeinDatum]),
    ]);
    t.los(Befehl::Gemeldet(Meldung::BilderMitHinweis(hinweise)));
    t.los(Befehl::AnsichtOeffnen(Ansicht::Ansehen));
    t.los(Befehl::FilterSetzen(Filter::MitHinweis));
    assert_eq!(
        t.z.gezeigte(t.a()),
        [ids[1].clone()],
        "ein Nein gehört nie dazu"
    );
    let auftraege = t.los(Befehl::BildEntfernen(ids[1].clone()));
    assert!(auftraege.contains(&Auftrag::Hinweis(Hinweis::Entfernt(1))));
    assert!(t.z.gezeigte(t.a()).is_empty());
}

/// Mit der großen Ansicht (D39) und dem Zurücksetzen als Schritt: Im zweiten Durchgang führt Esc
/// aus dem Werkzeug zum großen Bild zurück, statt den Durchgang zu beenden.
#[test]
fn nachbearbeiten_im_zweiten_durchgang_und_alles_zurueck() {
    let mut t = Test::nacheinander();
    for _ in 0..4 {
        t.los(Befehl::Entscheiden(Entscheidung::Ja));
    }
    t.los(Befehl::ZweiterDurchgang);
    t.los(Befehl::ZoomMal(2.0));
    t.los(Befehl::Zuruecksetzen);
    for _ in 0..4 {
        t.los(Befehl::Entscheiden(Entscheidung::Ja));
    }
    t.los(Befehl::AnsichtOeffnen(Ansicht::Ansehen));
    let foto = t.z.gezeigte(t.z.aktiv().unwrap())[1].clone();
    for werkzeug in [Werkzeug::Zuschnitt, Werkzeug::Text] {
        t.los(Befehl::GrossZeigen(foto.clone()));
        t.los(Befehl::Nachbearbeiten(foto.clone(), werkzeug));
        assert_eq!(t.z.werkzeug, Some(werkzeug));
        t.los(Befehl::Schliessen);
        assert_eq!(t.z.ansicht, Ansicht::Ansehen);
        assert_eq!(t.z.ansehen.gross.as_ref(), Some(&foto));
        assert_eq!(t.z.aktiv().unwrap().phase, Phase::Zuschneiden);
    }

    t.los(Befehl::AnsichtOeffnen(Ansicht::Aussuchen));
    for _ in 0..4 {
        t.los(Befehl::Rueckgaengig);
        assert_eq!(t.z.werkzeug, ZUSCHNITT);
    }
    // Das Zurücksetzen gehört noch zum zweiten Durchgang, das Ja davor zum ersten
    t.los(Befehl::Rueckgaengig);
    let a = t.z.aktiv().unwrap();
    assert_eq!(t.z.bearbeitung(a, t.z.aktuell().unwrap()).zoom, 2.0);
    assert_eq!((a.phase, t.z.werkzeug), (Phase::Zuschneiden, ZUSCHNITT));
    t.los(Befehl::Rueckgaengig);
    let a = t.z.aktiv().unwrap();
    assert_eq!((a.phase, t.z.werkzeug), (Phase::Aussuchen, None));
    assert_eq!((t.z.zahlen(a).ja, a.verlauf.len()), (3, 3));
}

/// Das Gesicht und damit der vorgeschlagene Ausschnitt kommen erst, wenn der Ausschnitt schon von
/// Hand verschoben ist. Was jemand eingestellt hat, bleibt trotzdem stehen, vor und nach dem Ja.
#[test]
fn spaeter_vorschlag_nimmt_niemandem_den_eigenen_ausschnitt() {
    let handgriffe = [
        vec![Befehl::MitteSetzen([0.5, 1.0])],
        vec![Befehl::ZoomSetzen(1.4)],
        vec![Befehl::ZoomSetzen(1.4), Befehl::MitteSetzen([0.4, 0.9])],
    ];
    for handgriff in handgriffe {
        for vor_dem_ja in [true, false] {
            let mut t = Test::neu(vec![]);
            t.z.einstellungen.bedienung.schlauer_ausschnitt = true;
            t.los(Befehl::NeueAuswahl);
            t.ordner(MEER, fotos(MEER, 2), true);
            t.los(Befehl::Starten);
            t.los(Befehl::WerkzeugOeffnen(Werkzeug::Zuschnitt));
            for befehl in handgriff.clone() {
                t.los(befehl);
            }
            let id = t.z.aktuell().unwrap().clone();
            let von_hand = t.z.bearbeitung(t.a(), &id);
            if !vor_dem_ja {
                t.entscheiden(&[true]);
            }
            let mut info = t.z.foto(&id).unwrap().clone();
            info.vorschlag = Some(Vorschlag::neu(&t.a().rahmen, [0.5, 0.1]));
            t.los(Befehl::Gemeldet(Meldung::FotoAusgewertet(info)));
            assert_eq!(t.z.bearbeitung(t.a(), &id), von_hand, "{handgriff:?}");
            if vor_dem_ja {
                t.entscheiden(&[true]);
            }
            t.neu_starten();
            let stand = &t.z.auswahlen[0].fotos[&id];
            assert_eq!(stand.bearbeitung.as_ref(), Some(&von_hand));
        }
    }
}

/// Drei Fotos, alle behalten, in „Nacheinander“ auch alle zugeschnitten.
fn alles_fertig(ablauf: Ablauf) -> Test {
    let mut t = Test::neu(vec![]);
    t.los(Befehl::NeueAuswahl);
    t.ordner(MEER, fotos(MEER, 3), true);
    t.los(Befehl::AblaufSetzen(ablauf));
    t.los(Befehl::Starten);
    let durchgaenge = if ablauf == Ablauf::Nacheinander { 2 } else { 1 };
    for nr in 0..durchgaenge {
        if nr == 1 {
            t.los(Befehl::ZweiterDurchgang);
        }
        for _ in 0..3 {
            t.los(Befehl::Entscheiden(Entscheidung::Ja));
        }
    }
    assert_eq!(t.z.aktuell(), None);
    t
}

/// Beim Wechsel zum Aussuchen liegt nie ein Foto da, das im laufenden Durchgang schon fertig ist.
#[test]
fn zurueck_beim_aussuchen_liegt_ein_offenes_foto_oder_die_schlussseite() {
    let id = |nr| foto(MEER, nr).id;
    // Aus der Kontrolle heraus bearbeitet, auch aus der Übersicht und ohne Umweg über Esc
    for ablauf in [Ablauf::Zusammen, Ablauf::Nacheinander] {
        for gross in [true, false] {
            for ueber in [Ansicht::Ansehen, Ansicht::Ordner, Ansicht::Start] {
                let mut t = alles_fertig(ablauf);
                let auswahl = t.z.aktiv().unwrap().id.clone();
                t.los(Befehl::AnsichtOeffnen(Ansicht::Ansehen));
                if gross {
                    t.los(Befehl::GrossZeigen(id(0)));
                }
                t.los(Befehl::Nachbearbeiten(id(0), Werkzeug::Zuschnitt));
                assert_eq!(t.z.aktuell(), Some(&id(0)));
                t.los(Befehl::AnsichtOeffnen(ueber));
                t.los(if ueber == Ansicht::Start {
                    Befehl::Weitermachen(auswahl)
                } else {
                    Befehl::AnsichtOeffnen(Ansicht::Aussuchen)
                });
                assert_eq!(t.z.ansicht, Ansicht::Aussuchen);
                assert_eq!(t.z.aktuell(), None, "{ablauf:?}, {gross}, {ueber:?}");
            }
        }
    }

    // Im zweiten Durchgang zählt ein entferntes Bild nicht mehr, auch kein eigens angewähltes
    for angewaehlt in [false, true] {
        let mut t = Test::nacheinander();
        for _ in 0..4 {
            t.los(Befehl::Entscheiden(Entscheidung::Ja));
        }
        t.los(Befehl::ZweiterDurchgang);
        t.los(Befehl::Entscheiden(Entscheidung::Ja));
        if angewaehlt {
            t.los(Befehl::FotoZeigen(id(2)));
            t.los(Befehl::FotoZeigen(id(1)));
        }
        assert_eq!(t.z.aktuell(), Some(&id(1)));
        t.los(Befehl::AnsichtOeffnen(Ansicht::Ansehen));
        t.los(Befehl::BildEntfernen(id(1)));
        t.los(Befehl::AnsichtOeffnen(Ansicht::Aussuchen));
        assert_eq!(t.z.aktuell(), Some(&id(2)));
        assert_eq!(t.z.werkzeug, ZUSCHNITT);
    }

    // Mitten im zweiten Durchgang auf „In einem Durchgang“ umgestellt
    let mut t = Test::nacheinander();
    for _ in 0..4 {
        t.los(Befehl::Entscheiden(Entscheidung::Ja));
    }
    t.los(Befehl::ZweiterDurchgang);
    t.los(Befehl::FotoZeigen(id(2)));
    t.los(Befehl::AnsichtOeffnen(Ansicht::Ordner));
    t.los(Befehl::AblaufSetzen(Ablauf::Zusammen));
    t.los(Befehl::AnsichtOeffnen(Ansicht::Aussuchen));
    assert_eq!((t.z.aktuell(), t.z.werkzeug), (None, None));
}

/// Wer ein entschiedenes Foto zurückholt oder anwählt, findet es nach einem Umweg wieder.
#[test]
fn zurueckgeholtes_und_angewaehltes_bleibt_liegen() {
    let id = |nr| foto(MEER, nr).id;
    let umweg = |t: &mut Test| {
        let hier = t.z.aktuell().cloned();
        for ansicht in [Ansicht::Ansehen, Ansicht::Ordner] {
            t.los(Befehl::AnsichtOeffnen(ansicht));
            t.los(Befehl::AnsichtOeffnen(Ansicht::Aussuchen));
            assert_eq!(t.z.aktuell(), hier.as_ref());
        }
    };
    let mut t = Test::nacheinander();
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.los(Befehl::FotoZeigen(id(0)));
    umweg(&mut t);
    // Auch nach dem Nachbearbeiten eines anderen
    t.los(Befehl::AnsichtOeffnen(Ansicht::Ansehen));
    t.los(Befehl::GrossZeigen(id(1)));
    t.los(Befehl::Nachbearbeiten(id(1), Werkzeug::Text));
    t.los(Befehl::Schliessen);
    t.los(Befehl::AnsichtOeffnen(Ansicht::Aussuchen));
    assert_eq!(t.z.aktuell(), Some(&id(0)));

    // Aus Ja wird Nein, Rückgängig zeigt das Foto wieder mit seinem Ja
    t.los(Befehl::Entscheiden(Entscheidung::Nein));
    assert_eq!(t.z.aktuell(), Some(&id(2)));
    t.los(Befehl::Rueckgaengig);
    assert_eq!(t.z.aktuell(), Some(&id(0)));
    umweg(&mut t);
    // Entschieden geht es wie immer mit dem nächsten offenen weiter
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    assert_eq!(t.z.aktuell(), Some(&id(2)));
    umweg(&mut t);
}

/// Ein zweites Ja im ersten Durchgang nimmt nicht den fertigen Zuschnitt zurück.
#[test]
fn zweites_ja_macht_den_zuschnitt_nicht_wieder_offen() {
    let mut t = Test::nacheinander();
    for _ in 0..4 {
        t.los(Befehl::Entscheiden(Entscheidung::Ja));
    }
    t.los(Befehl::ZweiterDurchgang);
    for _ in 0..2 {
        t.los(Befehl::Entscheiden(Entscheidung::Ja));
    }
    t.los(Befehl::ZweiterDurchgangBeenden);
    let offen = |t: &Test| noch_zuzuschneiden(&t.z, t.z.aktiv().unwrap());
    let bild = foto(MEER, 0).id;
    assert_eq!(offen(&t), 2);
    t.los(Befehl::AnsichtOeffnen(Ansicht::Ansehen));
    t.los(Befehl::Nachbearbeiten(bild.clone(), Werkzeug::Zuschnitt));
    t.los(Befehl::ZoomMal(1.2));
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    assert_eq!(offen(&t), 2);
    // Ein Nein verwirft ihn, Rückgängig bringt ihn wieder
    t.los(Befehl::FotoZeigen(bild.clone()));
    t.los(Befehl::Entscheiden(Entscheidung::Nein));
    t.los(Befehl::FotoZeigen(bild));
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    assert_eq!(offen(&t), 3);
    t.los(Befehl::Rueckgaengig);
    t.los(Befehl::Rueckgaengig);
    assert_eq!(offen(&t), 2);
}
