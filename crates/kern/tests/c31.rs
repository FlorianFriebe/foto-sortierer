//! Licht übertragen, „Vorher“ und Zurücksetzen, ohne Fenster (C31).
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

use std::collections::HashMap;

use chrono::{Duration, NaiveDate, NaiveDateTime};
use kern::{
    anwenden,
    auswahl::*,
    befehl::{Auftrag, Befehl, Hinweis, Meldung},
    einstellungen::Einstellungen,
    verlauf::Schritt,
    zustand::{FotoInfo, Werkzeug, Zeit, Zustand},
};

fn uhr() -> NaiveDateTime {
    let tag = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
    tag.and_hms_opt(18, 0, 0).unwrap()
}

struct Test {
    z: Zustand,
    ms: u64,
}

const LICHT: Licht = Licht {
    automatisch: true,
    hell: 20,
    kontrast: -10,
    waerme: 5,
    saettigung: 30,
};

impl Test {
    /// „Meer“ mit sechs Fotos, 2 bis 4 sind sich ähnlich, und „Berge“ mit dreien.
    fn neu() -> Self {
        let jetzt = Zeit { ms: 0, uhr: uhr() };
        let mut t = Self {
            z: Zustand::neu(Einstellungen::default(), vec![], jetzt),
            ms: 0,
        };
        t.los(Befehl::NeueAuswahl);
        for (ordner, anzahl) in [("D:\\Meer", 6), ("D:\\Berge", 3)] {
            let neu_fuer = t.z.aktiv().map(|a| a.id.clone());
            t.los(Befehl::Gemeldet(Meldung::OrdnerGelesen {
                ordner: ordner.into(),
                fotos: (0..anzahl).map(|n| foto(ordner, n)).collect(),
                neu_fuer,
            }));
        }
        t.los(Befehl::ZielordnerSetzen("D:\\Fertig".into()));
        t.los(Befehl::Starten);
        t
    }

    fn los(&mut self, befehl: Befehl) -> Vec<Auftrag> {
        self.ms += 1000;
        let uhr = uhr() + Duration::milliseconds(self.ms as i64);
        anwenden(&mut self.z, befehl, Zeit { ms: self.ms, uhr })
    }

    fn a(&self) -> &Auswahl {
        self.z.aktiv().unwrap()
    }

    fn b(&self, ordner: &str, n: u32) -> Bearbeitung {
        self.z.bearbeitung(self.a(), &foto(ordner, n).id)
    }

    /// Alles, was eine Bearbeitung ändern kann. Die Zeit läuft immer weiter.
    fn stand(&self) -> (HashMap<FotoId, FotoStand>, Vec<Schritt>) {
        let a = self.a();
        (a.fotos.clone().into_iter().collect(), a.verlauf.clone())
    }

    fn zeigen(&mut self, ordner: &str, n: u32) {
        self.los(Befehl::FotoZeigen(foto(ordner, n).id));
        assert_eq!(self.z.aktuell(), Some(&foto(ordner, n).id));
    }

    /// Bearbeitet das aktuelle Foto in allem, was sich übertragen lässt, und in manchem anderen.
    fn bearbeiten(&mut self) {
        self.los(Befehl::WerkzeugOeffnen(Werkzeug::Zuschnitt));
        self.los(Befehl::LageWechseln);
        self.los(Befehl::BegradigenSetzen(3.0));
        self.los(Befehl::WerkzeugOeffnen(Werkzeug::Anpassen));
        self.los(Befehl::LichtSetzen(LICHT));
    }
}

