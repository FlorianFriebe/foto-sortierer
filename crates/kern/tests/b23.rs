//! Ablage (B23): Zielordner, Störungen im Zielordner und Vorschau.
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use chrono::{Duration, NaiveDate, NaiveDateTime};
use kern::anwenden;
use kern::auswahl::*;
use kern::befehl::{Auftrag, Befehl, Hinweis, Meldung};
use kern::vorschau::vorschau;
use kern::zustand::{Ansicht, FotoInfo, Zeit, Zustand};

const MEER: &str = "D:\\Fotos\\Meer";
const ZIEL: &str = "D:\\Bilderrahmen";

fn uhr() -> NaiveDateTime {
    let tag = NaiveDate::from_ymd_opt(2026, 12, 22).unwrap();
    tag.and_hms_opt(20, 0, 0).unwrap()
}

/// Ein Foto dieses Tages im Juli 2025.
fn foto(ordner: &str, name: &str, tag: i64, hochkant: bool) -> FotoInfo {
    let pfad = format!("{ordner}\\{name}.jpg");
    let (breite, hoehe) = if hochkant { (2000, 3000) } else { (3000, 2000) };
    let erster = NaiveDate::from_ymd_opt(2025, 7, 1).unwrap();
    FotoInfo {
        geaendert: 0,
        id: FotoId::neu(&pfad, 1, 1),
        pfad: PathBuf::from(pfad),
        name: name.into(),
        breite,
        hoehe,
        zeit: erster.and_hms_opt(9, 0, 0).unwrap() + Duration::days(tag - 1),
        aufnahme_bekannt: true,
        aehnlich: None,
        verwackelt: false,
        vorschlag: None,
    }
}

struct Test {
    z: Zustand,
}

impl Test {
    /// Ein Entwurf mit diesen Fotos, noch ohne Zielordner.
    fn neu(fotos: Vec<FotoInfo>) -> Self {
        let jetzt = Zeit { ms: 0, uhr: uhr() };
        let z = Zustand::neu(Default::default(), Vec::new(), jetzt);
        let mut t = Self { z };
        t.los(Befehl::NeueAuswahl);
        t.gelesen(MEER, fotos);
        t
    }

    fn los(&mut self, befehl: Befehl) -> Vec<Auftrag> {
        let ms = self.z.jetzt.ms + 1000;
        let uhr = uhr() + Duration::milliseconds(ms as i64);
        anwenden(&mut self.z, befehl, Zeit { ms, uhr })
    }

    fn gelesen(&mut self, ordner: &str, fotos: Vec<FotoInfo>) {
        let neu_fuer = self.z.aktiv().map(|a| a.id.clone());
        self.los(Befehl::Gemeldet(Meldung::OrdnerGelesen {
            ordner: ordner.into(),
            fotos,
            neu_fuer,
        }));
    }

    fn ziel(&mut self) -> Vec<Auftrag> {
        self.los(Befehl::ZielordnerSetzen(ZIEL.into()))
    }

    fn a(&self) -> &Auswahl {
        self.z.aktiv().unwrap()
    }

    fn ablage(&mut self, aendern: impl FnOnce(&mut AblageEinst)) {
        let mut ablage = self.a().ablage.clone();
        aendern(&mut ablage);
        self.los(Befehl::AblageSetzen(ablage));
    }

    fn name(&mut self, teile: &[Baustein]) {
        self.ablage(|a| a.name.teile = teile.to_vec());
    }
}

fn drei() -> Vec<FotoInfo> {
    vec![
        foto(MEER, "IMG_1", 1, false),
        foto(MEER, "IMG_2", 2, true),
        foto(MEER, "IMG_3", 3, false),
    ]
}

fn fehlt() -> Auftrag {
    Auftrag::Hinweis(Hinweis::ZielordnerFehlt)
}

#[test]
fn ohne_zielordner_beginnt_kein_aussuchen() {
    let mut t = Test::neu(drei());
    for befehl in [Befehl::Starten, Befehl::NurDiesenStarten(MEER.into())] {
        assert!(t.los(befehl).contains(&fehlt()));
        assert_eq!(t.z.ansicht, Ansicht::Ordner);
        assert!(t.z.entwurf.is_some(), "die Auswahl bleibt im Aufbau");
    }

    // Auch auf keinem anderen Weg, etwa nach einer Pause auf der Startseite
    let id = t.a().id.clone();
    t.los(Befehl::Startseite);
    assert!(t.los(Befehl::Weitermachen(id.clone())).contains(&fehlt()));
    assert_eq!(t.z.ansicht, Ansicht::Ordner);
    let auftraege = t.los(Befehl::AnsichtOeffnen(Ansicht::Aussuchen));
    assert!(auftraege.contains(&fehlt()));
    assert_eq!(t.z.ansicht, Ansicht::Ordner);
    assert_eq!(t.a().dauer_ms, 0);

    t.ziel();
    assert!(!t.los(Befehl::Starten).contains(&fehlt()));
    assert_eq!(t.z.ansicht, Ansicht::Aussuchen);
    t.los(Befehl::Startseite);
    t.los(Befehl::Weitermachen(id));
    assert_eq!(t.z.ansicht, Ansicht::Aussuchen);
}

