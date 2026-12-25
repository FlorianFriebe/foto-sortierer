//! Updates, Absturz und Problem melden (E44), soweit es `kern` betrifft.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

use chrono::{Days, NaiveDate};
use kern::{
    anwenden,
    befehl::{Auftrag, Befehl, Hinweis, Meldung},
    einstellungen::Einstellungen,
    version::Version,
    zustand::{Bereich, Update, Zeit, Zustand},
};

struct Test {
    z: Zustand,
    tag: NaiveDate,
}

fn v(text: &str) -> Version {
    Version::lesen(text).unwrap()
}

impl Test {
    fn neu(einstellungen: Einstellungen, tag: NaiveDate) -> Self {
        let uhr = tag.and_hms_opt(9, 0, 0).unwrap();
        let z = Zustand::neu(einstellungen, vec![], Zeit { ms: 0, uhr });
        Self { z, tag }
    }

    fn frisch() -> Self {
        let tag = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
        Self::neu(Einstellungen::default(), tag)
    }

    /// Beendet und öffnet das Programm so viele Tage später. Einstellungen gehen durch die Datei.
    fn nach_tagen(self, tage: u64) -> Self {
        let json = serde_json::to_string(&self.z.einstellungen).unwrap();
        let geladen = serde_json::from_str(&json).unwrap();
        Self::neu(geladen, self.tag + Days::new(tage))
    }

    fn los(&mut self, befehl: Befehl) -> Vec<Auftrag> {
        let uhr = self.tag.and_hms_opt(9, 0, 1).unwrap();
        anwenden(&mut self.z, befehl, Zeit { ms: 1, uhr })
    }

    fn meldung(&mut self, meldung: Meldung) -> Vec<Auftrag> {
        self.los(Befehl::Gemeldet(meldung))
    }

    fn sucht_beim_start(&mut self) -> bool {
        let soll = Auftrag::Aussen(Box::new(Befehl::UpdateTaeglichSuchen));
        self.los(Befehl::UpdateTaeglichSuchen).contains(&soll)
    }
}

#[test]
fn von_allein_wird_einmal_am_tag_gesucht() {
    let mut t = Test::frisch();
    assert!(t.sucht_beim_start());
    assert_eq!(
        t.z.rundum.update,
        Update::Nichts,
        "davon ist nichts zu sehen"
    );
    // Ohne Internet kam nichts zurück, dann beim nächsten Start noch einmal
    let mut t = t.nach_tagen(0);
    assert!(t.sucht_beim_start());
    let auftraege = t.meldung(Meldung::UpdateGesucht(None));
    assert_eq!(auftraege, [Auftrag::EinstellungenSichern], "kein Hinweis");
    let mut t = t.nach_tagen(0);
    assert!(!t.sucht_beim_start(), "heute schon gesucht");
    let mut t = t.nach_tagen(1);
    assert!(t.sucht_beim_start());
}

#[test]
fn gefundene_version_steht_auch_nach_dem_neustart_da() {
    let mut t = Test::frisch();
    t.sucht_beim_start();
    t.meldung(Meldung::UpdateGesucht(Some(v("99.0.1"))));
    assert_eq!(t.z.rundum.update, Update::Gefunden(v("99.0.1")));
    t.los(Befehl::UpdateSpaeter);
    assert!(t.z.rundum.update_spaeter);
    let mut t = t.nach_tagen(0);
    assert!(!t.sucht_beim_start());
    assert_eq!(t.z.rundum.update, Update::Gefunden(v("99.0.1")));
    assert!(!t.z.rundum.update_spaeter);
    // Läuft sie inzwischen selbst, ist sie nicht mehr neu
    t.z.einstellungen.updates.gefunden = Some(Version::laufende().to_string());
    let mut t = t.nach_tagen(0);
    t.sucht_beim_start();
    assert_eq!(t.z.rundum.update, Update::Nichts);
}

