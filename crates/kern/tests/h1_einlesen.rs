//! Befunde aus dem Probelauf H1: Einlesen verliert nichts, Auswahlen sind eindeutig, und was nicht
//! zum Filter passt, lässt sich nicht entscheiden.
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use chrono::{Duration, NaiveDate, NaiveDateTime};
use kern::anwenden;
use kern::auswahl::*;
use kern::befehl::{Auftrag, Befehl, Hinweis, Meldung};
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
        aehnlich: None,
        verwackelt: false,
        vorschlag: None,
    }
}

struct Test {
    z: Zustand,
}

impl Test {
    fn neu() -> Self {
        let jetzt = Zeit { ms: 0, uhr: uhr() };
        let mut t = Self {
            z: Zustand::neu(Default::default(), Vec::new(), jetzt),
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
    let auftraege = t.los(Befehl::OrdnerHinzufuegen((0..60).flat_map(namen).collect()));
    assert_eq!(leseauftraege(&auftraege), ["D:\\A\\0.jpg"]);
    // Noch mehr davon, solange der Ordner gelesen wird, und auch er selbst.
    let mehr = [namen(61).to_vec(), vec![PathBuf::from(ORDNER)]].concat();
    let auftraege = t.los(Befehl::OrdnerHinzufuegen(mehr));
    assert_eq!(leseauftraege(&auftraege), [""; 0]);
}

/// Ein Ordner darf heißen wie ein Foto. Dann zählt nur der Ordner darüber sicher für beide.
#[test]
fn der_ordner_selbst_geht_vor_seinen_fotos() {
    let mut t = Test::neu();
    let pfade = ["D:\\A\\1.jpg", "D:\\B", "D:\\A", "d:\\a\\2.jpg"];
    let auftraege = t.los(Befehl::OrdnerHinzufuegen(pfade.map(PathBuf::from).to_vec()));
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