#[test]
fn neuer_zielordner_wird_schon_vor_dem_ersten_bild_geprueft() {
    let mut t = Test::neu(drei());
    let auswahl = t.a().id.clone();
    let pruefen = Auftrag::ZielPruefen {
        auswahl: auswahl.clone(),
        ort: ZIEL.into(),
    };
    assert_eq!(t.ziel(), std::slice::from_ref(&pruefen));
    t.los(Befehl::Gemeldet(Meldung::ZielGestoert {
        auswahl,
        ort: ZIEL.into(),
        grund: Some("gesperrt".into()),
    }));
    assert_eq!(t.z.ziel_stoerung().unwrap().1, "gesperrt");
    assert!(t.los(Befehl::NochEinmalAblegen).contains(&pruefen));
    assert!(t.z.ziel_stoerung().is_none());

    // Läuft die Auswahl, sagt es der Abgleich.
    t.los(Befehl::Starten);
    let auftraege = t.los(Befehl::ZielordnerSetzen("E:\\Rahmen".into()));
    assert!(auftraege.contains(&Auftrag::Abgleichen(t.a().id.clone())));
    assert!(
        !auftraege
            .iter()
            .any(|a| matches!(a, Auftrag::ZielPruefen { .. }))
    );
}

#[test]
fn stoerung_bleibt_bis_es_wieder_geht() {
    let mut t = Test::neu(drei());
    t.ziel();
    t.los(Befehl::Starten);
    let id = t.a().id.clone();
    let melden = |grund: Option<&str>| {
        Befehl::Gemeldet(Meldung::ZielGestoert {
            auswahl: id.clone(),
            ort: ZIEL.into(),
            grund: grund.map(Into::into),
        })
    };
    t.los(melden(Some("voll")));
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    assert_eq!(t.z.ziel_stoerung().unwrap().1, "voll");
    t.los(Befehl::Startseite);
    assert_eq!(t.z.ziel_stoerung().unwrap().0.id, id);

    let auftraege = t.los(Befehl::NochEinmalAblegen);
    assert_eq!(auftraege, [Auftrag::NochEinmalAblegen]);
    assert!(t.z.ziel_stoerung().is_none());
    t.los(melden(Some("voll")));
    t.los(melden(None));
    assert!(t.z.ziel_stoerung().is_none());

    // Ein anderer Zielordner beginnt ohne die alte Meldung.
    t.los(melden(Some("voll")));
    t.los(Befehl::Weitermachen(id.clone()));
    t.los(Befehl::ZielordnerSetzen("E:\\Rahmen".into()));
    assert!(t.z.ziel_stoerung().is_none());
    t.los(melden(Some("voll")));
    assert!(t.z.ziel_stoerung().is_none(), "das galt dem alten");
}

#[test]
fn zielordner_unter_den_fotoordnern_wird_erkannt() {
    let mut t = Test::neu(drei());
    assert!(!t.a().ziel_ist_quelle());
    for (ort, gleich) in [
        ("D:\\Fotos\\Meer", true),
        ("d:/fotos/meer/", true),
        ("D:\\Fotos", false),
        ("E:\\Fotos\\Meer", false),
        ("D:\\Fotos\\Meer 2", false),
    ] {
        t.los(Befehl::ZielordnerSetzen(ort.into()));
        assert_eq!(t.a().ziel_ist_quelle(), gleich, "{ort}");
    }
}

#[test]
fn vorschau_zeigt_zwei_quer_und_eins_hochkant() {
    let mut fotos = drei();
    fotos.push(foto(MEER, "IMG_4", 4, false));
    let mut t = Test::neu(fotos);
    let v = vorschau(&t.z, t.a());
    assert_eq!(v.beispiel, "2025-07-01_IMG_1.jpg");
    assert_eq!(v.quer, ["2025-07-01_IMG_1.jpg", "2025-07-03_IMG_3.jpg"]);
    assert_eq!(v.hochkant, ["2025-07-02_IMG_2.jpg"]);

    // Nummern zählen alle Fotos nach der Zeit, über beide Ordner
    t.name(&[Baustein::Nummer]);
    t.ablage(|a| (a.name.start, a.name.stellen) = (10, 3));
    let v = vorschau(&t.z, t.a());
    assert_eq!(v.zusammen, ["010.jpg", "011.jpg", "012.jpg"]);

    // Sobald etwas behalten ist, zählt nur das Behaltene
    t.ziel();
    t.los(Befehl::Starten);
    t.los(Befehl::Entscheiden(Entscheidung::Nein));
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    let v = vorschau(&t.z, t.a());
    assert_eq!((v.quer.len(), v.hochkant), (0, vec!["010.jpg".into()]));
    assert_eq!(v.beispiel, "010.jpg");
}