fn foto(ordner: &str, n: u32) -> FotoInfo {
    let pfad = format!("{ordner}\\IMG_{n}.jpg");
    FotoInfo {
        id: FotoId::neu(&pfad, 1000 + u64::from(n), 0),
        pfad: pfad.into(),
        name: format!("IMG_{n}"),
        breite: 3000,
        hoehe: 2000,
        zeit: uhr() - Duration::days(400 - i64::from(n) * 30),
        aufnahme_bekannt: true,
        geaendert: 0,
        aehnlich: (ordner == "D:\\Meer" && (2..5).contains(&n)).then_some(1),
        verwackelt: false,
        vorschlag: None,
    }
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

fn abgleiche(auftraege: &[Auftrag]) -> usize {
    let ist = |a: &&Auftrag| matches!(a, Auftrag::Abgleichen(_));
    auftraege.iter().filter(ist).count()
}

#[test]
fn auf_aehnliche_uebertragen_ist_ein_schritt() {
    let mut t = Test::neu();
    // Ein ähnliches Foto ist schon behalten und selbst bearbeitet
    t.zeigen("D:\\Meer", 2);
    t.los(Befehl::LichtSetzen(Licht {
        hell: -7,
        ..Licht::default()
    }));
    t.los(Befehl::Drehen(1));
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.zeigen("D:\\Meer", 3);
    t.bearbeiten();
    let vorher = t.a().clone();
    let von = t.b("D:\\Meer", 3);
    assert_ne!(von.begradigen, 0.0);
    let eigenes = t.b("D:\\Meer", 2);

    let auftraege = t.los(Befehl::AufAehnlicheUebertragen);
    assert_eq!(hinweise(&auftraege), [&Hinweis::Uebertragen(2)]);
    assert_eq!(abgleiche(&auftraege), 1, "fertige Bilder folgen, einmal");
    assert_eq!(t.a().verlauf.len(), vorher.verlauf.len() + 1);
    assert!(matches!(
        t.a().verlauf.last(),
        Some(Schritt::Uebertragen { .. })
    ));
    for n in [2, 4] {
        let b = t.b("D:\\Meer", n);
        assert_eq!(b.licht, LICHT);
        assert_eq!(
            (b.begradigen, b.lage, b.form, b.zoom, b.mitte),
            (von.begradigen, von.lage, von.form, von.zoom, von.mitte)
        );
    }
    // Die Drehung gehört zum einzelnen Foto, die Entscheidungen auch
    assert_eq!(t.b("D:\\Meer", 2).drehung, eigenes.drehung);
    assert_eq!(t.a().entscheidung(&foto("D:\\Meer", 4).id), None);
    for n in [0, 1, 5] {
        assert_eq!(t.b("D:\\Meer", n), Bearbeitung::default());
    }

    let auftraege = t.los(Befehl::Rueckgaengig);
    assert_eq!(abgleiche(&auftraege), 1, "fertige Bilder gehen mit zurück");
    assert_eq!(t.a().fotos, vorher.fotos);
    assert_eq!(t.a().verlauf, vorher.verlauf);
}

#[test]
fn licht_auf_den_ordner_ist_ein_schritt_und_laesst_den_zuschnitt() {
    let mut t = Test::neu();
    t.zeigen("D:\\Meer", 1);
    t.los(Befehl::WerkzeugOeffnen(Werkzeug::Zuschnitt));
    t.los(Befehl::BegradigenSetzen(-4.0));
    let zuschnitt = t.b("D:\\Meer", 1);
    t.zeigen("D:\\Meer", 0);
    t.bearbeiten();
    let vorher = t.a().clone();

    let auftraege = t.los(Befehl::LichtAufOrdner);
    let hinweis = Hinweis::LichtFuerOrdner {
        fotos: 5,
        ordner: "Meer".into(),
    };
    assert_eq!(hinweise(&auftraege), [&hinweis]);
    assert_eq!(abgleiche(&auftraege), 1);
    assert_eq!(t.a().verlauf.len(), vorher.verlauf.len() + 1);
    let soll = Bearbeitung {
        licht: LICHT,
        ..zuschnitt
    };
    assert_eq!(t.b("D:\\Meer", 1), soll);
    for n in 2..6 {
        let soll = Bearbeitung {
            licht: LICHT,
            ..Bearbeitung::default()
        };
        assert_eq!(t.b("D:\\Meer", n), soll);
    }
    for n in 0..3 {
        assert_eq!(
            t.b("D:\\Berge", n),
            Bearbeitung::default(),
            "anderer Ordner"
        );
    }

    assert_eq!(abgleiche(&t.los(Befehl::Rueckgaengig)), 1);
    assert_eq!(t.a().fotos, vorher.fotos);
}

#[test]
fn ohne_aehnliche_fotos_aendert_sich_nichts() {
    let mut t = Test::neu();
    t.zeigen("D:\\Meer", 0);
    t.bearbeiten();
    let vorher = t.stand();
    let auftraege = t.los(Befehl::AufAehnlicheUebertragen);
    assert_eq!(hinweise(&auftraege), [&Hinweis::KeineAehnlichen]);
    assert_eq!(t.stand(), vorher);
}

#[test]
fn vorher_aendert_nie_die_bearbeitung() {
    let mut t = Test::neu();
    t.zeigen("D:\\Meer", 3);
    t.bearbeiten();
    let vorher = t.stand();
    for an in [true, false, true] {
        let auftraege = t.los(Befehl::VorherZeigen(an));
        assert_eq!(t.z.original, an);
        assert_eq!(t.stand(), vorher);
        assert_eq!(abgleiche(&auftraege), 0);
    }
    // Übertragen gilt für das Bearbeitete, auch wenn gerade „Vorher“ zu sehen ist
    t.los(Befehl::AufAehnlicheUebertragen);
    assert_eq!(t.b("D:\\Meer", 4).licht, LICHT);
}

#[test]
fn zuruecksetzen_laesst_den_zuschnitt_und_automatisch_die_regler() {
    let mut t = Test::neu();
    t.zeigen("D:\\Meer", 3);
    t.bearbeiten();
    let auftraege = t.los(Befehl::AutomatischUmschalten);
    assert_eq!(hinweise(&auftraege), [&Hinweis::Automatisch(false)]);
    let ohne = Licht {
        automatisch: false,
        ..LICHT
    };
    assert_eq!(t.b("D:\\Meer", 3).licht, ohne);
    let auftraege = t.los(Befehl::AutomatischUmschalten);
    assert_eq!(hinweise(&auftraege), [&Hinweis::Automatisch(true)]);

    let vorher = t.b("D:\\Meer", 3);
    t.los(Befehl::Zuruecksetzen);
    let soll = Bearbeitung {
        licht: Licht::default(),
        ..vorher
    };
    assert_eq!(t.b("D:\\Meer", 3), soll);
}

// ---------- Zurücksetzen zurücknehmen (H4) ----------

/// Der Ausschnitt eines Fotos, mit allem, was 0 zurücksetzt.
fn zuschneiden(t: &mut Test) {
    t.los(Befehl::Drehen(1));
    t.los(Befehl::FormSetzen(Some([16.0, 9.0])));
    t.los(Befehl::ZoomSetzen(2.5));
    t.los(Befehl::MitteSetzen([0.2, 0.7]));
    t.los(Befehl::BegradigenSetzen(3.0));
}

/// Vorher ging Rückgängig zum Ja des vorigen Fotos, und der alte Ausschnitt war verloren.
#[test]
fn zuruecksetzen_laesst_sich_genau_zuruecknehmen() {
    for (offen, licht) in [
        (None, false),
        (Some(Werkzeug::Zuschnitt), false),
        // Wie beim Vorgänger und im Prototyp gilt 0 auch beim Text dem Ausschnitt
        (Some(Werkzeug::Text), false),
        (Some(Werkzeug::Anpassen), true),
    ] {
        let mut t = Test::neu();
        t.zeigen("D:\\Meer", 0);
        t.los(Befehl::Entscheiden(Entscheidung::Ja));
        t.zeigen("D:\\Meer", 1);
        zuschneiden(&mut t);
        t.los(Befehl::LichtSetzen(LICHT));
        t.los(Befehl::NotizSetzen("Oma".into()));
        if let Some(werkzeug) = offen {
            t.los(Befehl::WerkzeugOeffnen(werkzeug));
        }
        let vorher = t.stand();
        let alt = t.b("D:\\Meer", 1);

        t.los(Befehl::Zuruecksetzen);
        let soll = if licht {
            Bearbeitung {
                licht: Licht::default(),
                ..alt.clone()
            }
        } else {
            Bearbeitung {
                licht: LICHT,
                notiz: "Oma".into(),
                ..Bearbeitung::default()
            }
        };
        assert_eq!(t.b("D:\\Meer", 1), soll, "{offen:?}");
        // Ein zweites Mal ändert nichts und ist auch kein Schritt
        let schritte = t.a().verlauf.len();
        t.los(Befehl::Zuruecksetzen);
        assert_eq!(t.a().verlauf.len(), schritte);

        t.los(Befehl::Rueckgaengig);
        assert_eq!(t.stand(), vorher, "{offen:?}");
        assert_eq!(t.z.aktuell(), Some(&foto("D:\\Meer", 1).id));
        assert_eq!(t.z.werkzeug, offen, "die Leiste bleibt, wie sie ist");
        // Erst das nächste Rückgängig gehört dem vorigen Foto
        t.los(Befehl::Rueckgaengig);
        assert_eq!(t.z.aktuell(), Some(&foto("D:\\Meer", 0).id));
    }
}

#[test]
fn zuruecksetzen_an_einem_unberuehrten_foto_ist_kein_schritt() {
    let mut t = Test::neu();
    for werkzeug in [Werkzeug::Zuschnitt, Werkzeug::Anpassen] {
        t.los(Befehl::WerkzeugOeffnen(werkzeug));
        t.los(Befehl::Zuruecksetzen);
    }
    assert!(t.a().verlauf.is_empty() && t.a().fotos.is_empty());
}

/// Vorher lag der Ausschnitt danach in der Mitte, und ein Gesicht oben war angeschnitten.
#[test]
fn zuruecksetzen_bringt_den_vorschlag_wieder() {
    let mut t = Test::neu();
    let info = mit_vorschlag("D:\\Meer", 0, (3000, 3000), [0.5, 0.2]);
    nachladen(&mut t, vec![info]);
    t.zeigen("D:\\Meer", 0);
    let anfang = t.b("D:\\Meer", 0);
    assert_eq!(anfang.mitte, [0.5, 0.2]);
    t.los(Befehl::Zuruecksetzen);
    assert!(t.a().verlauf.is_empty(), "es gibt nichts zurückzusetzen");

    zuschneiden(&mut t);
    let eigenes = t.b("D:\\Meer", 0);
    t.los(Befehl::Zuruecksetzen);
    assert_eq!(t.b("D:\\Meer", 0), anfang);
    // Kommt später ein anderer Vorschlag, gilt der. Es ist wieder wie am Anfang.
    let info = mit_vorschlag("D:\\Meer", 0, (3000, 3000), [0.5, 0.3]);
    nachladen(&mut t, vec![info]);
    assert_eq!(t.b("D:\\Meer", 0).mitte, [0.5, 0.3]);
    t.los(Befehl::Rueckgaengig);
    assert_eq!(t.b("D:\\Meer", 0), eigenes);
}

/// Was behalten ist, bleibt, wie es zu sehen war, auch wenn noch ein anderer Vorschlag kommt.
#[test]
fn zurueckgesetztes_behaltenes_foto_haelt_seinen_vorschlag_fest() {
    let mut t = Test::neu();
    let info = |mitte| mit_vorschlag("D:\\Meer", 0, (3000, 3000), mitte);
    nachladen(&mut t, vec![info([0.5, 0.2])]);
    t.zeigen("D:\\Meer", 0);
    zuschneiden(&mut t);
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.zeigen("D:\\Meer", 0);
    let vorher = t.stand();
    assert_eq!(abgleiche(&t.los(Befehl::Zuruecksetzen)), 1);
    assert_eq!(t.b("D:\\Meer", 0).mitte, [0.5, 0.2]);
    nachladen(&mut t, vec![info([0.5, 0.3])]);
    t.los(Befehl::RandFuerNeue(Rand::Schwarz));
    let b = t.b("D:\\Meer", 0);
    assert_eq!((b.mitte, b.rand), ([0.5, 0.2], Rand::default()));
    t.los(Befehl::Rueckgaengig);
    assert_eq!(t.stand(), vorher);
}

/// Der eigene Rand gehört wie im Prototyp nicht dazu. Der Vorschlag gilt trotzdem.
#[test]
fn zuruecksetzen_laesst_den_eigenen_rand() {
    let mut t = Test::neu();
    let info = mit_vorschlag("D:\\Meer", 0, (3000, 3000), [0.5, 0.2]);
    nachladen(&mut t, vec![info]);
    t.zeigen("D:\\Meer", 0);
    t.los(Befehl::GanzUmschalten);
    t.los(Befehl::RandSetzen(Rand::Schwarz));
    t.los(Befehl::MitteSetzen([0.9; 2]));
    t.los(Befehl::Zuruecksetzen);
    let b = t.b("D:\\Meer", 0);
    let soll = (Lage::Quer, [0.5, 0.2], Rand::Schwarz);
    assert_eq!((b.lage, b.mitte, b.rand), soll);
}

#[test]
fn was_nach_dem_zuruecksetzen_kam_bleibt() {
    let mut t = Test::neu();
    t.los(Befehl::RandFuerNeue(Rand::Schwarz));
    t.zeigen("D:\\Meer", 1);
    zuschneiden(&mut t);
    let alt = t.b("D:\\Meer", 1);
    t.los(Befehl::Zuruecksetzen);
    t.los(Befehl::LichtSetzen(LICHT));
    t.los(Befehl::NotizSetzen("Oma".into()));
    t.los(Befehl::Rueckgaengig);
    let soll = Bearbeitung {
        licht: LICHT,
        notiz: "Oma".into(),
        ..alt.clone()
    };
    assert_eq!(t.b("D:\\Meer", 1), soll);

    t.los(Befehl::WerkzeugOeffnen(Werkzeug::Anpassen));
    t.los(Befehl::Zuruecksetzen);
    t.los(Befehl::ZoomSetzen(4.0));
    t.los(Befehl::Rueckgaengig);
    assert_eq!(t.b("D:\\Meer", 1), Bearbeitung { zoom: 4.0, ..soll });
}

/// Das fertige Bild folgt, und ein anderes Foto vorn stört nicht. Der Schritt übersteht einen
/// Neustart.
#[test]
fn zuruecknehmen_an_einem_behaltenen_foto() {
    let mut t = Test::neu();
    t.zeigen("D:\\Meer", 1);
    zuschneiden(&mut t);
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.zeigen("D:\\Meer", 1);
    let vorher = t.stand();
    assert_eq!(abgleiche(&t.los(Befehl::Zuruecksetzen)), 1);

    let gesichert = serde_json::to_string(t.a()).unwrap();
    let geladen: Auswahl = serde_json::from_str(&gesichert).unwrap();
    assert_eq!(geladen.verlauf, t.a().verlauf);

    t.zeigen("D:\\Meer", 5);
    assert_eq!(abgleiche(&t.los(Befehl::Rueckgaengig)), 1);
    assert_eq!(t.stand(), vorher);
    assert_eq!(t.z.aktuell(), Some(&foto("D:\\Meer", 1).id));
}

// ---------- „Vorher“ (H4) ----------

/// Solange „Vorher“ das ganze Foto zeigt, wäre eine Änderung am Ausschnitt nicht zu sehen.
#[test]
fn wer_den_ausschnitt_aendert_beendet_vorher() {
    let aenderungen = [
        Befehl::MitteSetzen([0.3, 0.6]),
        Befehl::ZoomSetzen(3.0),
        Befehl::ZoomMal(1.15),
        Befehl::BegradigenSetzen(5.0),
        Befehl::Drehen(1),
        Befehl::LageWechseln,
        Befehl::GanzUmschalten,
        Befehl::FormSetzen(Some([1.0, 1.0])),
        Befehl::Zuruecksetzen,
    ];
    for werkzeug in [None, Some(Werkzeug::Zuschnitt), Some(Werkzeug::Text)] {
        for befehl in &aenderungen {
            let mut t = Test::neu();
            t.los(Befehl::ZoomSetzen(2.0));
            if let Some(werkzeug) = werkzeug {
                t.los(Befehl::WerkzeugOeffnen(werkzeug));
            }
            t.los(Befehl::VorherZeigen(true));
            let vorher = t.stand();
            t.los(befehl.clone());
            assert_ne!(t.stand(), vorher, "wirkt gleich: {befehl:?}");
            assert!(!t.z.original, "{befehl:?} bei {werkzeug:?}");
        }
    }
    // Rückgängig kann ihn genauso ändern
    let mut t = Test::neu();
    t.los(Befehl::ZoomSetzen(2.0));
    t.los(Befehl::Zuruecksetzen);
    t.los(Befehl::VorherZeigen(true));
    t.los(Befehl::Rueckgaengig);
    assert!(!t.z.original);
}

/// Beim Anpassen zeigt „Vorher“ nur andere Farben, der Ausschnitt ist dort zu sehen.
#[test]
fn vorher_bleibt_wo_der_ausschnitt_zu_sehen_ist() {
    let mut t = Test::neu();
    t.los(Befehl::WerkzeugOeffnen(Werkzeug::Anpassen));
    t.los(Befehl::VorherZeigen(true));
    t.los(Befehl::Drehen(1));
    assert!(t.z.original);
    t.los(Befehl::WerkzeugOeffnen(Werkzeug::Zuschnitt));
    t.los(Befehl::VorherZeigen(true));
    // Am Anschlag ändert sich nichts, dann bleibt auch „Vorher“
    t.los(Befehl::ZoomSetzen(1.0));
    t.los(Befehl::LichtSetzen(LICHT));
    assert!(t.z.original);
}

#[test]
fn esc_beendet_vorher_als_eigene_stufe() {
    for werkzeug in [None, Some(Werkzeug::Zuschnitt), Some(Werkzeug::Anpassen)] {
        let mut t = Test::neu();
        t.los(Befehl::Vollansicht(true));
        if let Some(werkzeug) = werkzeug {
            t.los(Befehl::WerkzeugOeffnen(werkzeug));
        }
        t.los(Befehl::VorherZeigen(true));
        let stufen = |t: &Test| (t.z.original, t.z.werkzeug, t.z.vollansicht);
        t.los(Befehl::Schliessen);
        assert_eq!(stufen(&t), (false, werkzeug, true));
        if werkzeug.is_some() {
            t.los(Befehl::Schliessen);
            assert_eq!(stufen(&t), (false, None, true));
        }
        t.los(Befehl::Schliessen);
        assert_eq!(stufen(&t), (false, None, false));
    }
}

/// Meldet Maße und Vorschlag nach, wie es das Laden im Hintergrund tut.
fn nachladen(t: &mut Test, infos: Vec<FotoInfo>) {
    t.los(Befehl::Gemeldet(Meldung::FotosAusgewertet(infos)));
}

fn mit_vorschlag(ordner: &str, n: u32, (breite, hoehe): (u32, u32), mitte: [f32; 2]) -> FotoInfo {
    FotoInfo {
        breite,
        hoehe,
        vorschlag: Some(kern::zustand::Vorschlag::neu(&Rahmen::default(), mitte)),
        ..foto(ordner, n)
    }
}

/// „Meer“ wie sonst, aber von Foto 1 bis 5 sind noch nicht einmal die Maße bekannt.
fn ungeladen() -> Test {
    let mut t = Test::neu();
    for info in t.z.bestand.values_mut().flatten() {
        if info.name != "IMG_0" {
            (info.breite, info.hoehe) = (0, 0);
        }
    }
    t
}

/// Übertragenes Licht darf nicht festlegen, wie die anderen Fotos zugeschnitten sind. Ihr
/// Vorschlag kommt oft erst danach.
#[test]
fn licht_auf_den_ordner_laesst_den_vorschlag_noch_nicht_geladener_fotos() {
    let mut t = ungeladen();
    // Foto 1 ist schon behalten, bevor es geladen ist
    t.zeigen("D:\\Meer", 1);
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.zeigen("D:\\Meer", 0);
    t.los(Befehl::LichtSetzen(LICHT));
    t.los(Befehl::LichtAufOrdner);
    // Foto 2 wird erst nach dem Übertragen behalten
    t.zeigen("D:\\Meer", 2);
    t.los(Befehl::Entscheiden(Entscheidung::Ja));

    let hoch = |n| mit_vorschlag("D:\\Meer", n, (2000, 3000), [0.5, 0.2]);
    nachladen(&mut t, (1..5).map(hoch).collect());
    let quer = mit_vorschlag("D:\\Meer", 5, (3000, 2000), [0.7, 0.5]);
    nachladen(&mut t, vec![quer]);
    for n in 1..6 {
        let b = t.b("D:\\Meer", n);
        let (lage, mitte) = match n {
            5 => (Lage::Quer, [0.7, 0.5]),
            _ => (Lage::Hochkant, [0.5, 0.2]),
        };
        assert_eq!(b.licht, LICHT, "Foto {n}");
        assert_eq!((b.lage, b.mitte), (lage, mitte), "Foto {n}");
    }
}

/// Dasselbe für das Foto selbst: Licht und Notiz sind kein Zuschnitt.
#[test]
fn licht_und_notiz_legen_den_ausschnitt_nicht_fest() {
    let mut t = ungeladen();
    t.zeigen("D:\\Meer", 5);
    t.los(Befehl::LichtSetzen(LICHT));
    t.los(Befehl::NotizSetzen("Oma".into()));
    let info = mit_vorschlag("D:\\Meer", 5, (2000, 3000), [0.5, 0.2]);
    nachladen(&mut t, vec![info]);
    let b = t.b("D:\\Meer", 5);
    assert_eq!((b.licht, b.notiz.as_str()), (LICHT, "Oma"));
    assert_eq!((b.lage, b.mitte), (Lage::Hochkant, [0.5, 0.2]));

    // Ab dem ersten eigenen Zuschnitt bleibt, was eingestellt ist
    t.los(Befehl::WerkzeugOeffnen(Werkzeug::Zuschnitt));
    t.los(Befehl::ZoomSetzen(2.0));
    let eigen = t.b("D:\\Meer", 5);
    let info = mit_vorschlag("D:\\Meer", 5, (2000, 3000), [0.5, 0.8]);
    nachladen(&mut t, vec![info]);
    assert_eq!(t.b("D:\\Meer", 5), eigen);
}

/// Ist nur das Licht geändert, gibt es keinen Zuschnitt zu übertragen.
#[test]
fn auf_aehnliche_nur_mit_licht_laesst_jedem_seinen_vorschlag() {
    let mut t = ungeladen();
    let info = |n| mit_vorschlag("D:\\Meer", n, (3000, 2000), [0.1 * n as f32, 0.5]);
    nachladen(&mut t, vec![info(3)]);
    t.zeigen("D:\\Meer", 3);
    t.los(Befehl::LichtSetzen(LICHT));
    t.los(Befehl::AufAehnlicheUebertragen);
    nachladen(&mut t, vec![info(2), info(4)]);
    for n in [2, 3, 4] {
        let b = t.b("D:\\Meer", n);
        assert_eq!((b.licht, b.mitte), (LICHT, [0.1 * n as f32, 0.5]));
    }
}

/// „Ganz“ zeigt Rand, also gehört er zum übertragenen Zuschnitt.
#[test]
fn auf_aehnliche_nimmt_bei_ganz_den_rand_mit() {
    let mut t = Test::neu();
    t.zeigen("D:\\Meer", 3);
    t.los(Befehl::WerkzeugOeffnen(Werkzeug::Zuschnitt));
    t.los(Befehl::LageSetzen(Lage::Ganz));
    t.los(Befehl::RandSetzen(Rand::Schwarz));
    t.los(Befehl::AufAehnlicheUebertragen);
    for n in [2, 3, 4] {
        let b = t.b("D:\\Meer", n);
        assert_eq!((b.lage, b.rand), (Lage::Ganz, Rand::Schwarz), "Foto {n}");
    }
}

/// Zurück nimmt nur, was das Übertragen gebracht hat. Was danach eingestellt wurde, bleibt.
#[test]
fn zurueck_nach_dem_uebertragen_laesst_spaeteres_stehen() {
    for befehl in [Befehl::AufAehnlicheUebertragen, Befehl::LichtAufOrdner] {
        let mut t = Test::neu();
        t.zeigen("D:\\Meer", 3);
        t.los(Befehl::LichtSetzen(LICHT));
        let schritte = t.a().verlauf.len();
        t.los(befehl.clone());
        t.los(Befehl::Entscheiden(Entscheidung::Ja));

        t.zeigen("D:\\Meer", 2);
        t.los(Befehl::NotizSetzen("Oma".into()));
        t.los(Befehl::WerkzeugOeffnen(Werkzeug::Zuschnitt));
        t.los(Befehl::ZoomSetzen(2.0));
        t.los(Befehl::WerkzeugOeffnen(Werkzeug::Anpassen));
        t.los(Befehl::LichtSetzen(Licht { hell: 33, ..LICHT }));
        t.los(Befehl::Entscheiden(Entscheidung::Ja));

        while t.a().verlauf.len() > schritte {
            t.los(Befehl::Rueckgaengig);
        }
        let b = t.b("D:\\Meer", 2);
        assert_eq!((b.notiz.as_str(), b.zoom), ("Oma", 2.0), "{befehl:?}");
        let nur_hell = Licht {
            hell: 33,
            ..Licht::default()
        };
        assert_eq!(b.licht, nur_hell, "nur Helligkeit ist selbst eingestellt");
        assert_eq!(t.b("D:\\Meer", 4), Bearbeitung::default());
        assert_eq!(t.b("D:\\Meer", 3).licht, LICHT);
    }
}

/// Mit Zuschnitt: Unverändertes geht zurück, ein danach eigener Ausschnitt bleibt.
#[test]
fn zurueck_nimmt_den_uebertragenen_zuschnitt_nur_unveraendert() {
    let mut t = Test::neu();
    t.zeigen("D:\\Meer", 3);
    t.bearbeiten();
    let schritte = t.a().verlauf.len();
    t.los(Befehl::AufAehnlicheUebertragen);
    t.zeigen("D:\\Meer", 2);
    t.los(Befehl::NotizSetzen("Oma".into()));
    t.zeigen("D:\\Meer", 4);
    t.los(Befehl::WerkzeugOeffnen(Werkzeug::Zuschnitt));
    t.los(Befehl::ZoomSetzen(2.0));
    let eigen = t.b("D:\\Meer", 4);
    while t.a().verlauf.len() > schritte {
        t.los(Befehl::Rueckgaengig);
    }
    let nur_notiz = Bearbeitung {
        notiz: "Oma".into(),
        ..Bearbeitung::default()
    };
    assert_eq!(t.b("D:\\Meer", 2), nur_notiz);
    let ohne_licht = Bearbeitung {
        licht: Licht::default(),
        ..eigen
    };
    assert_eq!(t.b("D:\\Meer", 4), ohne_licht);
}

/// Gespeicherte Stände von früher nennen nicht, was übertragen wurde. Notizen bleiben trotzdem.
#[test]
fn zurueck_geht_auch_mit_einem_aelteren_stand() {
    let mut t = Test::neu();
    t.zeigen("D:\\Meer", 3);
    t.bearbeiten();
    let schritte = t.a().verlauf.len();
    t.los(Befehl::AufAehnlicheUebertragen);
    t.zeigen("D:\\Meer", 2);
    t.los(Befehl::NotizSetzen("Oma".into()));

    let mut alt = serde_json::to_value(&t.a().verlauf).unwrap();
    for schritt in alt.as_array_mut().unwrap() {
        for inhalt in schritt.as_object_mut().unwrap().values_mut() {
            inhalt.as_object_mut().map(|i| i.remove("werte"));
        }
    }
    t.z.auswahlen[0].verlauf = serde_json::from_value(alt).unwrap();
    while t.a().verlauf.len() > schritte {
        t.los(Befehl::Rueckgaengig);
    }
    let nur_notiz = Bearbeitung {
        notiz: "Oma".into(),
        ..Bearbeitung::default()
    };
    assert_eq!(t.b("D:\\Meer", 2), nur_notiz);
    assert_eq!(t.b("D:\\Meer", 4), Bearbeitung::default());
}
