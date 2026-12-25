//! Ganze Wege über Befehle, ohne Fenster und ohne Dateien.
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use chrono::{Duration, NaiveDate, NaiveDateTime};
use kern::anwenden;
use kern::auswahl::*;
use kern::befehl::{Auftrag, Befehl, Hinweis, Meldung, Welche};
use kern::einstellungen::{Einstellungen, TextplatzFuer};
use kern::zustand::{Ansicht, Filter, FotoInfo, Vorschlag, Werkzeug, Zeit, Zustand, ist_offen};

fn uhr() -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 12, 22)
        .unwrap()
        .and_hms_opt(20, 0, 0)
        .unwrap()
}

/// Ohne Zielordner beginnt kein Aussuchen.
fn einstellungen() -> Einstellungen {
    Einstellungen {
        zielordner: "D:\\Bilderrahmen".into(),
        ..Einstellungen::default()
    }
}

struct Test {
    z: Zustand,
    ms: u64,
}

impl Test {
    fn neu() -> Self {
        let jetzt = Zeit { ms: 0, uhr: uhr() };
        Self {
            z: Zustand::neu(einstellungen(), Vec::new(), jetzt),
            ms: 0,
        }
    }

    /// Zwei Ordner: „Meer“ mit sechs Fotos (2 bis 4 ähnlich), „Berge“ mit vier (3 hochkant).
    fn gestartet() -> Self {
        let mut t = Self::neu();
        t.los(Befehl::NeueAuswahl);
        t.ordner("D:\\Fotos\\Meer", &fotos("D:\\Fotos\\Meer", 6));
        t.ordner("D:\\Fotos\\Berge", &fotos("D:\\Fotos\\Berge", 4));
        t.los(Befehl::Starten);
        t
    }

    fn los(&mut self, befehl: Befehl) -> Vec<Auftrag> {
        self.ms += 1000;
        let jetzt = Zeit {
            ms: self.ms,
            uhr: uhr() + Duration::milliseconds(self.ms as i64),
        };
        anwenden(&mut self.z, befehl, jetzt)
    }

    fn ordner(&mut self, pfad: &str, fotos: &[FotoInfo]) -> Vec<Auftrag> {
        let neu_fuer = self.z.aktiv().map(|a| a.id.clone());
        self.los(Befehl::Gemeldet(Meldung::OrdnerGelesen {
            ordner: pfad.into(),
            fotos: fotos.to_vec(),
            neu_fuer,
        }))
    }

    fn a(&self) -> &Auswahl {
        self.z.aktiv().unwrap()
    }

    fn ja(&mut self) -> Vec<Auftrag> {
        self.los(Befehl::Entscheiden(Entscheidung::Ja))
    }

    fn nein(&mut self) -> Vec<Auftrag> {
        self.los(Befehl::Entscheiden(Entscheidung::Nein))
    }

    fn alle(&self) -> Vec<FotoId> {
        self.z
            .fotos(self.a())
            .iter()
            .map(|f| f.id.clone())
            .collect()
    }

    fn bearbeitung(&self) -> Bearbeitung {
        self.z.bearbeitung(self.a(), self.z.aktuell().unwrap())
    }
}

fn fotos(ordner: &str, anzahl: u32) -> Vec<FotoInfo> {
    (0..anzahl)
        .map(|n| {
            let pfad = format!("{ordner}\\IMG_{n}.jpg");
            let (breite, hoehe) = if n == 3 && ordner.ends_with("Berge") {
                (2000, 3000)
            } else {
                (3000, 2000)
            };
            FotoInfo {
                id: FotoId::neu(&pfad, 1000 + u64::from(n), 0),
                pfad: PathBuf::from(&pfad),
                name: format!("IMG_{n}"),
                breite,
                hoehe,
                zeit: uhr() - Duration::days(400 - i64::from(n) * 30),
                aufnahme_bekannt: true,
                geaendert: 0,
                aehnlich: (ordner.ends_with("Meer") && (2..5).contains(&n)).then_some(1),
                verwackelt: false,
                vorschlag: None,
            }
        })
        .collect()
}

fn hinweise(auftraege: &[Auftrag]) -> Vec<&Hinweis> {
    auftraege
        .iter()
        .filter_map(|a| match a {
            Auftrag::Hinweis(h) => Some(h),
            _ => None,
        })
        .collect()
}

/// Kleiner Zufall mit fester Folge, damit ein Fehler wiederholbar ist.
struct Zufall(u64);

impl Zufall {
    fn bis(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }

    fn aus<T: Clone>(&mut self, liste: &[T]) -> T {
        liste[self.bis(liste.len())].clone()
    }
}

