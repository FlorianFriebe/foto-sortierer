//! Befunde aus dem Probelauf H1: Einlesen verliert nichts, Auswahlen sind eindeutig, und was nicht
//! zum Filter passt, lässt sich nicht entscheiden.
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use chrono::{Duration, NaiveDate, NaiveDateTime};
use kern::anwenden;
use kern::auswahl::*;
use kern::befehl::{Auftrag, Befehl, Hinweis, Meldung};
use kern::einstellungen::Einstellungen;
use kern::zustand::{Ansicht, FotoInfo, Zeit, Zustand};

const ORDNER: &str = "D:\\A";

/// Die Uhr steht. So fällt auf, was sich nur auf sie verlässt.
fn uhr() -> NaiveDateTime {
    let tag = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
    tag.and_hms_opt(20, 0, 0).unwrap()
}

/// Ein gefundenes Foto, über das noch nichts ermittelt ist. `groesse` steht in der Kennung.
fn gefunden(nr: i64, groesse: u64) -> FotoInfo {
    let pfad = format!("{ORDNER}\\{nr}.jpg");
    FotoInfo {
        id: FotoId::neu(&pfad, groesse, nr),
        pfad: PathBuf::from(&pfad),
        name: nr.to_string(),
        breite: 0,
        hoehe: 0,
        zeit: uhr() + Duration::minutes(nr),
        aufnahme_bekannt: false,
        geaendert: 0,
        aehnlich: None,
        verwackelt: false,
        vorschlag: None,
    }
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
}

impl Test {
    fn neu() -> Self {
        let jetzt = Zeit { ms: 0, uhr: uhr() };
        let mut t = Self {
            z: Zustand::neu(einstellungen(), Vec::new(), jetzt),
        };
        t.los(Befehl::NeueAuswahl);
        t
    }

    /// Beim Aussuchen, bevor die Maße da sind.
    fn gestartet(sammeln: Sammeln, anzahl: i64) -> Self {
        let mut t = Self::neu();
        t.los(Befehl::SammelnSetzen(sammeln));
        let id = t.id();
        t.gelesen((0..anzahl).map(|nr| gefunden(nr, 1)).collect(), Some(&id));
        t.los(Befehl::Starten);
        assert_eq!(t.z.ansicht, Ansicht::Aussuchen);
        t
    }

    fn los(&mut self, befehl: Befehl) -> Vec<Auftrag> {
        let jetzt = Zeit { ms: 0, uhr: uhr() };
        anwenden(&mut self.z, befehl, jetzt)
    }

    fn gelesen(&mut self, fotos: Vec<FotoInfo>, fuer: Option<&AuswahlId>) -> Vec<Auftrag> {
        self.los(Befehl::Gemeldet(Meldung::OrdnerGelesen {
            ordner: ORDNER.into(),
            fotos,
            neu_fuer: fuer.cloned(),
        }))
    }

    fn masse(&mut self, nr: i64, breite: u32, hoehe: u32) {
        let info = FotoInfo {
            breite,
            hoehe,
            ..gefunden(nr, 1)
        };
        self.los(Befehl::Gemeldet(Meldung::FotoAusgewertet(info)));
    }

    /// Zieht das hinein und sieht nach wie der Arbeiter: `ordner` sind Ordner, alles andere Dateien.
    fn ziehen(&mut self, pfade: Vec<PathBuf>, ordner: &[&str]) -> Vec<Auftrag> {
        let mut rest = Vec::new();
        for auftrag in self.los(Befehl::OrdnerHinzufuegen(pfade)) {
            match auftrag {
                Auftrag::OrdnerKlaeren(pfade) => rest.extend(self.geklaert(pfade, ordner)),
                auftrag => rest.push(auftrag),
            }
        }
        rest
    }

