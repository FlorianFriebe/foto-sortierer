//! Groß ansehen und Diashow (D39): Blättern, Weg zum Bearbeiten und zurück, Reihenfolge, Vollbild.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::path::PathBuf;

use chrono::{Duration, NaiveDate, NaiveDateTime};
use kern::anwenden;
use kern::auswahl::*;
use kern::befehl::{Auftrag, Befehl, Hinweis, Meldung};
use kern::einstellungen::{DiaBilder, DiaReihenfolge, Diashow, Einstellungen};
use kern::zustand::{Ansicht, Filter, FotoInfo, Werkzeug, Zeit, Zustand};

fn uhr() -> NaiveDateTime {
    let tag = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
    tag.and_hms_opt(20, 0, 0).unwrap()
}

/// Jedes vierte hochkant. Die Aufnahmezeiten der beiden Ordner greifen ineinander.
fn foto(ordner: &str, nr: i64) -> FotoInfo {
    let pfad = format!("{ordner}\\{nr:03}.jpg");
    let hochkant = nr % 4 == 3;
    let (breite, hoehe) = if hochkant { (2000, 3000) } else { (3000, 2000) };
    let spaeter = i64::from(ordner.ends_with("Berge"));
    FotoInfo {
        geaendert: 0,
        id: FotoId::neu(&pfad, 1, 1),
        pfad: PathBuf::from(pfad),
        name: format!("{nr:03}"),
        breite,
        hoehe,
        zeit: uhr() - Duration::days(400) + Duration::hours(2 * nr + spaeter),
        aufnahme_bekannt: true,
        aehnlich: None,
        verwackelt: false,
        vorschlag: None,
    }
}

struct Test(Zustand);

impl Test {
    /// Je `n` Fotos in zwei Ordnern, alle behalten, „Ansehen“ ist offen.
    fn neu(n: i64, diashow: Diashow) -> Self {
        let mut einstellungen = Einstellungen::default();
        einstellungen.bedienung.diashow = diashow;
        let jetzt = Zeit { ms: 0, uhr: uhr() };
        let mut t = Self(Zustand::neu(einstellungen, Vec::new(), jetzt));
        t.los(Befehl::NeueAuswahl);
        for ordner in ["D:\\Fotos\\Meer", "D:\\Fotos\\Berge"] {
            t.los(Befehl::Gemeldet(Meldung::OrdnerGelesen {
                ordner: ordner.into(),
                fotos: (0..n).map(|i| foto(ordner, i)).collect(),
                neu_fuer: t.0.aktiv().map(|a| a.id.clone()),
            }));
        }
        t.los(Befehl::ZielordnerSetzen("D:\\Bilderrahmen".into()));
        t.los(Befehl::Starten);
        for _ in 0..2 * n {
            t.los(Befehl::Entscheiden(Entscheidung::Ja));
        }
        t.los(Befehl::AnsichtOeffnen(Ansicht::Ansehen));
        t
    }

    fn los(&mut self, befehl: Befehl) -> Vec<Auftrag> {
        let ms = self.0.jetzt.ms + 1000;
        anwenden(&mut self.0, befehl, Zeit { ms, uhr: uhr() })
    }

    fn gezeigte(&self) -> Vec<FotoId> {
        self.0.gezeigte(self.0.aktiv().unwrap())
    }

    fn gross(&self) -> &FotoId {
        self.0.ansehen.gross.as_ref().unwrap()
    }

    fn zeit(&self, foto: &FotoId) -> NaiveDateTime {
        self.0.foto(foto).unwrap().zeit
    }
}

fn mit(aendern: impl FnOnce(&mut Diashow)) -> Diashow {
    let mut dia = Diashow::default();
    aendern(&mut dia);
    dia
}