#[test]
fn aeltere_versionen_sind_kein_update() {
    let mut t = Test::frisch();
    for alt in ["0.0.1", &Version::laufende().to_string()] {
        t.los(Befehl::UpdateSuchen);
        assert_eq!(t.z.rundum.update, Update::Sucht);
        assert_eq!(t.los(Befehl::UpdateSuchen), [], "nur eine Suche zur Zeit");
        let auftraege = t.meldung(Meldung::UpdateGesucht(Some(v(alt))));
        let soll = Auftrag::Hinweis(Hinweis::KeinUpdate(Version::laufende()));
        assert!(auftraege.contains(&soll), "{auftraege:?}");
        assert_eq!(t.z.rundum.update, Update::Nichts);
        assert_eq!(t.z.einstellungen.updates.gefunden, None);
    }
}

#[test]
fn laden_geht_nach_einem_abbruch_noch_einmal() {
    let mut t = Test::frisch();
    let neu = v("99.0.0");
    assert_eq!(t.los(Befehl::NeuStarten), [], "noch ist nichts bereit");
    t.meldung(Meldung::UpdateGesucht(Some(neu)));
    for versuch in 1..=2 {
        assert_eq!(t.los(Befehl::UpdateLaden).len(), 1, "{versuch}");
        assert_eq!(t.los(Befehl::UpdateLaden), [], "nicht zweimal zugleich");
        t.meldung(Meldung::UpdateLaedt(40));
        assert_eq!(t.z.rundum.update, Update::Laedt(neu, 40));
        if versuch == 1 {
            let auftraege = t.meldung(Meldung::UpdateGescheitert("Abgebrochen.".into()));
            let soll = Hinweis::UpdateGescheitert("Abgebrochen.".into());
            assert_eq!(auftraege, [Auftrag::Hinweis(soll)]);
            assert_eq!(t.z.rundum.update, Update::Gefunden(neu));
        }
    }
    t.meldung(Meldung::UpdateBereit(neu));
    // Eine späte Antwort der täglichen Suche nimmt das nicht zurück
    t.meldung(Meldung::UpdateGesucht(None));
    assert_eq!(t.z.rundum.update, Update::Bereit(neu));
    let soll = Auftrag::Aussen(Box::new(Befehl::NeuStarten));
    assert_eq!(t.los(Befehl::NeuStarten), [soll]);
}

/// Inzwischen zurückgezogen: Beim Laden gibt es sie nicht mehr.
#[test]
fn zurueckgezogene_version_verschwindet() {
    let mut t = Test::frisch();
    t.meldung(Meldung::UpdateGesucht(Some(v("99.0.0"))));
    t.los(Befehl::UpdateLaden);
    let auftraege = t.meldung(Meldung::UpdateGesucht(None));
    assert!(auftraege.contains(&Auftrag::Hinweis(Hinweis::KeinUpdate(Version::laufende()))));
    assert_eq!(t.z.rundum.update, Update::Nichts);
}

#[test]
fn esc_schliesst_zuerst_die_meldung_und_dann_die_einstellungen() {
    let mut t = Test::frisch();
    t.meldung(Meldung::Abgestuerzt);
    assert!(t.z.rundum.absturz);
    t.los(Befehl::EinstellungenOeffnen(Bereich::Ueber));
    t.los(Befehl::ProblemMelden);
    assert!(!t.z.rundum.absturz, "der Hinweis ist erledigt");
    t.meldung(Meldung::BerichtFertig("Text".into()));
    t.los(Befehl::Schliessen);
    assert_eq!(t.z.rundum.bericht, None);
    assert_eq!(t.z.einstellungen_offen, Some(Bereich::Ueber));
    t.los(Befehl::Schliessen);
    assert_eq!(t.z.einstellungen_offen, None);

    t.meldung(Meldung::BerichtFertig("Text".into()));
    let oeffnen = Befehl::MeldungOeffnen("Text".into());
    assert_eq!(t.los(oeffnen.clone()), [Auftrag::Aussen(Box::new(oeffnen))]);
    assert_eq!(t.z.rundum.bericht, None);
}