    fn geklaert(&mut self, pfade: Vec<PathBuf>, ordner: &[&str]) -> Vec<Auftrag> {
        let klaeren = |pfad: PathBuf| {
            let text = pfad.to_str().unwrap();
            let gemeint = if ordner.contains(&text) {
                text
            } else {
                text.rsplit_once('\\').unwrap().0
            };
            (pfad.clone(), PathBuf::from(gemeint))
        };
        let pfade = pfade.into_iter().map(klaeren).collect();
        self.los(Befehl::Gemeldet(Meldung::OrdnerGeklaert(pfade)))
    }

    fn a(&self) -> &Auswahl {
        self.z.aktiv().unwrap()
    }

    fn id(&self) -> AuswahlId {
        self.a().id.clone()
    }

    fn aktuell(&self) -> Option<String> {
        let info = self.z.foto(self.z.aktuell()?);
        info.map(|f| f.name.clone())
    }

    fn entschieden(&self) -> usize {
        let staende = self.a().fotos.values();
        staende.filter(|f| f.entscheidung.is_some()).count()
    }
}

fn hinweise(auftraege: &[Auftrag]) -> usize {
    let hinweis = |a: &&Auftrag| matches!(a, Auftrag::Hinweis(_));
    auftraege.iter().filter(hinweis).count()
}

fn leseauftraege(auftraege: &[Auftrag]) -> Vec<&str> {
    let pfade = auftraege.iter().filter_map(|a| match a {
        Auftrag::OrdnerLesen { pfad, .. } => pfad.to_str(),
        _ => None,
    });
    pfade.collect()
}

// ---- Befund 5: eindeutige Auswahlen ----

#[test]
fn entfernte_auswahl_kommt_neben_einer_neuen_aus_derselben_sekunde_zurueck() {
    let mut t = Test::neu();
    let a = t.id();
    t.gelesen(vec![gefunden(0, 1)], Some(&a));
    t.los(Befehl::Startseite);
    t.los(Befehl::AuswahlEntfernen(a.clone()));

    t.los(Befehl::NeueAuswahl);
    let b = t.id();
    t.gelesen(vec![gefunden(0, 1)], Some(&b));
    t.los(Befehl::Starten);
    t.los(Befehl::Startseite);
    t.los(Befehl::Rueckgaengig);

    let ids: Vec<_> = t.z.auswahlen.iter().map(|x| &x.id).collect();
    assert_eq!(ids.len(), 2);
    assert!(ids.contains(&&a) && ids.contains(&&b) && a != b);
}

#[test]
fn spaetes_ergebnis_eines_verworfenen_entwurfs_landet_in_keinem_anderen() {
    let mut t = Test::neu();
    let verworfen = t.id();
    t.los(Befehl::Startseite);
    assert!(t.z.auswahlen.is_empty());

    t.los(Befehl::NeueAuswahl);
    let auftraege = t.gelesen(vec![gefunden(0, 1)], Some(&verworfen));
    assert!(t.a().ordner.is_empty());
    assert_eq!(hinweise(&auftraege), 0);
}

/// Nach einem Neustart kennt das Programm entfernte Auswahlen nicht mehr. Im Papierkorb und im
/// Zielordner steht ihre Kennung noch.
#[test]
fn nach_einem_neustart_kommt_keine_kennung_wieder() {
    let (vorher, nachher) = (Test::neu().id(), Test::neu().id());
    assert_ne!(vorher, nachher);
    // Sie ist zugleich ein Dateiname, und ein Punkt darin stünde für eine Nebenfassung.
    let erlaubt = |c: char| c.is_ascii_alphanumeric() || c == '-';
    assert!(vorher.0.chars().all(erlaubt), "{}", vorher.0);
}

/// Danach ordnet das Laden, was zuletzt gleichzeitig geändert wurde.
#[test]
fn kennungen_derselben_sekunde_ordnen_sich_nach_dem_anlegen() {
    let mut t = Test::neu();
    let mut ids = vec![t.id()];
    for ms in [3, 40, 500, 6000, 70_000] {
        anwenden(&mut t.z, Befehl::NeueAuswahl, Zeit { ms, uhr: uhr() });
        ids.push(t.id());
    }
    assert!(ids.is_sorted());
}