/// Der Stand ohne das, was Rückgängig nicht betrifft.
fn kern_des_stands(a: &Auswahl) -> Auswahl {
    let mut a = a.clone();
    a.geaendert = uhr();
    a.folge = 0;
    a.herkunft.clear();
    a.dauer_ms = 0;
    a.aktuell = None;
    // Ein Ja hält den Vorschlag fest, das bleibt auch nach dem Zurücknehmen so.
    for foto in a.fotos.values_mut() {
        foto.bearbeitung.take_if(|b| {
            let lage = b.lage;
            *b == Bearbeitung {
                lage,
                ..Bearbeitung::default()
            }
        });
    }
    a.fotos.retain(|_, f| *f != FotoStand::default());
    a
}

#[test]
fn tausend_zufaellige_befehle_lassen_sich_alle_zuruecknehmen() {
    for start in 1..=20 {
        let mut zufall = Zufall(start * 7919);
        let mut t = Test::gestartet();
        t.los(Befehl::ZielmengeAn(true));
        let anfang = kern_des_stands(t.a());
        let alle = t.alle();
        for _ in 0..1000 {
            let befehl = match zufall.bis(18) {
                0..5 => Befehl::Entscheiden(Entscheidung::Ja),
                5..8 => Befehl::Entscheiden(Entscheidung::Nein),
                8 | 9 => Befehl::Rueckgaengig,
                10 => Befehl::FotoZeigen(zufall.aus(&alle)),
                11 => Befehl::NeinsNochmal("D:\\Fotos\\Meer".into()),
                12 if zufall.bis(6) == 0 => Befehl::GanzVonVorn("D:\\Fotos\\Berge".into()),
                12 => Befehl::VergleichOeffnen,
                13 => match &t.z.vergleich {
                    Some(v) => Befehl::VergleichWaehlen(zufall.aus(&v.fotos)),
                    None => Befehl::AufAehnlicheUebertragen,
                },
                14 => Befehl::VergleichFertig,
                15 => Befehl::BildEntfernen(zufall.aus(&alle)),
                16 => Befehl::AnsichtOeffnen(zufall.aus(&[
                    Ansicht::Aussuchen,
                    Ansicht::Ansehen,
                    Ansicht::Ordner,
                ])),
                _ => zufall.aus(&[
                    Befehl::LichtAufOrdner,
                    Befehl::Schliessen,
                    Befehl::BilderEntfernen(Welche::Markierte),
                    Befehl::BilderEntfernen(Welche::Alle),
                    Befehl::ZuOrdnerSpringen("D:\\Fotos\\Berge".into()),
                ]),
            };
            t.los(befehl);
        }
        t.los(Befehl::AnsichtOeffnen(Ansicht::Ordner));
        t.los(Befehl::AnsichtOeffnen(Ansicht::Aussuchen));
        while !t.a().verlauf.is_empty() {
            let vorher = t.a().verlauf.len();
            t.los(Befehl::Rueckgaengig);
            assert_eq!(t.a().verlauf.len(), vorher - 1);
        }
        assert_eq!(kern_des_stands(t.a()), anfang, "Folge {start}");
    }
}

#[test]
fn anderes_foto_ansehen_laesst_das_aktuelle_vorn() {
    let mut t = Test::gestartet();
    let alle = t.alle();
    let zeigen = |ordner: &str, foto: &FotoId| Befehl::OrdnerFotoZeigen {
        ordner: ordner.into(),
        foto: foto.clone(),
    };
    let auftraege = t.los(zeigen("D:\\Fotos\\Berge", &alle[7]));
    let geladen = [alle[0].clone(), alle[7].clone()].map(Auftrag::Laden);
    assert_eq!(auftraege, geladen);
    assert_eq!(t.z.aktuell(), Some(&alle[0]));
    // Aus einem anderen Ordner als genannt kommt nichts
    assert!(t.los(zeigen("D:\\Fotos\\Berge", &alle[1])).is_empty());
}

#[test]
fn ordner_springen_sucht_im_zweiten_durchgang_was_noch_fehlt() {
    let mut t = Test::gestartet();
    t.los(Befehl::AblaufSetzen(Ablauf::Nacheinander));
    let alle = t.alle();
    t.nein();
    for _ in 1..alle.len() {
        t.ja();
    }
    t.los(Befehl::ZweiterDurchgang);
    assert_eq!(t.z.aktuell(), Some(&alle[1]));
    t.los(Befehl::ZuOrdnerSpringen("D:\\Fotos\\Berge".into()));
    assert_eq!(t.z.aktuell(), Some(&alle[6]));
    // Das Nein am Anfang des Ordners ist nicht mehr dran
    t.los(Befehl::ZuOrdnerSpringen("D:\\Fotos\\Meer".into()));
    assert_eq!(t.z.aktuell(), Some(&alle[1]));
}