/// Abnahme: Bearbeiten aus der großen Ansicht führt zum selben Bild zurück.
#[test]
fn bearbeiten_aus_der_grossen_ansicht_fuehrt_zum_selben_bild_zurueck() {
    let wege = [
        Befehl::Schliessen,
        Befehl::WerkzeugSchliessen,
        Befehl::WerkzeugUmschalten(Werkzeug::Anpassen),
        Befehl::AnsichtOeffnen(Ansicht::Ansehen),
    ];
    for weg in wege {
        let mut t = Test::neu(8, Diashow::default());
        t.los(Befehl::FilterSetzen(Filter::Quer));
        let foto = t.gezeigte()[4].clone();
        t.los(Befehl::GrossZeigen(foto.clone()));
        t.los(Befehl::Nachbearbeiten(foto.clone(), Werkzeug::Zuschnitt));
        assert_eq!(t.0.ansicht, Ansicht::Aussuchen);
        assert_eq!(t.0.aktuell(), Some(&foto));
        assert!(t.0.vollansicht);
        // Von einem Werkzeug ins nächste bleibt es beim Bearbeiten.
        t.los(Befehl::WerkzeugUmschalten(Werkzeug::Anpassen));
        assert_eq!(t.0.werkzeug, Some(Werkzeug::Anpassen));
        let auftraege = t.los(weg.clone());
        assert_eq!(t.0.ansicht, Ansicht::Ansehen, "{weg:?}");
        assert_eq!(t.gross(), &foto, "{weg:?}");
        assert_eq!(t.0.ansehen.filter, Filter::Quer);
        assert!(auftraege.contains(&Auftrag::Laden(foto.clone())));
        assert!(t.0.werkzeug.is_none() && !t.0.vollansicht);
        t.los(Befehl::Schliessen);
        assert_eq!(t.0.ansehen.gross, None);
    }
}

#[test]
fn wer_beim_bearbeiten_weiter_aussucht_kommt_nicht_zurueck() {
    let mut t = Test::neu(4, Diashow::default());
    let fotos = t.gezeigte();
    t.los(Befehl::GrossZeigen(fotos[2].clone()));
    t.los(Befehl::Nachbearbeiten(fotos[2].clone(), Werkzeug::Text));
    t.los(Befehl::FotoZeigen(fotos[3].clone()));
    t.los(Befehl::WerkzeugSchliessen);
    assert_eq!(t.0.ansicht, Ansicht::Aussuchen);
    t.los(Befehl::AnsichtOeffnen(Ansicht::Ansehen));
    assert_eq!(t.0.ansehen.gross, None);
}

#[test]
fn hochkant_gedreht_bleibt_das_bild_trotz_filter_an_seiner_stelle() {
    let mut t = Test::neu(8, Diashow::default());
    t.los(Befehl::FilterSetzen(Filter::Quer));
    let quer = t.gezeigte();
    t.los(Befehl::GrossZeigen(quer[2].clone()));
    t.los(Befehl::LageWechseln);
    assert_eq!(t.gezeigte().len(), quer.len() - 1);
    t.los(Befehl::GrossBlaettern(1));
    assert_eq!(t.gross(), &quer[3]);
    t.los(Befehl::GrossBlaettern(-1));
    assert_eq!(t.gross(), &quer[1], "das hochkante ist jetzt weggefiltert");
    t.los(Befehl::GrossZeigen(quer[0].clone()));
    t.los(Befehl::LageWechseln);
    t.los(Befehl::Nachbearbeiten(quer[0].clone(), Werkzeug::Zuschnitt));
    assert_eq!(t.0.aktuell(), Some(&quer[0]));
}

#[test]
fn diashow_laeuft_nach_datum_und_im_kreis() {
    let mut t = Test::neu(100, Diashow::default());
    t.los(Befehl::Diashow(true));
    let reihe = t.0.ansehen.reihe.clone();
    assert_eq!(reihe.len(), 200);
    assert!(reihe.windows(2).all(|p| t.zeit(&p[0]) <= t.zeit(&p[1])));
    for foto in &reihe {
        assert_eq!(t.gross(), foto);
        t.los(Befehl::GrossBlaettern(1));
    }
    assert_eq!(t.gross(), &reihe[0]);
    t.los(Befehl::GrossBlaettern(-1));
    assert_eq!(t.gross(), &reihe[199]);
}

#[test]
fn diashow_zufaellig_zeigt_jedes_bild_einmal() {
    let zufall = mit(|d| d.reihenfolge = DiaReihenfolge::Zufall);
    let mut t = Test::neu(100, zufall);
    let alle: BTreeSet<_> = t.gezeigte().into_iter().collect();
    t.los(Befehl::Diashow(true));
    let erste = t.0.ansehen.reihe.clone();
    assert_eq!(erste.iter().cloned().collect::<BTreeSet<_>>(), alle);
    assert!(erste.windows(2).any(|p| t.zeit(&p[0]) > t.zeit(&p[1])));
    t.los(Befehl::Diashow(false));
    t.los(Befehl::Diashow(true));
    assert_ne!(t.0.ansehen.reihe, erste);
}