// ---- Befund 6: Lage noch unbekannt ----

#[test]
fn mit_den_massen_wird_das_offene_foto_neu_geprueft() {
    let mut t = Test::gestartet(Sammeln::Quer, 2);
    assert_eq!(t.aktuell().as_deref(), Some("0"));
    t.masse(0, 120, 250);
    assert_eq!(t.aktuell().as_deref(), Some("1"));
    t.masse(1, 120, 250);
    assert_eq!(t.z.zahlen(t.a()).gesamt, 0);
    assert_eq!(t.aktuell(), None);
    for entscheidung in [Entscheidung::Ja, Entscheidung::Nein] {
        t.los(Befehl::Entscheiden(entscheidung));
    }
    assert_eq!(t.entschieden(), 0);
}

#[test]
fn unbekannte_lage_zaehlt_weder_als_quer_noch_als_hochkant() {
    for (sammeln, breite, hoehe) in [(Sammeln::Quer, 3, 2), (Sammeln::Hochkant, 2, 3)] {
        let mut t = Test::gestartet(sammeln, 1);
        assert_eq!(t.z.zahlen(t.a()).gesamt, 1, "{sammeln:?}");
        // Ein Ja für ein Foto, das vielleicht gar nicht dazugehört, gibt es nicht.
        let auftraege = t.los(Befehl::Entscheiden(Entscheidung::Ja));
        assert_eq!((t.entschieden(), hinweise(&auftraege)), (0, 1));
        t.masse(0, breite, hoehe);
        t.los(Befehl::Entscheiden(Entscheidung::Ja));
        assert_eq!(t.entschieden(), 1, "{sammeln:?}");
    }
}

/// Ein beschädigtes Foto bekommt nie Maße. Es darf niemanden aufhalten.
#[test]
fn an_einem_foto_ohne_masse_kommt_man_mit_nein_vorbei() {
    let mut t = Test::gestartet(Sammeln::Quer, 2);
    t.los(Befehl::Entscheiden(Entscheidung::Nein));
    assert_eq!((t.entschieden(), t.aktuell().as_deref()), (1, Some("1")));
}

#[test]
fn ohne_filter_geht_ein_ja_auch_vor_den_massen() {
    let mut t = Test::gestartet(Sammeln::Beides, 1);
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    assert_eq!(t.entschieden(), 1);
}

#[test]
fn geaenderter_filter_gilt_auch_fuer_das_offene_foto() {
    let mut t = Test::gestartet(Sammeln::Beides, 2);
    t.masse(0, 2, 3);
    t.masse(1, 3, 2);
    t.los(Befehl::AnsichtOeffnen(Ansicht::Ordner));
    t.los(Befehl::SammelnSetzen(Sammeln::Quer));
    t.los(Befehl::AnsichtOeffnen(Ansicht::Aussuchen));
    assert_eq!(t.aktuell().as_deref(), Some("1"));
}

/// Rückgängig holt eine Entscheidung zurück, die vor dem Filter fiel. Ihr Foto gehört nicht mehr
/// dazu und lässt sich nicht neu entscheiden.
#[test]
fn rueckgaengig_oeffnet_kein_foto_ausserhalb_des_filters() {
    let mut t = Test::gestartet(Sammeln::Beides, 2);
    t.masse(0, 2, 3);
    t.masse(1, 3, 2);
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.los(Befehl::AnsichtOeffnen(Ansicht::Ordner));
    t.los(Befehl::SammelnSetzen(Sammeln::Quer));
    t.los(Befehl::AnsichtOeffnen(Ansicht::Aussuchen));
    t.los(Befehl::Rueckgaengig);
    assert_eq!((t.entschieden(), t.aktuell().as_deref()), (0, Some("1")));
}

