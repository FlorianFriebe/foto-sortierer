//! Tasten in jeder Ansicht. Die Tabelle steht in docs/design.md, Abschnitt 7.

use std::collections::BTreeSet;

use egui::{Key, Modifiers};
use kern::{
    auswahl::{Entscheidung, TextTeil},
    befehl::Befehl,
    zustand::{Ansicht, Bereich, Werkzeug, Zustand},
};
use oberflaeche::tasten::{Aktion, Kuerzel, befehl};

use crate::beispiel;

fn zustand(name: &str) -> Zustand {
    beispiel::ausgang(name).unwrap().zustand
}

fn druecken(z: &Zustand, taste: &str) -> Option<Befehl> {
    let kuerzel = Kuerzel::lesen(taste).unwrap_or_else(|| panic!("unbekannte Taste {taste}"));
    befehl(z, kuerzel, false)
}

#[test]
fn ganze_tabelle_beim_aussuchen() {
    let z = zustand("aussuchen");
    let zuschnitt = zustand("zuschnitt-quer");
    let faelle: Vec<(&Zustand, &[&str], Befehl)> = vec![
        (&z, &["→", "D"], Befehl::Entscheiden(Entscheidung::Ja)),
        (&z, &["←", "A"], Befehl::Entscheiden(Entscheidung::Nein)),
        (&z, &["Rücktaste", "Strg+Z"], Befehl::Rueckgaengig),
        (&z, &["V"], Befehl::Vollansicht(true)),
        (&z, &["R"], Befehl::Drehen(1)),
        (&z, &["Umschalt+R"], Befehl::Drehen(-1)),
        (&z, &["H"], Befehl::LageWechseln),
        (&z, &["F"], Befehl::GanzUmschalten),
        (&z, &["Z"], Befehl::WerkzeugUmschalten(Werkzeug::Zuschnitt)),
        (&z, &["X"], Befehl::HorizontZeichnen(true)),
        (&z, &["Umschalt+X"], Befehl::HorizontFinden),
        (&zuschnitt, &["+"], Befehl::ZoomMal(1.15)),
        (&zuschnitt, &["−"], Befehl::ZoomMal(1.0 / 1.15)),
        (&z, &["L"], Befehl::WerkzeugUmschalten(Werkzeug::Anpassen)),
        (&z, &["O"], Befehl::VorherZeigen(true)),
        (&z, &["E"], Befehl::AutomatischUmschalten),
        (&z, &["0"], Befehl::Zuruecksetzen),
        (&z, &["T"], Befehl::WerkzeugUmschalten(Werkzeug::Text)),
        (&z, &["1"], Befehl::TextTeilTippen(TextTeil::Datum)),
        (&z, &["2"], Befehl::TextTeilTippen(TextTeil::Ort)),
        (&z, &["3"], Befehl::TextTeilTippen(TextTeil::Notiz)),
        (&z, &["B"], Befehl::VorschauleisteUmschalten),
        (&z, &["S"], Befehl::VergleichOeffnen),
        (&z, &["G"], Befehl::AnsichtOeffnen(Ansicht::Ansehen)),
        (&zuschnitt, &["I"], Befehl::HilfslinieWechseln),
        (&zuschnitt, &["Umschalt+I"], Befehl::HilfslinieDrehen),
        (
            &z,
            &["F1", "?"],
            Befehl::EinstellungenOeffnen(Bereich::Tasten),
        ),
        (&z, &["F11"], Befehl::VollbildUmschalten),
        (
            &z,
            &["Strg+Komma"],
            Befehl::EinstellungenOeffnen(Bereich::Aussehen),
        ),
        (&z, &["Strg+0"], Befehl::Schriftgroesse(0)),
        (&z, &["Strg++"], Befehl::Schriftgroesse(1)),
        (&z, &["Strg+−"], Befehl::Schriftgroesse(-1)),
        (&z, &["Esc"], Befehl::Schliessen),
        (&zuschnitt, &["Enter"], Befehl::WerkzeugSchliessen),
    ];
    let mut belegt = BTreeSet::new();
    for (z, tasten, soll) in faelle {
        for taste in tasten {
            assert_eq!(druecken(z, taste).as_ref(), Some(&soll), "{taste}");
            belegt.insert((*taste).to_owned());
        }
    }
    // Keine Vorgabe ohne Zeile hier, und keine Taste doppelt
    let mut gesehen = BTreeSet::new();
    for aktion in Aktion::ALLE {
        assert!((1..=2).contains(&aktion.vorgabe().len()), "{aktion:?}");
        for kuerzel in aktion.vorgabe() {
            assert!(belegt.contains(&kuerzel.text()), "{} fehlt", kuerzel.text());
            assert!(gesehen.insert(kuerzel.text()), "{} doppelt", kuerzel.text());
        }
    }
    // Zoom und Hilfslinien gehören zum Zuschnitt, der Rest der Tasten ist frei
    for taste in [
        "+",
        "−",
        "I",
        "Umschalt+I",
        "Umschalt+→",
        "Strg+D",
        "Enter",
        "K",
    ] {
        assert_eq!(druecken(&z, taste), None, "{taste}");
    }
}