#[test]
fn diashow_nimmt_quer_hochkant_markierte_und_beginnt_beim_grossen_bild() {
    for (bilder, anzahl) in [
        (DiaBilder::Alle, 16),
        (DiaBilder::Quer, 12),
        (DiaBilder::Hochkant, 4),
    ] {
        let mut t = Test::neu(8, mit(|d| d.bilder = bilder));
        t.los(Befehl::Diashow(true));
        assert_eq!(t.0.ansehen.reihe.len(), anzahl);
        t.los(Befehl::Diashow(false));
        // Ausdrücklich Markiertes geht vor.
        let markiert = t.gezeigte()[..4].to_vec();
        for foto in &markiert {
            t.los(Befehl::Markieren(foto.clone()));
        }
        t.los(Befehl::Diashow(true));
        assert_eq!(t.0.ansehen.reihe, markiert);
    }
    let mut t = Test::neu(8, Diashow::default());
    let foto = t.gezeigte()[5].clone();
    t.los(Befehl::GrossZeigen(foto.clone()));
    t.los(Befehl::Diashow(true));
    assert_eq!(t.gross(), &foto);
    assert_eq!(t.0.ansehen.reihe.len(), 16);
}

#[test]
fn ohne_passendes_bild_beginnt_keine_diashow() {
    let mut t = Test::neu(3, mit(|d| d.bilder = DiaBilder::Hochkant));
    let auftraege = t.los(Befehl::Diashow(true));
    assert_eq!(auftraege, [Auftrag::Hinweis(Hinweis::DiashowLeer)]);
    assert!(!t.0.ansehen.diashow && !t.0.vollbild);
}

#[test]
fn vollbild_endet_mit_der_diashow_auf_jedem_weg() {
    let wege = [
        Befehl::Schliessen,
        Befehl::Diashow(false),
        Befehl::Startseite,
        Befehl::AnsichtOeffnen(Ansicht::Ordner),
    ];
    for weg in wege {
        let mut t = Test::neu(4, Diashow::default());
        let auftraege = t.los(Befehl::Diashow(true));
        assert!(auftraege.contains(&Auftrag::Vollbild(true)));
        assert!(t.0.vollbild);
        let auftraege = t.los(weg.clone());
        assert!(auftraege.contains(&Auftrag::Vollbild(false)), "{weg:?}");
        assert!(!t.0.vollbild && !t.0.ansehen.diashow, "{weg:?}");
        assert_eq!(t.0.ansehen.gross, None, "{weg:?}");
    }
}

#[test]
fn eigenes_vollbild_bleibt_nach_der_diashow() {
    let mut t = Test::neu(4, Diashow::default());
    t.los(Befehl::VollbildUmschalten);
    t.los(Befehl::Diashow(true));
    t.los(Befehl::Schliessen);
    assert!(t.0.vollbild, "war vorher schon an");

    let mut t = Test::neu(4, mit(|d| d.vollbild = false));
    t.los(Befehl::Diashow(true));
    assert!(!t.0.vollbild);
    t.los(Befehl::VollbildUmschalten);
    t.los(Befehl::Schliessen);
    assert!(t.0.vollbild, "mittendrin selbst eingeschaltet");
}

#[test]
fn anhalten_geht_nur_in_der_diashow() {
    let mut t = Test::neu(4, Diashow::default());
    t.los(Befehl::DiashowAnhalten(true));
    assert!(!t.0.ansehen.angehalten);
    t.los(Befehl::Diashow(true));
    t.los(Befehl::DiashowAnhalten(true));
    assert!(t.0.ansehen.angehalten);
    t.los(Befehl::Schliessen);
    t.los(Befehl::Diashow(true));
    assert!(!t.0.ansehen.angehalten, "die nächste läuft wieder");
}

#[test]
fn dauer_bleibt_in_ihren_grenzen() {
    assert_eq!(Diashow::default().dauer, 8.0);
    for (datei, gilt) in [(0.5, 2.0), (2.0, 2.0), (60.0, 60.0), (900.0, 60.0)] {
        let mut e = Einstellungen::default();
        e.bedienung.diashow.dauer = datei;
        e.begrenzen();
        assert_eq!(e.bedienung.diashow.dauer, gilt);
    }
    let alt = r#"{"dauer":12.0}"#;
    let alt: Diashow = serde_json::from_str(alt).unwrap();
    assert_eq!((alt.dauer, alt.bilder), (12.0, DiaBilder::Alle));
}