/// Das Foto ist aus einem Unterordner bekannt, der gewählte Ordner darüber noch nicht gelesen.
#[test]
fn ein_foto_aus_einem_noch_fehlenden_ordner_bleibt_offen() {
    let mut t = Test::gestartet(Sammeln::Beides, 2);
    t.los(Befehl::AnsichtOeffnen(Ansicht::Ordner));
    let fotos = t.z.bestand.remove(ORDNER).unwrap();
    t.z.bestand.insert("D:\\A\\".into(), fotos);
    t.los(Befehl::AnsichtOeffnen(Ansicht::Aussuchen));
    assert_eq!(t.aktuell().as_deref(), Some("0"));
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    assert_eq!(t.entschieden(), 1);
}

// ---- Befund 7: erneutes Einlesen ----

#[test]
fn erneutes_einlesen_behaelt_bekanntes_je_foto() {
    let mut t = Test::neu();
    let id = t.id();
    t.gelesen((0..3).map(|nr| gefunden(nr, 1)).collect(), Some(&id));
    for nr in 0..3 {
        t.masse(nr, 300, 200);
    }
    // Foto 1 ist inzwischen geändert, Foto 2 gelöscht und Foto 3 neu.
    let fotos = vec![gefunden(0, 1), gefunden(1, 2), gefunden(3, 1)];
    let auftraege = t.gelesen(fotos, Some(&id));
    let breiten: Vec<_> = t.z.bestand[ORDNER].iter().map(|f| f.breite).collect();
    assert_eq!(breiten, [300, 0, 0]);
    assert!(auftraege.contains(&Auftrag::Auswerten(ORDNER.into())));
    assert_eq!(t.a().ordner.len(), 1);
}

#[test]
fn ein_inzwischen_leerer_ordner_zeigt_keine_alten_fotos() {
    let mut t = Test::neu();
    let id = t.id();
    t.gelesen(vec![gefunden(0, 1)], Some(&id));
    let auftraege = t.gelesen(Vec::new(), Some(&id));
    let leer = Auftrag::Hinweis(Hinweis::OrdnerOhneFotos("A".into()));
    assert!(auftraege.contains(&leer));
    assert!(t.z.fotos(t.a()).is_empty());
}

// ---- Befund 8: ein Leseauftrag je Ordner ----

#[test]
fn gezogene_fotos_aller_formate_lesen_ihren_ordner_einmal() {
    let endungen = [
        "jpg", "jpeg", "jpe", "jfif", "png", "webp", "bmp", "tif", "tiff", "gif", "heic", "heif",
        "avif", "AVIF",
    ];
    let namen = |nr: usize| endungen.map(|e| PathBuf::from(format!("{ORDNER}\\{nr}.{e}")));
    let mut t = Test::neu();
    let auftraege = t.ziehen((0..60).flat_map(namen).collect(), &[]);
    assert_eq!(leseauftraege(&auftraege), [ORDNER]);
    // Noch mehr davon, solange der Ordner gelesen wird, und auch er selbst.
    let mehr = [namen(61).to_vec(), vec![PathBuf::from(ORDNER)]].concat();
    let auftraege = t.ziehen(mehr, &[ORDNER]);
    assert_eq!(leseauftraege(&auftraege), [""; 0]);
}

#[test]
fn der_ordner_selbst_geht_vor_seinen_fotos() {
    let mut t = Test::neu();
    let pfade = ["D:\\A\\1.jpg", "D:\\B", "D:\\A", "d:\\a\\2.jpg"];
    let auftraege = t.ziehen(pfade.map(PathBuf::from).to_vec(), &["D:\\A", "D:\\B"]);
    assert_eq!(leseauftraege(&auftraege), ["D:\\A", "D:\\B"]);
}

// ---- Unbekannte Felder ----

#[test]
fn unbekannte_felder_im_rahmen_bleiben() {
    let mut wert = serde_json::to_value(Test::neu().a()).unwrap();
    wert["spaeter"] = 1.into();
    wert["rahmen"]["profil"] = "warm".into();
    wert.as_object_mut().unwrap().remove("ziel_zuletzt");
    let geladen: Auswahl = serde_json::from_value(wert).unwrap();
    let wert = serde_json::to_value(&geladen).unwrap();
    assert_eq!(
        (&wert["spaeter"], &wert["rahmen"]["profil"]),
        (&1.into(), &"warm".into())
    );
}