#[test]
fn vorschau_unterscheidet_gleiche_namen_je_ordner() {
    let mut t = Test::neu(drei());
    t.los(Befehl::NameSetzen("Urlaub".into()));
    t.name(&[Baustein::EigenerName]);
    let v = vorschau(&t.z, t.a());
    assert_eq!(v.quer, ["Urlaub.jpg", "Urlaub (2).jpg"]);
    assert_eq!(v.hochkant, ["Urlaub.jpg"]);

    t.ablage(|a| a.getrennt = false);
    let v = vorschau(&t.z, t.a());
    assert_eq!(
        v.zusammen,
        ["Urlaub.jpg", "Urlaub (2).jpg", "Urlaub (3).jpg"]
    );
}

#[test]
fn wer_nur_eine_lage_sammelt_braucht_keine_eigenen_ordner() {
    let mut t = Test::neu(drei());
    assert!(t.a().eigene_ordner());
    t.los(Befehl::SammelnSetzen(Sammeln::Quer));
    assert!(!t.a().eigene_ordner());
    let v = vorschau(&t.z, t.a());
    assert_eq!((v.quer.len(), v.hochkant.len()), (2, 0));
}

#[test]
fn ohne_fotos_zeigt_die_vorschau_beispiele() {
    let mut t = Test::neu(drei());
    t.los(Befehl::OrdnerEntfernen(MEER.into()));
    for (sammeln, anzahl) in [
        (Sammeln::Beides, 3),
        (Sammeln::Quer, 2),
        (Sammeln::Hochkant, 1),
    ] {
        t.los(Befehl::SammelnSetzen(sammeln));
        let v = vorschau(&t.z, t.a());
        assert_eq!(v.zusammen.len(), anzahl);
        assert_eq!(v.beispiel, v.zusammen[0]);
    }
}

/// Was nicht mehr zur Auswahl gehört, liegt auch nicht mehr im Zielordner. Dafür muss das Foto aber
/// bekannt sein: Sein Ordner könnte abgesteckt oder noch nicht gelesen sein.
#[test]
fn ausgeschlossen_ist_nur_was_sicher_nicht_dabei_ist() {
    const BERGE: &str = "D:\\Fotos\\Berge";
    let mut t = Test::neu(drei());
    let mut ohne_masse = foto(BERGE, "IMG_5", 1, false);
    (ohne_masse.breite, ohne_masse.hoehe) = (0, 0);
    ohne_masse.aufnahme_bekannt = false;
    let berge = vec![foto(BERGE, "IMG_4", 2, false), ohne_masse];
    let ids: Vec<_> = drei().iter().chain(&berge).map(|f| f.id.clone()).collect();
    t.gelesen(BERGE, berge.clone());
    t.ziel();
    t.los(Befehl::Starten);
    for id in &ids {
        let stand = FotoStand {
            entscheidung: Some(Entscheidung::Ja),
            ..FotoStand::default()
        };
        t.z.auswahlen[0].fotos.insert(id.clone(), stand);
    }
    let raus = |t: &Test, soll: &[usize]| {
        let ist = t.z.ausgeschlossen(t.a());
        assert_eq!(ist, soll.iter().map(|nr| ids[*nr].clone()).collect());
        let sicher = |id: &&FotoId| {
            t.z.foto(id).is_some() && t.z.dabei(t.a(), id) == kern::zustand::Dabei::Nein
        };
        assert_eq!(ist, ids.iter().filter(sicher).cloned().collect());
    };
    raus(&t, &[]);

    let mut zeitraum = t.a().zeitraum;
    zeitraum.art = ZeitraumArt::Eigener;
    zeitraum.von = NaiveDate::from_ymd_opt(2025, 7, 2);
    zeitraum.bis = zeitraum.von;
    t.los(Befehl::ZeitraumSetzen(zeitraum));
    raus(&t, &[0, 2]);
    t.los(Befehl::SammelnSetzen(Sammeln::Quer));
    raus(&t, &[0, 1, 2]);
    zeitraum.art = ZeitraumArt::Alle;
    t.los(Befehl::ZeitraumSetzen(zeitraum));
    t.los(Befehl::SammelnSetzen(Sammeln::Beides));
    raus(&t, &[]);

    t.los(Befehl::OrdnerUmschalten(BERGE.into()));
    raus(&t, &[3, 4]);
    let berge = t.z.bestand.remove(BERGE).unwrap();
    raus(&t, &[]);
    // Der Ordner darüber ist gewählt, aber noch nicht gelesen. Auch dort liegt das Foto.
    t.z.bestand.insert(BERGE.into(), berge);
    let oben = OrdnerWahl::neu("D:\\Fotos");
    t.z.auswahlen[0].ordner.push(oben);
    raus(&t, &[]);
    assert_eq!(t.a().fotos.len(), 5, "jede Entscheidung bleibt");
}
