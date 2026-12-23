//! Einlesen mit echten Dateien: Nichts geht verloren, und kein Ordner wird unnötig gelesen.

use kern::auswahl::Sammeln;
use kern::befehl::Hinweis;

use super::*;

impl Test {
    fn fotos_waehlen(&mut self) {
        let fotos = self.ordner.path().join("fotos");
        self.los(Befehl::OrdnerHinzufuegen(vec![fotos]));
    }

    /// So viele Fotos haben Maße, und so viele gibt es.
    fn vermessen(&self) -> (usize, usize) {
        let alle: Vec<_> = self.z.bestand.values().flatten().collect();
        (alle.iter().filter(|f| f.breite > 0).count(), alle.len())
    }

    fn lesevorgaenge(&self) -> usize {
        self.probe.gelesene_ordner.load(Ordering::SeqCst)
    }

    /// Zwei Bündel: Das erste ist da, beim zweiten hängt die Auswertung.
    fn halb_ausgewertet() -> Self {
        let mut t = Self::neu(&namen(252));
        *t.probe.haengt_bei.lock().unwrap() = Some("bild0250".into());
        t.los(Befehl::NeueAuswahl);
        t.fotos_waehlen();
        t.bis("erstes Bündel", |t| t.vermessen() == (250, 252));
        t
    }

    fn weiterlaufen(&self) {
        *self.probe.haengt_bei.lock().unwrap() = None;
    }

    /// Fertig ist ein Ordner erst, wenn alle jetzigen Fotos darin ausgewertet sind.
    fn ganz_ausgewertet(&self) -> bool {
        self.z.bestand.iter().all(|(ordner, fotos)| {
            let fertig = self.arbeiter().ausgewertet.get(ordner);
            fertig.is_some_and(|da| fotos.iter().all(|f| da.contains(&f.id)))
        })
    }
}

#[test]
fn derselbe_ordner_noch_einmal_verliert_keine_masse() {
    let mut t = Test::halb_ausgewertet();
    t.fotos_waehlen();
    let schon_da = Auftrag::Hinweis(Hinweis::OrdnerSchonDa("fotos".into()));
    t.bis("zweiter Fund", |t| t.rest.contains(&schon_da));
    assert_eq!(t.vermessen(), (250, 252));
    t.weiterlaufen();
    t.bis("alle Maße", |t| t.vermessen() == (252, 252));
    t.bis("Ordner fertig", Test::ganz_ausgewertet);
}

#[test]
fn geaenderte_und_neue_fotos_werden_nachgeholt() {
    let mut t = Test::halb_ausgewertet();
    let fotos = t.ordner.path().join("fotos");
    fs::write(fotos.join("bild0003.jpg"), "jetzt ein anderes Foto").unwrap();
    fs::write(fotos.join("neu.jpg"), "neu").unwrap();
    fs::remove_file(fotos.join("bild0004.jpg")).unwrap();
    t.fotos_waehlen();
    t.bis("zweiter Fund", |t| t.vermessen() == (248, 252));
    // Eine Auswertung der alten Liste sagt über die neue nichts.
    assert!(!t.ganz_ausgewertet());
    t.weiterlaufen();
    t.bis("alle Maße", |t| t.vermessen() == (252, 252));
    t.bis("Ordner fertig", Test::ganz_ausgewertet);
}

#[test]
fn viele_gezogene_fotos_lesen_den_ordner_einmal() {
    let endungen = ablage::suche::ENDUNGEN;
    let namen: Vec<_> = (0..65)
        .map(|n| format!("bild{n:02}.{}", endungen[n % endungen.len()]))
        .collect();
    let mut t = Test::neu(&namen);
    t.los(Befehl::NeueAuswahl);
    let fotos = t.ordner.path().join("fotos");
    let gezogen = namen.iter().map(|n| fotos.join(n)).collect();
    t.los(Befehl::OrdnerHinzufuegen(gezogen));
    t.bis("Ordner lesen", |t| !t.a().ordner.is_empty());
    t.bis("Ordner fertig", Test::ganz_ausgewertet);
    assert_eq!(t.lesevorgaenge(), 1);
    assert_eq!(t.vermessen().1, 65);
}

/// Alle Fotos der Attrappe sind quer. Das zeigt sich erst, wenn das erste geladen ist.
#[test]
fn nur_hochkant_laesst_kein_querformat_entscheiden() {
    let mut t = Test::neu(&namen(3));
    t.probe.laufwerk_haengt.store(true, Ordering::SeqCst);
    t.los(Befehl::NeueAuswahl);
    t.los(Befehl::SammelnSetzen(Sammeln::Hochkant));
    t.fotos_waehlen();
    t.bis("Ordner lesen", |t| !t.a().ordner.is_empty());
    t.los(Befehl::Starten);
    assert!(t.z.aktuell().is_some());
    t.bis("kein Foto passt", |t| t.z.aktuell().is_none());
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    assert_eq!(t.z.zahlen(t.a()).gesamt, 0);
    assert!(t.a().fotos.is_empty());
    t.probe.laufwerk_haengt.store(false, Ordering::SeqCst);
}