// ---- Nachprüfung: Ordner oder Datei ----

/// Ein Ordner darf heißen wie ein Foto. Wer gleich wieder geht, findet trotzdem ihn in der Liste.
#[test]
fn ein_ordner_mit_fotoendung_bleibt_er_selbst() {
    let ordner = "D:\\Fotos\\X.gif";
    for vorher in [true, false] {
        let mut t = Test::neu();
        let pfade = vec![PathBuf::from(ordner)];
        t.los(Befehl::OrdnerHinzufuegen(pfade.clone()));
        if vorher {
            t.geklaert(pfade.clone(), &[ordner]);
        }
        t.los(Befehl::Startseite);
        if !vorher {
            let auftraege = t.geklaert(pfade, &[ordner]);
            assert_eq!(leseauftraege(&auftraege), [ordner]);
        }
        assert_eq!(t.z.auswahlen[0].ordner[0].pfad, ordner);
    }
}

#[test]
fn zwei_ordner_mit_fotoendung_kommen_beide_an() {
    let ordner = ["D:\\A.gif", "D:\\B.gif"];
    let mut t = Test::neu();
    let auftraege = t.ziehen(ordner.map(PathBuf::from).to_vec(), &ordner);
    assert_eq!(leseauftraege(&auftraege), ordner);
}

/// Wer vor dem Klären geht, hat danach einen Eintrag je Ordner, an der Stelle der Wahl.
#[test]
fn gezogene_fotos_werden_nachtraeglich_zu_einem_eintrag() {
    let mut t = Test::neu();
    let pfade = ["D:\\A\\1.jpg", "D:\\B", "D:\\A\\2.jpg", "D:\\A"];
    let pfade = pfade.map(PathBuf::from).to_vec();
    t.los(Befehl::OrdnerHinzufuegen(pfade.clone()));
    let id = t.id();
    t.los(Befehl::Startseite);
    let auftraege = t.geklaert(pfade, &["D:\\A", "D:\\B"]);
    assert_eq!(leseauftraege(&auftraege), ["D:\\A", "D:\\B"]);
    assert!(auftraege.contains(&Auftrag::StandSichern(id.clone())));
    let liste = |t: &Test| -> Vec<_> {
        let ordner = t.z.auswahlen[0].ordner.iter();
        ordner.map(|o| o.pfad.clone()).collect()
    };
    assert_eq!(liste(&t), ["D:\\A", "D:\\B"]);
    let auftraege = t.gelesen(vec![gefunden(0, 1)], Some(&id));
    assert_eq!(hinweise(&auftraege), 0);
    assert_eq!(liste(&t), ["D:\\A", "D:\\B"]);
}

/// Der Ordner ist schon in der Liste. Solange er gelesen wird, löst jedes weitere Foto daraus
/// nichts mehr aus, und es gibt eine Antwort.
#[test]
fn ein_bekannter_ordner_wird_je_auswahl_nur_einmal_neu_gelesen() {
    let mut t = Test::neu();
    let id = t.id();
    t.gelesen(vec![gefunden(0, 1)], Some(&id));
    let mut auftraege = Vec::new();
    for nr in 0..60 {
        let pfad = PathBuf::from(format!("d:\\a\\{nr}.avif"));
        auftraege.extend(t.ziehen(vec![pfad], &[]));
    }
    assert_eq!(leseauftraege(&auftraege), [ORDNER]);
    let auftraege = t.gelesen(vec![gefunden(0, 1)], Some(&id));
    assert_eq!(hinweise(&auftraege), 1);
    assert_eq!(t.a().ordner.len(), 1);
    // Danach gilt eine neue Wahl wieder.
    let auftraege = t.ziehen(vec![PathBuf::from(ORDNER)], &[ORDNER]);
    assert_eq!(leseauftraege(&auftraege), [ORDNER]);
}