#[test]
fn kurz_ansehen_laedt_nur_und_oeffnet_nichts() {
    let mut t = Test::neu(4, Diashow::default());
    let foto = t.gezeigte()[1].clone();
    let auftraege = t.los(Befehl::VorschauFotoZeigen(Some(foto.clone())));
    assert_eq!(auftraege, [Auftrag::Laden(foto)]);
    assert_eq!(t.0.ansehen.gross, None);
}

/// Zurück in der großen Ansicht liegt beim Aussuchen wieder das Foto von vorher. Sonst nähme ein
/// Nein das eben bearbeitete aus den fertigen Bildern.
#[test]
fn nach_dem_bearbeiten_liegt_beim_aussuchen_wieder_das_vorige_foto() {
    let bearbeiten = |t: &mut Test| {
        let foto = t.gezeigte()[1].clone();
        t.los(Befehl::GrossZeigen(foto.clone()));
        t.los(Befehl::Nachbearbeiten(foto.clone(), Werkzeug::Zuschnitt));
        assert_eq!(t.0.aktuell(), Some(&foto));
        foto
    };
    let mit_offenen = || {
        let mut t = Test::neu(4, Diashow::default());
        t.los(Befehl::AnsichtOeffnen(Ansicht::Aussuchen));
        for _ in 0..3 {
            t.los(Befehl::Rueckgaengig);
        }
        let offen = t.0.aktuell().unwrap().clone();
        t.los(Befehl::AnsichtOeffnen(Ansicht::Ansehen));
        (t, offen)
    };
    let entscheidung = |t: &Test, f: &FotoId| t.0.aktiv().unwrap().entscheidung(f);

    let (mut t, offen) = mit_offenen();
    let bild = bearbeiten(&mut t);
    t.los(Befehl::Schliessen);
    assert_eq!(t.0.aktuell(), Some(&offen));
    t.los(Befehl::AnsichtOeffnen(Ansicht::Aussuchen));
    assert_eq!(t.0.aktuell(), Some(&offen));
    t.los(Befehl::Entscheiden(Entscheidung::Nein));
    assert_eq!(entscheidung(&t, &bild), Some(Entscheidung::Ja));
    t.los(Befehl::Rueckgaengig);
    assert_eq!(t.0.aktuell(), Some(&offen));

    // Zurückgesetzt wird das bearbeitete Foto, dorthin führt auch Rückgängig
    let (mut t, offen) = mit_offenen();
    let bild = bearbeiten(&mut t);
    t.los(Befehl::ZoomMal(2.0));
    let gezoomt = t.0.bearbeitung(t.0.aktiv().unwrap(), &bild);
    t.los(Befehl::Zuruecksetzen);
    t.los(Befehl::Schliessen);
    t.los(Befehl::AnsichtOeffnen(Ansicht::Aussuchen));
    assert_eq!(t.0.aktuell(), Some(&offen));
    t.los(Befehl::Rueckgaengig);
    assert_eq!(t.0.aktuell(), Some(&bild));
    assert_eq!(t.0.bearbeitung(t.0.aktiv().unwrap(), &bild), gezoomt);

    // Das vorige Foto gibt es nicht mehr: weiter beim ersten offenen
    let (mut t, weg) = mit_offenen();
    bearbeiten(&mut t);
    t.los(Befehl::Schliessen);
    for ordner in ["D:\\Fotos\\Meer", "D:\\Fotos\\Berge"] {
        let fotos = (0..4).map(|i| foto(ordner, i));
        t.los(Befehl::Gemeldet(Meldung::OrdnerGelesen {
            ordner: ordner.into(),
            fotos: fotos.filter(|f| f.id != weg).collect(),
            neu_fuer: None,
        }));
    }
    t.los(Befehl::AnsichtOeffnen(Ansicht::Aussuchen));
    let hier = t.0.aktuell().unwrap().clone();
    assert_ne!(hier, weg);
    assert_eq!(entscheidung(&t, &hier), None);

    // War schon alles entschieden, bleibt es dabei
    let mut t = Test::neu(4, Diashow::default());
    bearbeiten(&mut t);
    t.los(Befehl::Schliessen);
    t.los(Befehl::AnsichtOeffnen(Ansicht::Aussuchen));
    assert_eq!(t.0.aktuell(), None);
}
