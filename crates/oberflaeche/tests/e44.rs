//! „Über das Programm“, der Hinweis auf der Startseite und die vorbereitete Meldung (E44).
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod programm;

use egui::{Key, PointerButton, Pos2, Rect, Vec2, accesskit::Live, pos2, vec2};
use kern::{
    befehl::{Auftrag, Befehl, Meldung},
    version::Version,
    zustand::{Ansicht, Bereich, Update},
};
use programm::uebersicht::{FREI, KLEIN, OHNE, STRG, Test};

const UPDATES: &str = "toast:Updates: kommt im fertigen Programm.";
const EINFUEHRUNG: &str = "toast:Einführung: kommt im fertigen Programm.";
const VERKNUEPFUNG: &str = "toast:Verknüpfung: kommt im fertigen Programm.";
const MELDEN: &str = "toast:Problem melden: kommt im fertigen Programm.";

const BERICHT: &str = "Version 0.1.0, Windows 10.0.26300\n\nLetzte Fehler:\n- Foto beschädigt";
fn neu() -> Version {
    Version::lesen("9.8.7").unwrap()
}

trait E44 {
    fn ueber() -> Test;
    fn start() -> Test;
    fn meldung(&mut self, meldung: Meldung);
    fn aussen(&mut self) -> Vec<Befehl>;
    fn groesse(&mut self, fenster: Vec2, schrift: u8);
}

impl E44 for Test {
    fn ueber() -> Self {
        let mut t = Self::neu("start");
        t.tun(Befehl::EinstellungenOeffnen(Bereich::Ueber));
        t.ruhen();
        t
    }

    fn start() -> Self {
        let t = Self::neu("start");
        assert_eq!(t.p.z.ansicht, Ansicht::Start);
        t
    }

    fn meldung(&mut self, meldung: Meldung) {
        self.tun(Befehl::Gemeldet(meldung));
        self.ruhen();
    }

    /// Was seit dem letzten Mal an das Programm ging
    fn aussen(&mut self) -> Vec<Befehl> {
        let auftraege = std::mem::take(&mut self.auftraege).into_iter();
        auftraege
            .filter_map(|a| match a {
                Auftrag::Aussen(befehl) => Some(*befehl),
                _ => None,
            })
            .collect()
    }

    fn groesse(&mut self, fenster: Vec2, schrift: u8) {
        self.p.z.einstellungen.aussehen.schriftgroesse = schrift;
        self.fenster = Rect::from_min_size(Pos2::ZERO, fenster);
        for _ in 0..4 {
            self.bild(OHNE, vec![]);
            let punkte = fenster / self.p.ctx.zoom_factor();
            self.fenster = Rect::from_min_size(Pos2::ZERO, punkte);
        }
        self.ruhen();
    }
}

#[test]
fn updates_zeigen_immer_wie_weit_es_ist() {
    let mut t = Test::ueber();
    t.klick(UPDATES);
    assert_eq!(t.aussen(), [Befehl::UpdateSuchen]);
    assert!(t.steht_da("Sucht …"));
    t.klick(UPDATES);
    assert_eq!(t.aussen(), [], "gesperrt, solange gesucht wird");

    t.meldung(Meldung::UpdateGesucht(None));
    let text = format!("Du hast die neueste Version ({}).", Version::laufende());
    assert!(t.steht_da(&text) && t.steht_da("Jetzt suchen"));

    t.klick(UPDATES);
    t.meldung(Meldung::UpdateGesucht(Some(neu())));
    assert!(t.steht_da("Version 9.8.7 laden"));
    t.aussen();
    t.klick(UPDATES);
    assert_eq!(t.aussen(), [Befehl::UpdateLaden]);
    t.meldung(Meldung::UpdateLaedt(40));
    assert!(t.steht_da("Lädt … 40 %"));

    // Abgebrochen: ein ruhiger Satz, und es geht noch einmal
    let grund = "Das Laden ist abgebrochen. Du kannst es jederzeit noch einmal versuchen.";
    t.meldung(Meldung::UpdateGescheitert(grund.into()));
    assert!(t.steht_da(grund) && t.steht_da("Version 9.8.7 laden"));
    t.klick(UPDATES);
    t.meldung(Meldung::UpdateBereit(neu()));
    t.aussen();
    t.klick(UPDATES);
    assert_eq!(t.aussen(), [Befehl::NeuStarten]);
}

