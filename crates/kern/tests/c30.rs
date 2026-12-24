//! Horizont gerade richten und zurücknehmen, ohne Fenster (C30).
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

use chrono::{NaiveDate, NaiveDateTime};
use kern::{
    anwenden,
    auswahl::*,
    befehl::{Auftrag, Befehl, Hinweis, Meldung},
    einstellungen::Einstellungen,
    zustand::{FotoInfo, Werkzeug, Zeit, Zustand},
};

fn uhr() -> NaiveDateTime {
    let tag = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
    tag.and_hms_opt(18, 0, 0).unwrap()
}

struct Test {
    z: Zustand,
}

impl Test {
    /// Eine Auswahl mit vier Fotos, das erste liegt vorn.
    fn neu() -> Self {
        let jetzt = Zeit { ms: 0, uhr: uhr() };
        let einstellungen = Einstellungen {
            zielordner: "D:\\Bilderrahmen".into(),
            ..Einstellungen::default()
        };
        let mut t = Self {
            z: Zustand::neu(einstellungen, vec![], jetzt),
        };
        t.los(Befehl::NeueAuswahl);
        let neu_fuer = t.z.aktiv().map(|a| a.id.clone());
        let fotos = (0..4).map(|n| {
            let pfad = format!("D:\\Meer\\{n}.jpg");
            FotoInfo {
                id: FotoId::neu(&pfad, 1000 + n, 0),
                pfad: pfad.into(),
                name: format!("{n}"),
                breite: 3000,
                hoehe: 2000,
                zeit: uhr(),
                geaendert: 0,
                aufnahme_bekannt: false,
                aehnlich: None,
                verwackelt: false,
                vorschlag: None,
            }
        });
        t.los(Befehl::Gemeldet(Meldung::OrdnerGelesen {
            ordner: "D:\\Meer".into(),
            fotos: fotos.collect(),
            neu_fuer,
        }));
        t.los(Befehl::Starten);
        t
    }

    fn los(&mut self, befehl: Befehl) -> Vec<Auftrag> {
        let jetzt = Zeit {
            ms: self.z.jetzt.ms + 1000,
            uhr: uhr(),
        };
        anwenden(&mut self.z, befehl, jetzt)
    }

    fn hinweise(&mut self, befehl: Befehl) -> Vec<Hinweis> {
        let hinweis = |a| match a {
            Auftrag::Hinweis(h) => Some(h),
            _ => None,
        };
        self.los(befehl).into_iter().filter_map(hinweis).collect()
    }

    fn foto(&self) -> FotoId {
        self.z.aktuell().unwrap().clone()
    }

    fn b(&self) -> Bearbeitung {
        self.z.bearbeitung(self.z.aktiv().unwrap(), &self.foto())
    }

    fn gezogen(&mut self, neigung: f32) -> Vec<Hinweis> {
        self.los(Befehl::HorizontZeichnen(true));
        self.hinweise(Befehl::HorizontGezogen(neigung))
    }

    fn gefunden(&mut self, foto: FotoId, grad: Option<f32>) -> Vec<Hinweis> {
        self.hinweise(Befehl::Gemeldet(Meldung::HorizontGefunden { foto, grad }))
    }
}

#[test]
fn linie_dreht_auf_das_bisherige_und_beendet_das_zeichnen() {
    let mut t = Test::neu();
    let an = t.hinweise(Befehl::HorizontZeichnen(true));
    assert_eq!(an, [Hinweis::HorizontZeichnen]);
    assert!(t.z.horizont && t.z.werkzeug == Some(Werkzeug::Zuschnitt));
    assert_eq!(t.gezogen(5.0), [Hinweis::Begradigt(50)]);
    assert_eq!(t.b().begradigen, -5.0);
    assert!(!t.z.horizont);

    assert_eq!(t.gezogen(-3.04), [Hinweis::Begradigt(30)]);
    assert_eq!(t.b().begradigen, -2.0);
    // Weiter als 45 Grad geht es nicht
    assert_eq!(t.gezogen(44.0), [Hinweis::Begradigt(430)]);
    assert_eq!(t.b().begradigen, -45.0);

    // Ohne „Horizont zeichnen“ und mit Unsinn geschieht nichts
    t.los(Befehl::HorizontGezogen(-9.0));
    t.los(Befehl::HorizontZeichnen(true));
    t.los(Befehl::HorizontGezogen(f32::NAN));
    assert_eq!(t.b().begradigen, -45.0);
}

#[test]
fn waagerechte_linie_ist_kein_schritt() {
    let mut t = Test::neu();
    assert_eq!(t.gezogen(0.04), [Hinweis::SchonGerade]);
    assert!(!t.z.horizont && t.z.aktiv().unwrap().verlauf.is_empty());
}

