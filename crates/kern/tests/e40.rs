//! Einstellungen, die `kern` selbst betreffen (E40): Vorschläge für den Ausschnitt.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

use std::path::PathBuf;

use chrono::{NaiveDate, NaiveDateTime};
use kern::{
    anwenden,
    auswahl::{Entscheidung, FotoId},
    befehl::{Auftrag, Befehl, Meldung},
    einstellungen::{
        Bedienung, DiaBilder, DiaReihenfolge, DiaUebergang, Diashow, Einstellungen, TextplatzFuer,
        Thema,
    },
    zustand::{FotoInfo, Vorschlag, Zeit, Zustand},
};

fn uhr() -> NaiveDateTime {
    let tag = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
    tag.and_hms_opt(9, 0, 0).unwrap()
}

fn foto(nr: u64, breite: u32) -> FotoInfo {
    let pfad = PathBuf::from(format!("D:\\Meer\\IMG_{nr}.jpg"));
    FotoInfo {
        id: FotoId::neu(&pfad.to_string_lossy(), 1000 + nr, 0),
        pfad,
        name: format!("IMG_{nr}"),
        breite,
        hoehe: breite * 2 / 3,
        zeit: uhr() + chrono::Duration::hours(nr as i64),
        geaendert: 0,
        aufnahme_bekannt: true,
        aehnlich: None,
        verwackelt: false,
        vorschlag: None,
    }
}

struct Test(Zustand);

impl Test {
    /// Fünf Fotos, das zweite ist noch nicht gelesen. Für die anderen gibt es einen Vorschlag.
    fn neu() -> Self {
        let einstellungen = Einstellungen {
            zielordner: "D:\\Bilderrahmen".into(),
            ..Default::default()
        };
        let mut t = Self(Zustand::neu(
            einstellungen,
            vec![],
            Zeit { ms: 0, uhr: uhr() },
        ));
        t.los(Befehl::NeueAuswahl);
        let neu_fuer = t.0.aktiv().map(|a| a.id.clone());
        let mut fotos: Vec<_> = (0..5)
            .map(|nr| foto(nr, if nr == 1 { 0 } else { 3000 }))
            .collect();
        let rahmen = t.0.aktiv().unwrap().rahmen.clone();
        for f in fotos.iter_mut().filter(|f| f.breite > 0) {
            f.vorschlag = Some(Vorschlag::neu(&rahmen, [0.2, 0.5]));
        }
        t.los(Befehl::Gemeldet(Meldung::OrdnerGelesen {
            ordner: "D:\\Meer".into(),
            fotos,
            neu_fuer,
        }));
        t.los(Befehl::Starten);
        t
    }

    fn los(&mut self, befehl: Befehl) -> Vec<Auftrag> {
        anwenden(&mut self.0, befehl, Zeit { ms: 0, uhr: uhr() })
    }

    fn einstellen(&mut self, aendern: impl FnOnce(&mut Bedienung)) -> Vec<Auftrag> {
        let mut neu = self.0.einstellungen.clone();
        aendern(&mut neu.bedienung);
        self.los(Befehl::EinstellungenSetzen(Box::new(neu)))
    }

    fn mitte(&self, nr: u64) -> [f32; 2] {
        self.0
            .bearbeitung(self.0.aktiv().unwrap(), &foto(nr, 0).id)
            .mitte
    }

    fn laedt(auftraege: &[Auftrag]) -> Vec<FotoId> {
        let laden = |a: &Auftrag| match a {
            Auftrag::Laden(foto) => Some(foto.clone()),
            _ => None,
        };
        auftraege.iter().filter_map(laden).collect()
    }
}

#[test]
fn vorschlaege_gelten_ab_sofort_wie_eingestellt() {
    for nur_gesichter in [true, false] {
        let mut t = Test::neu();
        t.los(Befehl::Entscheiden(Entscheidung::Ja));
        t.los(Befehl::Entscheiden(Entscheidung::Ja));
        assert_eq!([0, 1, 2, 3].map(|n| t.mitte(n)[0]), [0.2, 0.5, 0.2, 0.2]);

        let auftraege = t.einstellen(|b| {
            if nur_gesichter {
                b.gesichter_schuetzen = false;
            } else {
                b.schlauer_ausschnitt = false;
            }
        });
        assert_eq!(
            Test::laedt(&auftraege),
            [foto(2, 0).id, foto(3, 0).id],
            "das sichtbare Foto und das nächste"
        );
        assert_eq!(t.mitte(0)[0], 0.2, "behalten bleibt, wie es war");
        assert_eq!([2, 3, 4].map(|n| t.mitte(n)[0]), [0.5; 3]);
        // Etwas anderes ändert daran nichts und lädt nichts neu
        let auftraege = t.einstellen(|b| b.ton = true);
        assert_eq!(Test::laedt(&auftraege), []);
    }
}

/// Ein Ja vor dem Lesen wartet auf den Vorschlag. Ohne schlauen Ausschnitt steht es gleich fest.
#[test]
fn fruehes_ja_wartet_nicht_auf_einen_abgeschalteten_vorschlag() {
    let mut t = Test::neu();
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.los(Befehl::Gemeldet(Meldung::FotosAusgewertet(vec![foto(
        1, 3000,
    )])));
    let fest = |t: &Test| {
        let a = t.0.aktiv().unwrap();
        a.fotos[&foto(1, 0).id].zugeschnitten_als().is_some()
    };
    assert!(!fest(&t));
    t.einstellen(|b| b.schlauer_ausschnitt = false);
    assert!(fest(&t));
    assert_eq!(t.mitte(1), [0.5; 2]);
}

/// Einstellungen von früher kennen nicht alles, was es heute gibt. Falsche Werte bleiben in Grenzen.
#[test]
fn alte_einstellungen_laden_weiter() {
    let alt = r#"{"version":1,"aussehen":{"thema":"Dunkel","schriftgroesse":200},
        "bedienung":{"textplatz_fuer":"NurDieses","diashow":{"dauer":900.0,"uebergang":"Schieben"}}}"#;
    let mut e: Einstellungen = serde_json::from_str(alt).unwrap();
    e.begrenzen();
    assert_eq!(
        (e.aussehen.thema, e.aussehen.schriftgroesse),
        (Thema::Dunkel, 140)
    );
    assert_eq!(e.bedienung.textplatz_fuer, TextplatzFuer::NurDieses);
    assert!(e.bedienung.schlauer_ausschnitt && e.bedienung.gesichter_schuetzen);
    let soll = Diashow {
        dauer: 60.0,
        uebergang: DiaUebergang::Schieben,
        reihenfolge: DiaReihenfolge::NachDatum,
        bilder: DiaBilder::Alle,
        datum: false,
        vollbild: true,
    };
    assert_eq!(e.bedienung.diashow, soll);
}