#[test]
fn tasten_in_den_anderen_ansichten() {
    let start = zustand("start");
    let ordner = zustand("ordner-auswahl");
    let ansehen = zustand("ansehen");
    let gross = zustand("ansehen-gross");
    let fertig = zustand("aussuchen-fertig");
    let foto = gross.ansehen.gross.clone().unwrap();
    for (z, taste, soll) in [
        (&start, "→", None),
        (&start, "F11", Some(Befehl::VollbildUmschalten)),
        (&ordner, "Enter", Some(Befehl::Starten)),
        (&ordner, "A", None),
        (&ansehen, "→", None),
        (&ansehen, "Strg+A", Some(Befehl::AlleMarkieren)),
        (&ansehen, "Rücktaste", Some(Befehl::Rueckgaengig)),
        (&gross, "→", Some(Befehl::GrossBlaettern(1))),
        (&gross, "←", Some(Befehl::GrossBlaettern(-1))),
        (&gross, "D", None),
        (&gross, "R", Some(Befehl::Drehen(1))),
        (&gross, "H", Some(Befehl::LageWechseln)),
        (
            &gross,
            "L",
            Some(Befehl::Nachbearbeiten(foto, Werkzeug::Anpassen)),
        ),
        (&fertig, "D", None),
        (&fertig, "Rücktaste", Some(Befehl::Rueckgaengig)),
        (&fertig, "G", Some(Befehl::AnsichtOeffnen(Ansicht::Ansehen))),
    ] {
        assert_eq!(druecken(z, taste), soll, "{taste} in {:?}", z.ansicht);
    }

    let vergleich = zustand("aehnliche");
    let fotos = vergleich.vergleich.as_ref().unwrap().fotos.clone();
    let waehlen = |i: usize| Some(Befehl::VergleichWaehlen(fotos[i].clone()));
    assert_eq!(druecken(&vergleich, "2"), waehlen(1));
    assert_eq!(druecken(&vergleich, "9"), None);
    assert_eq!(druecken(&vergleich, "→"), None);
    assert_eq!(druecken(&vergleich, "Enter"), Some(Befehl::VergleichFertig));
    let gross = zustand("aehnliche-gross");
    assert_eq!(druecken(&gross, "→"), Some(Befehl::VergleichBlaettern(1)));

    let einstellungen = zustand("einstellungen-aussehen");
    assert_eq!(druecken(&einstellungen, "Esc"), Some(Befehl::Schliessen));
    assert_eq!(druecken(&einstellungen, "Rücktaste"), None);
}

#[test]
fn eigene_tasten_gelten_sofort_und_vor_den_vorgaben() {
    let mut z = zustand("aussuchen");
    let ja = Aktion::Ja.schluessel().to_owned();
    z.einstellungen
        .tasten
        .insert(ja, vec!["Leertaste".into(), "L".into(), "Quatsch".into()]);
    let entschieden = Some(Befehl::Entscheiden(Entscheidung::Ja));
    assert_eq!(druecken(&z, "Leertaste"), entschieden);
    assert_eq!(druecken(&z, "L"), entschieden, "löst Anpassen ab");
    assert_eq!(druecken(&z, "D"), None);
    assert_eq!(Aktion::Ja.tasten(&z.einstellungen).len(), 2);
}

#[test]
fn gehaltene_taste_schaltet_nicht_hin_und_her() {
    let z = zustand("aussuchen");
    let gehalten = |taste| befehl(&z, Kuerzel::lesen(taste).unwrap(), true);
    assert_eq!(gehalten("V"), None);
    assert_eq!(gehalten("Esc"), None);
    assert_eq!(gehalten("Rücktaste"), Some(Befehl::Rueckgaengig));
}

#[test]
fn kuerzel_aus_echten_tasten() {
    let umschalt = Modifiers::SHIFT;
    let fragezeichen = Kuerzel::gedrueckt(Key::Questionmark, umschalt).unwrap();
    assert_eq!(fragezeichen.text(), "?");
    let alt_gr = Modifiers::ALT | Modifiers::CTRL;
    assert_eq!(Kuerzel::gedrueckt(Key::Z, alt_gr), None);
    for aktion in Aktion::ALLE {
        for kuerzel in aktion.vorgabe() {
            assert_eq!(Kuerzel::lesen(&kuerzel.text()), Some(*kuerzel));
        }
    }
}