#[test]
fn nur_mit_der_tastatur_und_mit_namen() {
    let mut t = Test::start();
    t.taste(Key::Comma, STRG);
    t.tab_bis("ek:ueber");
    t.taste(Key::Enter, OHNE);
    t.ruhen();
    for (teil, name) in [
        (UPDATES, "Jetzt suchen"),
        (EINFUEHRUNG, "Noch einmal zeigen"),
        (VERKNUEPFUNG, "Verknüpfung anlegen"),
        (MELDEN, "Problem melden"),
    ] {
        t.tab_bis(teil);
        assert_eq!(t.gewaehlt().1, name);
    }
    t.taste(Key::Enter, OHNE);
    assert_eq!(t.aussen(), [Befehl::ProblemMelden]);
    t.meldung(Meldung::BerichtFertig(BERICHT.into()));
    // Enter noch einmal darf nicht gleich den Browser öffnen
    assert_eq!(t.gewaehlt(), ("melden:zu".into(), "Abbrechen".into()));
    for (teil, name) in [
        ("melden:protokoll", "Protokoll öffnen"),
        ("melden:github", "Auf GitHub öffnen"),
        ("melden:kopieren", "Kopieren"),
    ] {
        t.tab_bis(teil);
        assert_eq!(t.gewaehlt().1, name);
    }
    t.tab_bis("melden:github");
    t.taste(Key::Enter, OHNE);
    assert_eq!(t.aussen(), [Befehl::MeldungOeffnen(BERICHT.into())]);
    assert_eq!(t.p.z.rundum.bericht, None);
}

#[test]
fn einfuehrung_kommt_noch_einmal() {
    let mut t = Test::ueber();
    assert!(t.p.z.einstellungen.einfuehrung_gesehen);
    t.klick(EINFUEHRUNG);
    assert_eq!(t.p.z.einstellungen_offen, None);
    t.lage("einf:weiter");
}

#[test]
fn verknuepfung_sagt_wo_sie_liegt() {
    let mut t = Test::ueber();
    t.klick(VERKNUEPFUNG);
    assert_eq!(t.aussen(), [Befehl::VerknuepfungAnlegen]);
    t.meldung(Meldung::VerknuepfungAngelegt);
    assert!(t.steht_da("Der Foto-Sortierer liegt jetzt auf dem Desktop und im Startmenü."));
}

/// Vor dem Öffnen ist genau das zu lesen, was in der Nachricht steht.
#[test]
fn meldung_ist_vorher_zu_lesen_und_geht_nicht_von_allein_hinaus() {
    let mut t = Test::ueber();
    t.klick(MELDEN);
    t.aussen();
    t.meldung(Meldung::BerichtFertig(BERICHT.into()));
    assert!(t.steht_da(BERICHT));
    let baum = t.vorgelesen.as_ref().unwrap();
    let vorgelesen = |(_, k): &(_, egui::accesskit::Node)| {
        k.label() == Some("Problem melden") && k.description().is_some_and(|d| d.contains(BERICHT))
    };
    assert!(baum.nodes.iter().any(vorgelesen));
    t.klick("melden:kopieren");
    assert!(t.steht_da("Kopiert"));
    t.klick("melden:protokoll");
    assert_eq!(t.aussen(), [Befehl::ProtokollOeffnen]);

    // Esc, „Abbrechen“ und ein Klick daneben schließen nur die Karte
    for weg in 0..3 {
        t.meldung(Meldung::BerichtFertig(BERICHT.into()));
        assert!(t.steht_da("Kopieren") || weg == 0);
        match weg {
            0 => t.taste(Key::Escape, OHNE),
            1 => t.klick("melden:zu"),
            _ => t.druecken(pos2(8.0, 8.0), PointerButton::Primary, OHNE),
        }
        t.maus(FREI);
        t.ruhen();
        assert_eq!(t.p.z.rundum.bericht, None, "Weg {weg}");
        assert_eq!(t.p.z.einstellungen_offen, Some(Bereich::Ueber));
        assert_eq!(t.aussen(), []);
    }
    t.taste(Key::Escape, OHNE);
    assert_eq!(t.p.z.einstellungen_offen, None);
}