#[test]
fn naechstes_foto_laeuft_vorwaerts_und_am_ende_von_vorn() {
    let mut t = Test::gestartet();
    let alle = t.alle();
    assert_eq!(t.z.aktuell(), Some(&alle[0]));
    t.los(Befehl::FotoZeigen(alle[8].clone()));
    t.ja();
    assert_eq!(t.z.aktuell(), Some(&alle[9]));
    t.nein();
    assert_eq!(t.z.aktuell(), Some(&alle[0]));
    for _ in 0..8 {
        t.ja();
    }
    assert_eq!(t.z.aktuell(), None);
    assert_eq!(t.z.zahlen(t.a()).offen, 0);
    // auch am Ende geht es zurück
    t.los(Befehl::Rueckgaengig);
    assert_eq!(t.z.aktuell(), Some(&alle[7]));
}

#[test]
fn entschiedenes_ansehen_aendert_nichts_bis_neu_entschieden_ist() {
    let mut t = Test::gestartet();
    let alle = t.alle();
    t.ja();
    t.nein();
    t.los(Befehl::FotoZeigen(alle[0].clone()));
    assert_eq!(t.a().entscheidung(&alle[0]), Some(Entscheidung::Ja));
    // weiter ohne Entscheidung: bleibt Ja
    t.los(Befehl::FotoZeigen(alle[4].clone()));
    assert_eq!(t.a().entscheidung(&alle[0]), Some(Entscheidung::Ja));

    t.los(Befehl::FotoZeigen(alle[0].clone()));
    t.nein();
    assert_eq!(t.a().entscheidung(&alle[0]), Some(Entscheidung::Nein));
    assert_eq!(t.z.aktuell(), Some(&alle[2]), "überspringt Entschiedenes");
    // Rückgängig nimmt zuerst die neue Entscheidung zurück
    t.los(Befehl::Rueckgaengig);
    assert_eq!(t.a().entscheidung(&alle[0]), Some(Entscheidung::Ja));
    assert_eq!(t.z.aktuell(), Some(&alle[0]));
    t.los(Befehl::Rueckgaengig);
    assert_eq!(t.a().entscheidung(&alle[1]), None);
}

#[test]
fn zielmenge_meldet_genau_einmal() {
    let mut t = Test::gestartet();
    t.los(Befehl::ZielmengeSetzen(3));
    t.los(Befehl::ZielmengeAn(true));
    let mut meldungen = Vec::new();
    for _ in 0..6 {
        let auftraege = t.ja();
        meldungen.push(hinweise(&auftraege).contains(&&Hinweis::ZielErreicht(3)));
    }
    assert_eq!(meldungen, [false, false, true, false, false, false]);
}

#[test]
fn zielmenge_meldet_auch_wenn_ein_vergleich_darueber_springt() {
    let mut t = Test::gestartet();
    t.los(Befehl::ZielmengeAn(true));
    t.los(Befehl::ZielmengeSetzen(3));
    t.ja();
    t.ja();
    t.los(Befehl::VergleichOeffnen);
    let v = t.z.vergleich.clone().unwrap();
    assert_eq!(v.fotos.len(), 3);
    // ohne Wahl ist „Fertig“ gesperrt
    assert!(t.los(Befehl::VergleichFertig).is_empty());
    assert!(t.z.vergleich.is_some());
    t.los(Befehl::VergleichWaehlen(v.fotos[0].clone()));
    t.los(Befehl::VergleichWaehlen(v.fotos[2].clone()));
    let auftraege = t.los(Befehl::VergleichFertig);
    assert!(hinweise(&auftraege).contains(&&Hinweis::ZielErreicht(3)));
    assert_eq!(t.z.zahlen(t.a()).ja, 4);
    assert_eq!(t.z.zahlen(t.a()).nein, 1);
    // ein Schritt nimmt alle drei zurück und zeigt das erste
    t.los(Befehl::Rueckgaengig);
    assert_eq!(t.z.zahlen(t.a()).ja, 2);
    assert_eq!(t.z.aktuell(), Some(&v.fotos[0]));
}

#[test]
fn stand_uebersteht_speichern_und_laden() {
    let mut t = Test::gestartet();
    t.ja();
    t.los(Befehl::BegradigenSetzen(-12.34));
    t.los(Befehl::ZoomSetzen(2.7));
    t.los(Befehl::MitteSetzen([0.1, f32::NAN]));
    t.los(Befehl::NotizSetzen(
        "Mit Oma, ganz „früh“ 🌅\nzweite Zeile".into(),
    ));
    t.nein();
    t.los(Befehl::AufAehnlicheUebertragen);
    t.los(Befehl::GanzVonVorn("D:\\Fotos\\Meer".into()));
    t.ja();
    let text = serde_json::to_string(t.a()).unwrap();
    let zurueck: Auswahl = serde_json::from_str(&text).unwrap();
    assert_eq!(&zurueck, t.a());

    let text = serde_json::to_string(&t.z.einstellungen).unwrap();
    let zurueck: Einstellungen = serde_json::from_str(&text).unwrap();
    assert_eq!(zurueck, t.z.einstellungen);
}