#[test]
fn zeichnen_beendet_vorher() {
    let mut t = Test::neu();
    t.los(Befehl::WerkzeugOeffnen(Werkzeug::Zuschnitt));
    t.los(Befehl::VorherZeigen(true));
    t.los(Befehl::HorizontZeichnen(true));
    assert!(t.z.horizont && !t.z.original);
}

#[test]
fn von_allein_gilt_der_vorschlag_statt_des_bisherigen() {
    let mut t = Test::neu();
    t.los(Befehl::BegradigenSetzen(2.0));
    let foto = t.foto();
    let suchen = t.los(Befehl::HorizontFinden);
    assert!(suchen.contains(&Auftrag::HorizontSuchen(foto.clone())));
    let gefunden = t.gefunden(foto.clone(), Some(-3.5));
    assert_eq!(gefunden, [Hinweis::Begradigt(55)]);
    assert_eq!(t.b().begradigen, -3.5);
    // Noch einmal: Es ist schon gerade. Nichts gefunden: freundlich sagen, nichts ändern
    let nochmal = t.gefunden(foto.clone(), Some(-3.5));
    assert_eq!(nochmal, [Hinweis::SchonGerade]);
    assert_eq!(t.gefunden(foto.clone(), None), [Hinweis::KeinHorizont]);
    assert_eq!(t.b().begradigen, -3.5);

    // Ist inzwischen ein anderes Foto dran, bleibt alles, wie es ist
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    assert_eq!(t.gefunden(foto.clone(), Some(7.0)), []);
    let a = t.z.aktiv().unwrap();
    assert_eq!(t.z.bearbeitung(a, &foto).begradigen, -3.5);
}

#[test]
fn beides_laesst_sich_zuruecknehmen() {
    let mut t = Test::neu();
    let foto = t.foto();
    t.gezogen(5.0);
    t.gefunden(foto.clone(), Some(-3.0));
    t.los(Befehl::Rueckgaengig);
    assert_eq!(t.b().begradigen, -5.0);
    // Das Werkzeug bleibt offen, und das Foto gilt wieder als unbearbeitet
    assert_eq!(t.z.werkzeug, Some(Werkzeug::Zuschnitt));
    t.los(Befehl::Rueckgaengig);
    assert_eq!(t.b().begradigen, 0.0);
    assert!(t.z.aktiv().unwrap().fotos.is_empty());
    assert_eq!(
        t.hinweise(Befehl::Rueckgaengig),
        [Hinweis::NichtsRueckgaengig]
    );
}

#[test]
fn zuruecknehmen_laesst_spaetere_aenderungen_stehen() {
    let mut t = Test::neu();
    t.los(Befehl::BegradigenSetzen(1.5));
    t.gezogen(5.0);
    t.los(Befehl::ZoomSetzen(2.0));
    t.los(Befehl::Rueckgaengig);
    assert_eq!((t.b().begradigen, t.b().zoom), (1.5, 2.0));
}

#[test]
fn zuruecknehmen_fuehrt_zum_foto_und_erneuert_sein_fertiges_bild() {
    let mut t = Test::neu();
    let foto = t.foto();
    t.gezogen(5.0);
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    assert_ne!(t.foto(), foto);
    // Erst die Entscheidung, dann das Begradigen
    t.los(Befehl::Rueckgaengig);
    assert_eq!((t.foto(), t.b().begradigen), (foto.clone(), -5.0));
    t.los(Befehl::Rueckgaengig);
    assert_eq!(t.b().begradigen, 0.0);

    // Ein Ja bleibt ein Ja, auch wenn inzwischen ein anderes Foto vorn liegt
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.los(Befehl::FotoZeigen(foto.clone()));
    t.gezogen(5.0);
    let anderes = t.z.fotos(t.z.aktiv().unwrap())[2].id.clone();
    t.los(Befehl::FotoZeigen(anderes));
    let auftraege = t.los(Befehl::Rueckgaengig);
    assert_eq!((t.foto(), t.b().begradigen), (foto.clone(), 0.0));
    let a = t.z.aktiv().unwrap();
    assert_eq!(a.entscheidung(&foto), Some(Entscheidung::Ja));
    assert!(auftraege.contains(&Auftrag::Abgleichen(a.id.clone())));
}

/// Der Schritt übersteht das Sichern, also auch einen Neustart.
#[test]
fn schritt_laesst_sich_sichern() {
    let mut t = Test::neu();
    t.gezogen(5.0);
    let verlauf = &t.z.aktiv().unwrap().verlauf;
    let text = serde_json::to_string(verlauf).unwrap();
    let gelesen: Vec<kern::verlauf::Schritt> = serde_json::from_str(&text).unwrap();
    assert_eq!(&gelesen, verlauf);
}
