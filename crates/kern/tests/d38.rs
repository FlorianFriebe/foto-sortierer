//! Fertige Bilder ansehen (D38): Filter, Markieren, Entfernen, Nachbearbeiten und Exportieren.
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use chrono::{Duration, NaiveDate, NaiveDateTime};
use kern::anwenden;
use kern::auswahl::*;
use kern::befehl::{Auftrag, Befehl, Hinweis, Meldung, Welche};
use kern::kontrolle::Grund;
use kern::zustand::{Ansicht, Export, Filter, FotoInfo, Werkzeug, Zeit, Zustand};

const MEER: &str = "D:\\Fotos\\Meer";
const BERGE: &str = "D:\\Fotos\\Berge";

fn uhr() -> NaiveDateTime {
    let tag = NaiveDate::from_ymd_opt(2026, 12, 22).unwrap();
    tag.and_hms_opt(20, 0, 0).unwrap()
}

fn foto(ordner: &str, nr: i64, hochkant: bool) -> FotoInfo {
    let pfad = format!("{ordner}\\{nr:03}.jpg");
    let (breite, hoehe) = if hochkant { (2000, 3000) } else { (3000, 2000) };
    FotoInfo {
        geaendert: 0,
        id: FotoId::neu(&pfad, 1, 1),
        pfad: PathBuf::from(pfad),
        name: format!("{nr:03}"),
        breite,
        hoehe,
        zeit: uhr() - Duration::days(400 - nr),
        aufnahme_bekannt: true,
        aehnlich: None,
        verwackelt: false,
        vorschlag: None,
    }
}

struct Test(Zustand);