#[test]
fn unbekannte_felder_bleiben_auf_allen_ebenen_erhalten() {
    let mut t = Test::gestartet();
    t.ja();
    t.los(Befehl::LageSetzen(Lage::Ganz));
    let mut wert = serde_json::to_value(t.a()).unwrap();
    let foto = t.z.aktuell().unwrap().als_text().to_owned();
    wert["neu"] = 1.into();
    wert["ordner"][0]["neu"] = "zwei".into();
    wert["text"]["neu"] = true.into();
    wert["text"]["stil"]["neu"] = 4.into();
    wert["ablage"]["neu"] = 5.into();
    wert["rahmen"]["neu"] = "acht".into();
    wert["fotos"][&foto]["neu"] = 6.into();
    wert["fotos"][&foto]["bearbeitung"]["neu"] = serde_json::json!({ "tief": [7] });
    let geladen: Auswahl = serde_json::from_value(wert.clone()).unwrap();
    assert_eq!(serde_json::to_value(&geladen).unwrap(), wert);
}

#[test]
fn alte_dateien_mit_wenigen_feldern_lassen_sich_laden() {
    let a: Auswahl = serde_json::from_str(
        r#"{"version":1,"id":"x","name":"Alt","geaendert":"2026-01-02T03:04:05","ordner":[],
            "zeitraum":{"art":"Alle","jahr":2025,"monat":7,"von":null,"bis":null}}"#,
    )
    .unwrap();
    assert_eq!(a.ablage.qualitaet, 92);
    let e: Einstellungen = serde_json::from_str("{}").unwrap();
    assert_eq!(e, Einstellungen::default());
}

#[test]
fn neuer_laufwerksbuchstabe_aendert_die_kennung_nicht() {
    let id = FotoId::neu("D:\\Fotos\\Meer\\IMG_1.JPG", 5, 6);
    assert_eq!(id, FotoId::neu("e:/fotos/meer/img_1.jpg", 5, 6));
    assert_ne!(id, FotoId::neu("D:\\Fotos\\Meer\\IMG_1.JPG", 5, 7));
    assert_ne!(id, FotoId::neu("D:\\Fotos\\Meer\\IMG_1.JPG", 4, 6));
}

#[test]
fn zweiter_durchgang_geht_nur_durch_die_ja_fotos() {
    let mut t = Test::gestartet();
    t.los(Befehl::AblaufSetzen(Ablauf::Nacheinander));
    for n in 0..10 {
        if n % 3 == 0 {
            t.ja()
        } else {
            t.nein()
        };
    }
    let alle = t.alle();
    let vorher = kern_des_stands(t.a());
    t.los(Befehl::ZweiterDurchgang);
    assert_eq!(t.z.werkzeug, Some(Werkzeug::Zuschnitt));
    assert_eq!(t.z.aktuell(), Some(&alle[0]));
    assert_eq!(t.z.zahlen(t.a()).offen, 4);
    t.ja();
    assert_eq!(t.z.aktuell(), Some(&alle[3]));
    assert_eq!(t.z.werkzeug, Some(Werkzeug::Zuschnitt));
    t.nein();
    assert_eq!(t.a().entscheidung(&alle[3]), Some(Entscheidung::Nein));
    // zurück: wieder dabei, noch nicht zugeschnitten
    t.los(Befehl::Rueckgaengig);
    assert_eq!(t.z.aktuell(), Some(&alle[3]));
    assert!(ist_offen(t.a(), &alle[3]));
    t.los(Befehl::Rueckgaengig);
    t.los(Befehl::Schliessen);
    assert_eq!(t.a().phase, Phase::Aussuchen);
    assert_eq!(kern_des_stands(t.a()), vorher);
}

#[test]
fn rueckgaengig_vor_dem_zweiten_durchgang_fuehrt_in_den_ersten() {
    let mut t = Test::gestartet();
    for _ in 0..10 {
        t.ja();
    }
    t.los(Befehl::ZweiterDurchgang);
    t.los(Befehl::Rueckgaengig);
    assert_eq!(t.a().phase, Phase::Aussuchen);
    assert_eq!(t.z.zahlen(t.a()).offen, 1);
}

#[test]
fn esc_schliesst_immer_nur_das_oberste() {
    use kern::zustand::Bereich;
    let mut t = Test::gestartet();
    t.los(Befehl::Vollansicht(true));
    t.los(Befehl::HorizontZeichnen(true));
    t.los(Befehl::EinstellungenOeffnen(Bereich::Tasten));
    let lage = |t: &Test| {
        (
            t.z.einstellungen_offen.is_some(),
            t.z.horizont,
            t.z.werkzeug.is_some(),
            t.z.vollansicht,
        )
    };
    let mut gesehen = vec![lage(&t)];
    for _ in 0..5 {
        t.los(Befehl::Schliessen);
        gesehen.push(lage(&t));
    }
    assert_eq!(
        gesehen,
        [
            (true, true, true, true),
            (false, true, true, true),
            (false, false, true, true),
            (false, false, false, true),
            (false, false, false, false),
            (false, false, false, false),
        ]
    );
}