// ---- Nachprüfung: Gehört ein Foto dazu? ----

fn jahr(jahr: i32) -> Befehl {
    let mut zeitraum = Zeitraum::neu(uhr().date());
    zeitraum.art = ZeitraumArt::Jahr;
    zeitraum.jahr = jahr;
    Befehl::ZeitraumSetzen(zeitraum)
}

/// Der Unterordner ist gelesen, der Ordner darüber noch nicht. Was schon feststeht, zählt trotzdem.
#[test]
fn ein_fehlender_ordner_laesst_kein_ja_fuer_ein_falsches_foto_zu() {
    for falsche_lage in [true, false] {
        let mut t = Test::gestartet(Sammeln::Beides, 1);
        let foto = t.z.aktuell().cloned();
        t.los(Befehl::AnsichtOeffnen(Ansicht::Ordner));
        if falsche_lage {
            t.los(Befehl::SammelnSetzen(Sammeln::Quer));
        } else {
            t.los(jahr(2025));
        }
        t.los(Befehl::Startseite);
        // wie nach einem Neustart, dazu der Ordner darüber
        let mut a = t.z.auswahlen[0].clone();
        a.ordner.push(OrdnerWahl::neu("D:\\"));
        a.aktuell.clone_from(&foto);
        a.dauer_ms = 1;
        let id = a.id.clone();
        t.z = Zustand::neu(Default::default(), vec![a], t.z.jetzt);
        t.los(Befehl::Weitermachen(id));
        t.gelesen(vec![gefunden(0, 1)], None);
        assert_eq!(t.z.aktuell(), foto.as_ref(), "noch steht nichts fest");
        t.masse(0, 120, 250);
        assert_eq!(t.z.zahlen(t.a()).gesamt, 0);
        for _ in 0..2 {
            t.los(Befehl::Entscheiden(Entscheidung::Ja));
        }
        assert_eq!((t.entschieden(), t.z.aktuell()), (0, None));
    }
}

fn aehnliche(nr: i64, breite: u32, hoehe: u32) -> Befehl {
    let info = FotoInfo {
        breite,
        hoehe,
        aehnlich: Some(1),
        aufnahme_bekannt: true,
        ..gefunden(nr, 1)
    };
    Befehl::Gemeldet(Meldung::FotoAusgewertet(info))
}

#[test]
fn der_vergleich_sagt_nicht_ja_bevor_die_lage_feststeht() {
    for hochkant in [true, false] {
        let mut t = Test::gestartet(Sammeln::Quer, 3);
        t.los(aehnliche(0, 3, 2));
        t.los(aehnliche(1, 0, 0));
        t.los(Befehl::VergleichOeffnen);
        t.los(Befehl::VergleichWaehlen(gefunden(1, 1).id));
        let auftraege = t.los(Befehl::VergleichFertig);
        assert_eq!((t.entschieden(), hinweise(&auftraege)), (0, 1));
        assert!(t.z.vergleich.is_some(), "die Gruppe bleibt offen");

        t.los(if hochkant {
            aehnliche(1, 120, 250)
        } else {
            aehnliche(1, 250, 120)
        });
        t.los(Befehl::VergleichFertig);
        assert!(t.z.vergleich.is_none());
        let ja = t.a().entscheidung(&gefunden(1, 1).id);
        assert_eq!(ja, (!hochkant).then_some(Entscheidung::Ja));
        assert_eq!(t.entschieden(), if hochkant { 0 } else { 2 });
    }
}