impl Test {
    /// Je `n` Fotos in zwei Ordnern, jedes vierte hochkant, alle behalten, „Ansehen“ ist offen.
    fn neu(n: i64) -> Self {
        let mut t = Self(Zustand::neu(
            Default::default(),
            Vec::new(),
            Zeit { ms: 0, uhr: uhr() },
        ));
        t.los(Befehl::NeueAuswahl);
        for ordner in [MEER, BERGE] {
            t.los(Befehl::Gemeldet(Meldung::OrdnerGelesen {
                ordner: ordner.into(),
                fotos: (0..n).map(|i| foto(ordner, i, i % 4 == 3)).collect(),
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

    fn a(&self) -> &Auswahl {
        self.0.aktiv().unwrap()
    }

    fn gezeigte(&self) -> Vec<FotoId> {
        self.0.gezeigte(self.a())
    }

    fn ja(&self) -> usize {
        self.0.zahlen(self.a()).ja
    }
}

fn hinweise(auftraege: &[Auftrag]) -> Vec<&Hinweis> {
    let nur = auftraege.iter().filter_map(|a| match a {
        Auftrag::Hinweis(h) => Some(h),
        _ => None,
    });
    nur.collect()
}

#[test]
fn filter_zeigt_die_lage_des_fertigen_bilds_und_hebt_die_markierung_auf() {
    let mut t = Test::neu(8);
    assert_eq!(t.gezeigte().len(), 16);
    t.los(Befehl::AlleMarkieren);
    assert_eq!(t.0.ansehen.markiert.len(), 16);
    t.los(Befehl::FilterSetzen(Filter::Hochkant));
    assert!(t.0.ansehen.markiert.is_empty());
    assert_eq!(t.gezeigte().len(), 4);
    t.los(Befehl::FilterSetzen(Filter::Quer));
    assert_eq!(t.gezeigte().len(), 12);
    // Strg+A nimmt nur, was zu sehen ist
    t.los(Befehl::AlleMarkieren);
    assert_eq!(t.0.ansehen.markiert.len(), 12);
    // Ein queres Foto, das hochkant herauskommt, wechselt die Seite
    let quer = t.gezeigte()[0].clone();
    t.los(Befehl::Nachbearbeiten(quer.clone(), Werkzeug::Zuschnitt));
    t.los(Befehl::LageSetzen(Lage::Hochkant));
    t.los(Befehl::AnsichtOeffnen(Ansicht::Ansehen));
    t.los(Befehl::FilterSetzen(Filter::Hochkant));
    assert!(t.gezeigte().contains(&quer));
}

#[test]
fn markieren_mit_strg_umschalt_allen_und_esc() {
    let mut t = Test::neu(8);
    let alle = t.gezeigte();
    t.los(Befehl::Markieren(alle[2].clone()));
    t.los(Befehl::MarkierenBis(alle[9].clone()));
    assert_eq!(t.0.ansehen.markiert.len(), 8, "auch über Ordner hinweg");
    t.los(Befehl::Markieren(alle[5].clone()));
    assert!(!t.0.ansehen.markiert.contains(&alle[5]));
    t.los(Befehl::Schliessen);
    assert!(t.0.ansehen.markiert.is_empty());
    assert_eq!(t.0.ansicht, Ansicht::Ansehen);
}

#[test]
fn zwanzig_markierte_entfernen_ist_ein_schritt_fuer_rueckgaengig() {
    let mut t = Test::neu(16);
    let alle = t.gezeigte();
    t.los(Befehl::Markieren(alle[4].clone()));
    t.los(Befehl::MarkierenBis(alle[23].clone()));
    assert_eq!(t.0.ansehen.markiert.len(), 20);
    let schritte = t.a().verlauf.len();
    let auftraege = t.los(Befehl::BilderEntfernen(Welche::Markierte));
    assert_eq!(hinweise(&auftraege), [&Hinweis::Entfernt(20)]);
    assert!(auftraege.contains(&Auftrag::Abgleichen(t.a().id.clone())));
    assert_eq!((t.ja(), t.a().verlauf.len()), (12, schritte + 1));
    assert!(t.0.ansehen.markiert.is_empty());

    let auftraege = t.los(Befehl::Rueckgaengig);
    assert_eq!(hinweise(&auftraege), [&Hinweis::WiederDa(20)]);
    assert_eq!(t.gezeigte(), alle, "alle wieder an ihrer Stelle");
    assert_eq!(t.a().verlauf.len(), schritte);
}

#[test]
fn ohne_markierung_gelten_alle_gezeigten() {
    let mut t = Test::neu(8);
    t.los(Befehl::FilterSetzen(Filter::Hochkant));
    let hoch = t.gezeigte();
    let auftraege = t.los(Befehl::Exportieren(Welche::Alle));
    assert_eq!(auftraege, [Auftrag::Exportieren(hoch.clone())]);
    t.los(Befehl::Markieren(hoch[1].clone()));
    let auftraege = t.los(Befehl::Exportieren(Welche::Markierte));
    assert_eq!(auftraege, [Auftrag::Exportieren(vec![hoch[1].clone()])]);
    // „Alle“ gilt nur, wenn wirklich nichts markiert ist
    t.los(Befehl::BilderEntfernen(Welche::Alle));
    assert_eq!(t.ja(), 16);
    t.los(Befehl::MarkierungAufheben);
    t.los(Befehl::BilderEntfernen(Welche::Alle));
    assert_eq!(t.ja(), 12);
    t.los(Befehl::Rueckgaengig);
    assert_eq!(t.ja(), 16);
}

#[test]
fn nachbearbeiten_oeffnet_das_foto_mit_dem_werkzeug() {
    let mut t = Test::neu(4);
    let foto = t.gezeigte()[3].clone();
    t.los(Befehl::Nachbearbeiten(foto.clone(), Werkzeug::Zuschnitt));
    assert_eq!(t.0.ansicht, Ansicht::Aussuchen);
    assert_eq!(t.0.aktuell(), Some(&foto));
    assert_eq!(t.0.werkzeug, Some(Werkzeug::Zuschnitt));
    assert!(!t.0.vollansicht);
    t.los(Befehl::ZoomSetzen(2.0));
    assert_eq!(t.a().entscheidung(&foto), Some(Entscheidung::Ja));
}

/// S6: Das Kachelmenü nimmt nur, was aus diesem Ordner im Zielordner liegen soll.
#[test]
fn ordner_exportiert_seine_behaltenen() {
    let mut t = Test::neu(8);
    let alle = t.gezeigte();
    t.los(Befehl::BildEntfernen(alle[8].clone()));
    t.los(Befehl::AnsichtOeffnen(Ansicht::Ordner));
    let auftraege = t.los(Befehl::OrdnerExportieren(BERGE.into()));
    assert_eq!(auftraege, [Auftrag::Exportieren(alle[9..].to_vec())]);

    // Hochkante gehören nicht mehr dazu und liegen auch nicht mehr im Zielordner.
    t.los(Befehl::SammelnSetzen(Sammeln::Quer));
    let auftraege = t.los(Befehl::OrdnerExportieren(BERGE.into()));
    let [Auftrag::Exportieren(fotos)] = auftraege.as_slice() else {
        panic!("{auftraege:?}")
    };
    assert_eq!(fotos.len(), 5);

    t.los(Befehl::OrdnerUmschalten(BERGE.into()));
    let auftraege = t.los(Befehl::OrdnerExportieren(BERGE.into()));
    assert_eq!(hinweise(&auftraege), [&Hinweis::NichtsZuExportieren]);
}

fn melden(t: &mut Test, meldung: Meldung) -> Vec<Auftrag> {
    t.los(Befehl::Gemeldet(meldung))
}

fn fertig(bilder: usize, fehlend: usize, abgebrochen: bool) -> Meldung {
    Meldung::ExportFertig {
        bilder,
        fehlend,
        abgebrochen,
        fehler: None,
    }
}

#[test]
fn export_wartet_auf_den_zielordner_zaehlt_und_uebersteht_den_wechsel_der_ansicht() {
    let mut t = Test::neu(4);
    let (auswahl, fotos) = (t.a().id.clone(), t.gezeigte());
    let ort = PathBuf::from("E:\\");
    let nach = Befehl::ExportierenNach {
        auswahl: auswahl.clone(),
        fotos: fotos.clone(),
        ort: ort.clone(),
    };
    let schreiben = |bereit| Auftrag::ExportSchreiben {
        auswahl: auswahl.clone(),
        fotos: fotos.clone(),
        ort: ort.clone(),
        bereit,
    };
    assert_eq!(t.los(nach.clone()), [schreiben(false)]);
    assert!(t.0.export.as_ref().unwrap().wartet);
    assert_eq!(
        melden(&mut t, Meldung::ExportWartet { bereit: true }),
        [schreiben(true)]
    );
    assert_eq!(t.los(nach.clone()), [], "einer zur Zeit");
    assert_eq!(
        t.los(Befehl::Exportieren(Welche::Alle)),
        [],
        "einer zur Zeit"
    );

    melden(&mut t, Meldung::ExportLaeuft(3));
    t.los(Befehl::Startseite);
    let stand = t.0.export.as_ref().map(|e: &Export| (e.fertig, e.wartet));
    assert_eq!(stand, Some((3, false)));
    let auftraege = melden(&mut t, fertig(7, 1, false));
    let erwartet = Hinweis::Exportiert {
        bilder: 7,
        fehlend: 1,
        abgebrochen: false,
    };
    assert_eq!(hinweise(&auftraege), [&erwartet]);
    assert_eq!(t.0.export, None);
}

#[test]
fn export_abbrechen_und_scheitern() {
    let mut t = Test::neu(4);
    let nach = Befehl::ExportierenNach {
        auswahl: t.a().id.clone(),
        fotos: t.gezeigte(),
        ort: "E:\\".into(),
    };
    let abgebrochen = |bilder| Hinweis::Exportiert {
        bilder,
        fehlend: 0,
        abgebrochen: true,
    };
    assert_eq!(t.los(Befehl::ExportAbbrechen), []);
    // Beim Warten läuft noch nichts, da ist sofort Schluss.
    t.los(nach.clone());
    let auftraege = t.los(Befehl::ExportAbbrechen);
    assert_eq!(auftraege, [Auftrag::Hinweis(abgebrochen(0))]);
    assert_eq!(t.0.export, None);
    let spaet = melden(&mut t, Meldung::ExportWartet { bereit: true });
    assert_eq!(spaet, [], "und nichts beginnt mehr");

    t.los(nach.clone());
    melden(&mut t, Meldung::ExportLaeuft(2));
    let auftraege = t.los(Befehl::ExportAbbrechen);
    assert_eq!(auftraege, [Auftrag::ExportAbbrechen]);
    assert!(t.0.export.as_ref().unwrap().bricht_ab);
    let auftraege = melden(&mut t, fertig(3, 0, true));
    assert_eq!(auftraege, [Auftrag::Hinweis(abgebrochen(3))]);

    t.los(nach);
    melden(&mut t, Meldung::ExportLaeuft(0));
    let gescheitert = Meldung::ExportFertig {
        bilder: 2,
        fehlend: 0,
        abgebrochen: false,
        fehler: Some("In E:\\ ist kein Platz mehr.".into()),
    };
    let auftraege = melden(&mut t, gescheitert);
    let erwartet = Hinweis::ExportGescheitert {
        grund: "In E:\\ ist kein Platz mehr.".into(),
        bilder: 2,
    };
    assert_eq!(hinweise(&auftraege), [&erwartet]);
    assert_eq!(t.0.export, None);
}

/// Verschwindet ein markiertes Bild aus der Anzeige, ist es nicht mehr markiert. Was dann noch
/// kommt, gilt nie stattdessen allen anderen.
#[test]
fn was_nicht_mehr_zu_sehen_ist_ist_auch_nicht_mehr_markiert() {
    type Weg = fn(&mut Test, &FotoId);
    let beheben: Weg = |t, bild| {
        let warum = vec![Grund::ZuKlein];
        let alle = t.gezeigte().into_iter().map(|f| (f, warum.clone()));
        let rest = alle.filter(|(f, _)| f != bild).collect();
        t.los(Befehl::Gemeldet(Meldung::BilderMitHinweis(rest)));
    };
    let hochkant: Weg = |t, bild| {
        t.los(Befehl::GrossZeigen(bild.clone()));
        t.los(Befehl::LageWechseln);
        t.los(Befehl::Schliessen);
    };
    let neu_gelesen: Weg = |t, bild| {
        let fotos = (0..4).map(|i| foto(MEER, i, i % 4 == 3));
        t.los(Befehl::Gemeldet(Meldung::OrdnerGelesen {
            ordner: MEER.into(),
            fotos: fotos.filter(|f| f.id != *bild).collect(),
            neu_fuer: None,
        }));
    };
    let entfernt_und_zurueck: Weg = |t, bild| {
        t.los(Befehl::BildEntfernen(bild.clone()));
        t.los(Befehl::Rueckgaengig);
    };
    for (nr, (filter, weg)) in [
        (Filter::MitHinweis, beheben),
        (Filter::Quer, hochkant),
        (Filter::Alle, neu_gelesen),
        (Filter::Alle, entfernt_und_zurueck),
    ]
    .into_iter()
    .enumerate()
    {
        for zwei in [false, true] {
            let mut t = Test::neu(4);
            let alle = t.gezeigte().into_iter();
            let warum = alle.map(|f| (f, vec![Grund::ZuKlein])).collect();
            t.los(Befehl::Gemeldet(Meldung::BilderMitHinweis(warum)));
            t.los(Befehl::FilterSetzen(filter));
            let gezeigt = t.gezeigte();
            t.los(Befehl::Markieren(gezeigt[0].clone()));
            if zwei {
                t.los(Befehl::Markieren(gezeigt[1].clone()));
            }
            weg(&mut t, &gezeigt[0]);
            // Ein Bild zu entfernen hebt alle Markierungen auf, wie bisher
            let bleibt = zwei && nr < 3;
            let erwartet: Vec<_> = gezeigt[1..2].iter().filter(|_| bleibt).cloned().collect();
            let markiert: Vec<_> = t.0.ansehen.markiert.iter().cloned().collect();
            assert_eq!(markiert, erwartet, "Weg {nr}");

            let auftraege = t.los(Befehl::Exportieren(Welche::Markierte));
            let exportiert = auftraege.iter().find_map(|a| match a {
                Auftrag::Exportieren(fotos) => Some(fotos.clone()),
                _ => None,
            });
            assert_eq!(exportiert.unwrap_or_default(), erwartet, "Weg {nr}");
            let vorher = t.ja();
            t.los(Befehl::BilderEntfernen(Welche::Markierte));
            assert_eq!(t.ja(), vorher - erwartet.len(), "Weg {nr}");
        }
    }
}