#[test]
fn erster_klick_zeigt_das_textfeld_der_zweite_schaltet_aus() {
    let mut t = Test::gestartet();
    let tippen = |t: &mut Test, teil| {
        t.los(Befehl::TextTeilTippen(teil));
        let x = &t.a().text;
        (x.an, x.datum, x.ort, x.notiz)
    };
    t.los(Befehl::WerkzeugOeffnen(Werkzeug::Text));
    assert!(!t.a().text.an, "Öffnen allein ändert nichts (S40)");
    assert_eq!(tippen(&mut t, TextTeil::Datum), (true, true, false, false));
    assert_eq!(tippen(&mut t, TextTeil::Ort), (true, true, true, false));
    assert_eq!(tippen(&mut t, TextTeil::Datum), (true, true, true, false));
    assert_eq!(tippen(&mut t, TextTeil::Datum), (true, false, true, false));
    t.los(Befehl::WerkzeugSchliessen);
    // ohne offene Leiste schaltet die Taste sofort
    assert_eq!(tippen(&mut t, TextTeil::Ort), (false, false, false, false));
}

#[test]
fn textplatz_gilt_fuer_alle_oder_nur_dieses() {
    let mut t = Test::gestartet();
    t.los(Befehl::TextplatzSetzen([1.0, 0.0]));
    assert_eq!(t.a().text.platz, [1.0, 0.0]);
    let mut e = t.z.einstellungen.clone();
    e.bedienung.textplatz_fuer = TextplatzFuer::NurDieses;
    t.los(Befehl::EinstellungenSetzen(Box::new(e.clone())));
    t.los(Befehl::TextplatzSetzen([0.5, 0.5]));
    assert_eq!(t.a().text.platz, [1.0, 0.0]);
    assert_eq!(t.bearbeitung().textplatz, Some([0.5, 0.5]));
    e.bedienung.textplatz_fuer = TextplatzFuer::AlleFotos;
    t.los(Befehl::EinstellungenSetzen(Box::new(e)));
    t.los(Befehl::TextplatzSetzen([0.0, 0.0]));
    assert_eq!(t.bearbeitung().textplatz, None);
}

#[test]
fn bearbeiten_haelt_die_grenzen_ein() {
    let mut t = Test::gestartet();
    t.los(Befehl::Drehen(-1));
    assert_eq!(t.bearbeitung().drehung, 3);
    t.los(Befehl::Drehen(2));
    assert_eq!(t.bearbeitung().drehung, 1);
    t.los(Befehl::ZoomSetzen(99.0));
    t.los(Befehl::ZoomMal(f32::NAN));
    assert_eq!(t.bearbeitung().zoom, 8.0);
    t.los(Befehl::BegradigenSetzen(-90.0));
    assert_eq!(t.bearbeitung().begradigen, -45.0);
    t.los(Befehl::GanzUmschalten);
    assert_eq!(t.bearbeitung().zoom, 1.0);
    t.los(Befehl::ZoomSetzen(3.0));
    assert_eq!(t.bearbeitung().zoom, 1.0, "Ganz hat keinen Zoom");
    let falsch = t.los(Befehl::FormSetzen(Some([11.0, 1.0])));
    assert_eq!(hinweise(&falsch), [&Hinweis::FormUngueltig]);
    t.los(Befehl::FormSetzen(Some([10.0, 1.0])));
    assert_eq!(t.bearbeitung().lage, Lage::Quer);
    t.los(Befehl::Zuruecksetzen);
    assert_eq!(t.bearbeitung(), Bearbeitung::default());
}

#[test]
fn zuruecksetzen_in_anpassen_laesst_den_zuschnitt() {
    let mut t = Test::gestartet();
    t.los(Befehl::ZoomSetzen(2.0));
    t.los(Befehl::LichtSetzen(Licht {
        hell: 127,
        waerme: -80,
        ..Licht::default()
    }));
    assert_eq!(
        (t.bearbeitung().licht.hell, t.bearbeitung().licht.waerme),
        (50, -50)
    );
    t.los(Befehl::WerkzeugUmschalten(Werkzeug::Anpassen));
    t.los(Befehl::Zuruecksetzen);
    assert_eq!(t.bearbeitung().licht, Licht::default());
    assert_eq!(t.bearbeitung().zoom, 2.0);
}