/// Die Dateizeit ist nur eine Schätzung. Zeigt sich erst danach, dass ein Foto dazugehört, geht es
/// mit ihm weiter.
#[test]
fn kommt_ein_offenes_foto_erst_spaeter_dazu_wird_es_aktiv() {
    let mut t = Test::neu();
    t.los(Befehl::SammelnSetzen(Sammeln::Quer));
    t.los(jahr(2026));
    let id = t.id();
    let mut b = gefunden(1, 1);
    b.zeit -= Duration::days(365);
    t.gelesen(vec![gefunden(0, 1), b.clone()], Some(&id));
    t.los(Befehl::Starten);
    assert_eq!(t.aktuell().as_deref(), Some("0"));
    t.masse(0, 120, 250);
    assert_eq!(t.aktuell(), None);

    (b.breite, b.hoehe, b.aufnahme_bekannt) = (250, 120, true);
    b.zeit += Duration::days(365);
    let auftraege = t.los(Befehl::Gemeldet(Meldung::FotosAusgewertet(vec![b.clone()])));
    assert!(auftraege.contains(&Auftrag::Laden(b.id)));
    assert_eq!(t.z.zahlen(t.a()).offen, 1);
    assert_eq!(t.aktuell().as_deref(), Some("1"));
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    assert_eq!(t.entschieden(), 1);
}

/// Auch die Aufnahmezeit kann ein Foto noch ausschließen.
#[test]
fn mit_zeitraum_gibt_es_kein_ja_vor_der_aufnahmezeit() {
    let mut t = Test::neu();
    t.los(jahr(2026));
    let id = t.id();
    t.gelesen(vec![gefunden(0, 1), gefunden(1, 1)], Some(&id));
    t.los(Befehl::Starten);
    let auftraege = t.los(Befehl::Entscheiden(Entscheidung::Ja));
    assert_eq!((t.entschieden(), hinweise(&auftraege)), (0, 1));
    let mut info = gefunden(0, 1);
    (info.aufnahme_bekannt, info.zeit) = (true, info.zeit - Duration::days(365));
    t.los(Befehl::Gemeldet(Meldung::FotoAusgewertet(info)));
    assert_eq!(t.aktuell().as_deref(), Some("1"));
    t.los(Befehl::Entscheiden(Entscheidung::Nein));
    assert_eq!(t.entschieden(), 1);
}

/// Das offene Foto ist beim erneuten Lesen verschwunden, zurück geht es über den Reiter.
#[test]
fn ein_verschwundenes_foto_bleibt_nicht_aktiv() {
    for beim_aussuchen in [false, true] {
        let mut t = Test::gestartet(Sammeln::Beides, 2);
        let id = t.id();
        if !beim_aussuchen {
            t.los(Befehl::AnsichtOeffnen(Ansicht::Ordner));
        }
        t.gelesen(vec![gefunden(0, 2), gefunden(1, 1)], Some(&id));
        t.los(Befehl::AnsichtOeffnen(Ansicht::Aussuchen));
        assert_eq!(t.z.aktuell(), Some(&gefunden(0, 2).id));
        t.los(Befehl::Entscheiden(Entscheidung::Ja));
        t.los(Befehl::Entscheiden(Entscheidung::Nein));
        assert_eq!((t.entschieden(), t.z.aktuell()), (2, None));
    }
}

// ---- Nachprüfung: geändert in derselben Sekunde ----

/// Die Kennung ist dieselbe, ihre Entscheidung bleibt. Maße und Aufnahmezeit gelten nicht mehr, in
/// keinem Ordner, über den das Foto bekannt ist.
#[test]
fn gleich_grosse_aenderung_behaelt_die_entscheidung_aber_nicht_die_masse() {
    let mut t = Test::gestartet(Sammeln::Beides, 2);
    let id = t.id();
    t.masse(0, 252, 120);
    t.masse(1, 252, 120);
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    let darueber = t.z.bestand[ORDNER].clone();
    t.z.bestand.insert("D:\\".into(), darueber);

    let mut geaendert = gefunden(0, 1);
    geaendert.geaendert = 800;
    t.gelesen(vec![geaendert, gefunden(1, 1)], Some(&id));
    for fotos in t.z.bestand.values() {
        let breiten: Vec<_> = fotos.iter().map(|f| f.breite).collect();
        assert_eq!(breiten, [0, 252]);
    }
    assert_eq!(t.entschieden(), 1);
}