#[test]
fn hinter_der_meldung_geschieht_nichts() {
    let mut t = Test::start();
    t.meldung(Meldung::BerichtFertig(BERICHT.into()));
    t.taste(Key::Comma, STRG);
    t.taste(Key::Z, STRG);
    assert_eq!(t.p.z.einstellungen_offen, None);
    let zahnrad = t.lage("einst").center();
    t.druecken(zahnrad, PointerButton::Primary, OHNE);
    t.ruhen();
    // Der Klick daneben schließt die Karte, mehr nicht
    assert_eq!(t.p.z.einstellungen_offen, None);
    assert_eq!(t.p.z.rundum.bericht, None);
}

#[test]
fn startseite_sagt_was_neu_ist_eins_nach_dem_anderen() {
    let mut t = Test::start();
    assert!(t.p.lage("rundum").is_none());
    t.p.z.rundum.update = Update::Gefunden(neu());
    t.meldung(Meldung::Abgestuerzt);
    assert!(t.steht_da("Das Programm ist zuletzt abgestürzt."));
    let baum = t.vorgelesen.as_ref().unwrap();
    let laut = |(_, k): &(_, egui::accesskit::Node)| {
        k.live() == Some(Live::Polite) && k.label() == Some("Das Programm ist zuletzt abgestürzt.")
    };
    assert!(baum.nodes.iter().any(laut));
    t.klick("absturz:melden");
    assert_eq!(t.aussen(), [Befehl::ProblemMelden]);

    assert!(t.steht_da("Version 9.8.7 ist da."));
    t.klick("update:laden");
    assert_eq!(t.aussen(), [Befehl::UpdateLaden]);
    t.meldung(Meldung::UpdateLaedt(7));
    assert!(t.steht_da("Version 9.8.7 lädt … 7 %"));
    t.meldung(Meldung::UpdateBereit(neu()));
    t.klick("update:neustart");
    assert_eq!(t.aussen(), [Befehl::NeuStarten]);
    t.klick("update:spaeter");
    assert!(t.p.lage("rundum").is_none());

    t.meldung(Meldung::Abgestuerzt);
    t.tab_bis("absturz:zu");
    t.taste(Key::Enter, OHNE);
    assert!(t.p.lage("rundum").is_none() && t.aussen().is_empty());
}

/// Auch im kleinsten Fenster mit großer Schrift ist alles zu sehen und nichts liegt aufeinander.
#[test]
fn passt_in_jedes_fenster() {
    for fenster in [KLEIN.size(), vec2(1280.0, 768.0), vec2(1920.0, 1048.0)] {
        for schrift in [80, 100, 140] {
            let wo = format!("{fenster:?} mit {schrift} %");
            let mut t = Test::start();
            t.p.z.rundum.absturz = true;
            t.groesse(fenster, schrift);
            let (hinweis, zahnrad) = (t.lage("rundum"), t.lage("einst"));
            assert!(hinweis.right() < zahnrad.left(), "{wo}: {hinweis:?}");
            assert!(hinweis.left() > 150.0 && hinweis.bottom() < 80.0, "{wo}");
            for teil in ["absturz:melden", "absturz:zu"] {
                assert!(hinweis.contains_rect(t.lage(teil)), "{wo}: {teil}");
            }

            let lang = format!("{BERICHT}{}", "\n- Foto beschädigt".repeat(5));
            t.meldung(Meldung::BerichtFertig(lang));
            let karte = t.lage("melden");
            assert!(t.fenster.contains_rect(karte), "{wo}: {karte:?}");
            let teile = ["protokoll", "zu", "kopieren", "github"].map(|k| format!("melden:{k}"));
            for paar in teile.windows(2) {
                let (links, rechts) = (t.lage(&paar[0]), t.lage(&paar[1]));
                assert!(karte.contains_rect(links) && karte.contains_rect(rechts));
                assert!(links.right() < rechts.left(), "{wo}: {paar:?}");
            }
            assert!(t.lage("melden:text").bottom() < t.lage(&teile[0]).top());
        }
    }
}