#[test]
fn ansehen_filtert_markiert_und_entfernt_in_einem_schritt() {
    let mut t = Test::gestartet();
    for _ in 0..10 {
        t.ja();
    }
    let alle = t.alle();
    t.los(Befehl::AnsichtOeffnen(Ansicht::Ansehen));
    t.los(Befehl::FilterSetzen(Filter::Hochkant));
    assert_eq!(t.z.gezeigte(t.a()), [alle[9].clone()]);
    t.los(Befehl::FilterSetzen(Filter::Alle));
    t.los(Befehl::Markieren(alle[2].clone()));
    t.los(Befehl::MarkierenBis(alle[5].clone()));
    assert_eq!(t.z.ansehen.markiert.len(), 4);
    let auftraege = t.los(Befehl::BilderEntfernen(Welche::Markierte));
    assert_eq!(hinweise(&auftraege), [&Hinweis::Entfernt(4)]);
    assert_eq!(t.z.zahlen(t.a()).ja, 6);
    let auftraege = t.los(Befehl::Rueckgaengig);
    assert_eq!(hinweise(&auftraege), [&Hinweis::WiederDa(4)]);
    assert_eq!(t.z.zahlen(t.a()).ja, 10);
    // mehr gibt es hier nicht zurückzunehmen, die Entscheidungen bleiben
    let auftraege = t.los(Befehl::Rueckgaengig);
    assert_eq!(hinweise(&auftraege), [&Hinweis::NichtsRueckgaengig]);
    assert_eq!(t.z.zahlen(t.a()).ja, 10);
}

#[test]
fn ordner_ohne_fotos_und_doppelte_werden_abgelehnt() {
    let mut t = Test::neu();
    t.los(Befehl::NeueAuswahl);
    let auftraege = t.ordner("C:\\Leer", &[]);
    assert_eq!(
        hinweise(&auftraege),
        [&Hinweis::OrdnerOhneFotos("Leer".into())]
    );
    assert_eq!(hinweise(&t.los(Befehl::Starten)), [&Hinweis::KeineFotos]);
    t.ordner("D:\\Meer", &fotos("D:\\Meer", 3));
    let auftraege = t.ordner("D:\\Meer", &fotos("D:\\Meer", 3));
    assert_eq!(
        hinweise(&auftraege),
        [&Hinweis::OrdnerSchonDa("Meer".into())]
    );
    assert_eq!(t.a().ordner.len(), 1);
}

#[test]
fn pausieren_und_an_derselben_stelle_weitermachen() {
    let mut t = Test::gestartet();
    t.ja();
    t.ja();
    let (id, foto) = (t.a().id.clone(), t.z.aktuell().cloned());
    let auftraege = t.los(Befehl::Startseite);
    assert!(auftraege.contains(&Auftrag::StandSichern(id.clone())));
    assert_eq!(t.z.ansicht, Ansicht::Start);
    // wie nach einem Neustart: nur der gespeicherte Stand ist da
    let gespeichert = serde_json::to_string(&t.z.auswahlen).unwrap();
    let mut neu = Test::neu();
    neu.z.auswahlen = serde_json::from_str(&gespeichert).unwrap();
    let auftraege = neu.los(Befehl::Weitermachen(id));
    let lesen = |a: &&Auftrag| matches!(a, Auftrag::OrdnerLesen { neu_fuer: None, .. });
    assert_eq!(auftraege.iter().filter(lesen).count(), 2);
    for (pfad, anzahl) in [("D:\\Fotos\\Berge", 4), ("D:\\Fotos\\Meer", 6)] {
        neu.los(Befehl::Gemeldet(Meldung::OrdnerGelesen {
            ordner: pfad.into(),
            fotos: fotos(pfad, anzahl),
            neu_fuer: None,
        }));
    }
    assert_eq!(neu.z.aktuell(), foto.as_ref());
    // Rückgängig geht auch nach dem Neustart (S17)
    neu.los(Befehl::Rueckgaengig);
    neu.los(Befehl::Rueckgaengig);
    assert_eq!(neu.z.zahlen(neu.a()).ja, 0);
}

#[test]
fn neue_auswahl_beginnt_wie_zuletzt() {
    let mut t = Test::gestartet();
    t.los(Befehl::RahmenSetzen(Rahmen::neu("Flur", 1024, 768)));
    t.los(Befehl::Startseite);
    t.los(Befehl::NeueAuswahl);
    assert_eq!(t.a().rahmen.name, "Flur");
    assert!(t.a().ordner.is_empty());
    assert_eq!(
        t.z.auswahlen.len(),
        1,
        "ein Entwurf wird noch nicht gemerkt"
    );
    t.los(Befehl::Startseite);
    t.z.einstellungen.wie_zuletzt = false;
    t.los(Befehl::NeueAuswahl);
    assert_eq!(t.a().rahmen, Rahmen::default());
}

#[test]
fn rahmen_gehen_von_100_bis_20_000_pixel() {
    let mut t = Test::gestartet();
    for (eingabe, erwartet) in [
        ((100, 20_000), (100, 20_000)),
        ((20_000, 100), (20_000, 100)),
        ((99, 20_001), (100, 20_000)),
        ((20_001, 99), (20_000, 100)),
        ((0, u32::MAX), (100, 20_000)),
    ] {
        let rahmen = Rahmen::neu("Test", eingabe.0, eingabe.1);
        let erwartet = Rahmen::neu("Test", erwartet.0, erwartet.1);
        t.los(Befehl::RahmenSetzen(rahmen.clone()));
        assert_eq!(t.a().rahmen, erwartet, "{eingabe:?} gesetzt");
        t.los(Befehl::RahmenMerken(rahmen));
        assert_eq!(t.a().rahmen, erwartet, "{eingabe:?} gemerkt");
        assert_eq!(t.z.einstellungen.rahmen, [erwartet], "{eingabe:?} gemerkt");
    }
}

#[test]
fn im_ziel_geloeschte_bilder_gelten_als_nein() {
    let mut t = Test::gestartet();
    let foto = t.z.aktuell().unwrap().clone();
    t.ja();
    let auswahl = t.a().id.clone();
    t.los(Befehl::Gemeldet(Meldung::Abgelegt {
        auswahl: auswahl.clone(),
        foto: foto.clone(),
        datei: Some("Quer/a.jpg".into()),
    }));
    let geloescht = Befehl::Gemeldet(Meldung::ImZielGeloescht {
        auswahl,
        fotos: vec![foto.clone()],
    });
    t.los(geloescht.clone());
    assert_eq!(t.a().entscheidung(&foto), Some(Entscheidung::Nein));
    // dieselbe Meldung ein zweites Mal ändert eine neue Entscheidung nicht
    t.los(Befehl::FotoZeigen(foto.clone()));
    t.ja();
    t.los(geloescht);
    assert_eq!(t.a().entscheidung(&foto), Some(Entscheidung::Ja));
}

#[test]
fn nummern_werden_erst_beim_verlassen_neu_gezaehlt() {
    let mut t = Test::gestartet();
    let nummeriert = |auftraege: Vec<Auftrag>| {
        auftraege
            .iter()
            .any(|a| matches!(a, Auftrag::Nummerieren(_)))
    };
    let mut ablage = t.a().ablage.clone();
    ablage.name.teile = vec![Baustein::Nummer];
    t.los(Befehl::AblageSetzen(ablage));
    let ja = t.los(Befehl::Entscheiden(Entscheidung::Ja));
    assert!(!nummeriert(ja));
    let start = t.los(Befehl::Startseite);
    assert!(nummeriert(start));
}

#[test]
fn zeitraum_und_lage_filtern_die_fotos() {
    let mut t = Test::gestartet();
    t.los(Befehl::SammelnSetzen(Sammeln::Hochkant));
    assert_eq!(t.alle().len(), 1);
    t.los(Befehl::SammelnSetzen(Sammeln::Beides));
    let mut zeitraum = t.a().zeitraum;
    zeitraum.art = ZeitraumArt::Eigener;
    // vertauscht eingegeben
    zeitraum.von = NaiveDate::from_ymd_opt(2026, 1, 31);
    zeitraum.bis = NaiveDate::from_ymd_opt(2026, 1, 1);
    t.los(Befehl::ZeitraumSetzen(zeitraum));
    let im_januar = t.z.fotos(t.a()).len();
    assert!(im_januar > 0 && im_januar < 10);
}

#[test]
fn was_nur_aussen_geht_wird_weitergereicht() {
    let mut t = Test::gestartet();
    for befehl in [
        Befehl::VorgaengerUebernehmen,
        Befehl::StilAusgeben(0),
        Befehl::StilEinlesen,
        Befehl::VerknuepfungAnlegen,
        Befehl::UpdateSuchen,
        Befehl::UpdateLaden,
        Befehl::ProblemMelden,
        Befehl::ProtokollOeffnen,
        Befehl::AnCollageGeben,
    ] {
        let auftraege = t.los(befehl.clone());
        assert_eq!(auftraege, [Auftrag::Aussen(Box::new(befehl))]);
    }
}

#[test]
fn fuenftausend_fotos_bleiben_schnell() {
    let mut t = Test::neu();
    t.los(Befehl::NeueAuswahl);
    t.ordner("D:\\Viele", &fotos("D:\\Viele", 5000));
    t.los(Befehl::Starten);
    let beginn = std::time::Instant::now();
    for _ in 0..100 {
        t.ja();
    }
    // reichlich bemessen, damit der Test auf langsamen Rechnern nicht wackelt
    let je_foto = beginn.elapsed() / 100;
    println!("je Entscheidung {je_foto:?}");
    assert!(je_foto.as_millis() < 100);
}

/// Ein geladenes Foto hat seinen Vorschlag schon. Ohne schlauen Ausschnitt gilt gleich die Mitte.
#[test]
fn ja_haelt_fest_was_zu_sehen_war() {
    for schlau in [true, false] {
        let mut t = Test::gestartet();
        t.z.einstellungen.bedienung.schlauer_ausschnitt = schlau;
        let foto = t.a().aktuell.clone().unwrap();
        let mut info = t.z.foto(&foto).unwrap().clone();
        if schlau {
            info.vorschlag = Some(Vorschlag::neu(&t.a().rahmen, [0.3, 0.4]));
            t.los(Befehl::Gemeldet(Meldung::FotoAusgewertet(info.clone())));
        }
        t.ja();
        let vorher = t.z.bearbeitung(t.a(), &foto);
        assert_eq!(vorher.mitte, if schlau { [0.3, 0.4] } else { [0.5; 2] });
        info.vorschlag = Some(Vorschlag::neu(&t.a().rahmen, [0.1, 0.9]));
        t.los(Befehl::Gemeldet(Meldung::FotoAusgewertet(info)));
        assert_eq!(t.z.bearbeitung(t.a(), &foto), vorher);
    }
}

/// Sonst entsteht das fertige Bild zweimal, und das erste landet im Papierkorb des Zielordners.
#[test]
fn ja_vor_den_massen_haelt_den_vorschlag_fuer_seinen_rahmen_fest() {
    let mut t = Test::gestartet();
    let klein = Rahmen::neu("8 Zoll", 800, 600);
    let gross = t.a().rahmen.clone();
    t.los(Befehl::RahmenSetzen(klein.clone()));
    let foto = t.a().aktuell.clone().unwrap();
    let mut info = t.z.foto(&foto).unwrap().clone();
    let (breite, hoehe) = (info.breite, info.hoehe);
    (info.breite, info.hoehe) = (0, 0);
    t.los(Befehl::Gemeldet(Meldung::FotoAusgewertet(info.clone())));
    t.ja();
    // Dieselben Fotos in einer zweiten Auswahl mit 16:9, auch dort ein frühes Ja
    let mut zweite = t.a().clone();
    zweite.id = AuswahlId("zweite".into());
    zweite.rahmen = gross.clone();
    t.z.auswahlen.push(zweite);
    let stand = |t: &Test, nr: usize| t.z.auswahlen[nr].fotos[&foto].clone();
    let mitte = |t: &Test, nr| stand(t, nr).bearbeitung.map(|b| b.mitte);

    // Nur die Maße reichen nicht, der Vorschlag kommt noch.
    (info.breite, info.hoehe) = (breite, hoehe);
    t.los(Befehl::Gemeldet(Meldung::FotoAusgewertet(info.clone())));
    assert_eq!((mitte(&t, 0), mitte(&t, 1)), (None, None));
    let mut vorschlag = Vorschlag::neu(&gross, [0.5, 0.4]);
    info.vorschlag = Some(vorschlag.clone());
    t.los(Befehl::Gemeldet(Meldung::FotoAusgewertet(info.clone())));
    assert_eq!((mitte(&t, 0), mitte(&t, 1)), (None, Some([0.5, 0.4])));
    assert_eq!(stand(&t, 0).entscheidung, Some(Entscheidung::Ja));
    vorschlag.dazu(Vorschlag::neu(&klein, [0.5, 0.6]));
    info.vorschlag = Some(vorschlag);
    t.los(Befehl::Gemeldet(Meldung::FotoAusgewertet(info.clone())));
    let fest = (Some([0.5, 0.6]), Some([0.5, 0.4]));
    assert_eq!((mitte(&t, 0), mitte(&t, 1)), fest);
    info.vorschlag = Some(Vorschlag::neu(&klein, [0.1, 0.9]));
    t.los(Befehl::Gemeldet(Meldung::FotoAusgewertet(info)));
    assert_eq!((mitte(&t, 0), mitte(&t, 1)), fest);
}

#[test]
fn fertiges_bild_bleibt_nach_ganz_von_vorn_bis_neu_entschieden_ist() {
    let mut t = Test::gestartet();
    let foto = t.a().aktuell.clone().unwrap();
    t.ja();
    let id = t.a().id.clone();
    t.los(Befehl::Gemeldet(Meldung::Abgelegt {
        auswahl: id,
        foto: foto.clone(),
        datei: Some("Quer/a.jpg".into()),
    }));
    let bleibt = |t: &Test| t.a().fotos.get(&foto).is_some_and(|f| f.bleibt);
    let ordner = t.z.ordner_von(&foto).unwrap().to_owned();
    t.los(Befehl::GanzVonVorn(ordner));
    assert_eq!(t.a().entscheidung(&foto), None);
    assert!(bleibt(&t));
    t.los(Befehl::FotoZeigen(foto.clone()));
    t.nein();
    assert!(!bleibt(&t));
    t.los(Befehl::Rueckgaengig);
    assert!(bleibt(&t));
    // nur zurückgenommen heißt dagegen: das Bild kommt weg
    t.los(Befehl::Rueckgaengig);
    assert!(!bleibt(&t));
    assert_eq!(t.a().entscheidung(&foto), Some(Entscheidung::Ja));

    // ein neuer Zielordner beginnt leer
    t.los(Befehl::ZielordnerSetzen("D:\\Neu".into()));
    assert_eq!(t.a().fotos[&foto].datei, None);
}
