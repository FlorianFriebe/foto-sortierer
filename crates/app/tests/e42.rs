//! Die Einführung im ganzen Programm (E42): erster Start, zweiter Start und noch einmal zeigen.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen
#![allow(clippy::disallowed_methods)] // schreibt nur in einen Ordner, der danach verschwindet

mod programm;

use eframe::egui::{Key, vec2};
use kern::{
    befehl::Befehl,
    einstellungen::Uebergaenge,
    zustand::{Ansicht, Bereich},
};
use programm::{FOTO, GROSS, Test, messfoto};

/// Drei Fotos sind gewählt, „Aussuchen starten“ ist gedrückt. Die Einführung ist noch zu sehen.
fn erstes_aussuchen() -> Test {
    let mut t = Test::mit_fotos("e42", GROSS, 3, |ordner| {
        for tag in 1..=3 {
            messfoto(ordner, &format!("IMG_{tag}.jpg"), (2400, 1600), tag);
        }
        vec![ordner.to_owned()]
    });
    assert!(!t.sichtbar("1 von 4"), "nicht schon auf der Startseite");
    t.klick("neu");
    t.klick("pop:dazu");
    t.gelesen();
    t.klick("los");
    t.klick("zort");
    assert!(!t.sichtbar("1 von 4"), "nicht schon beim Einrichten");
    t.klick("los");
    assert_eq!(t.z().ansicht, Ansicht::Aussuchen);
    t.geladen();
    t
}

fn uebergaenge(t: &mut Test, wie: Uebergaenge) {
    let mut neu = t.z().einstellungen.clone();
    neu.aussehen.uebergaenge = wie;
    let p = t.h.state_mut().as_mut().unwrap();
    p.befehl(Befehl::EinstellungenSetzen(Box::new(neu)));
    t.ruhen();
}

fn einfuehrung_da(t: &Test) -> bool {
    t.texte().iter().any(|x| x.ends_with(" von 4"))
}

#[test]
fn beim_ersten_start_einmal_und_auf_wunsch_wieder() {
    let mut t = erstes_aussuchen();
    let originale = t.originale();
    let vorher = t.stand();
    let handgriffe = [
        "Zwei Finger nach rechts",
        "Zwei Finger nach links",
        "Doppeltippen und festhalten",
        "Zwei Finger hoch oder runter",
    ];
    for (nr, titel) in handgriffe.into_iter().enumerate() {
        assert!(t.sichtbar(&format!("{} von 4", nr + 1)));
        assert!(t.sichtbar(titel), "{:?}", t.texte());
        t.schuss(&format!("einfuehrung-{}", nr + 1));
        t.taste(Key::Enter);
    }
    assert!(!einfuehrung_da(&t));
    assert!(t.stand() == vorher, "Enter hat nichts entschieden");
    // Der gezeigte Handgriff geht gleich danach
    t.ziehen(FOTO, vec2(260.0, 0.0));
    t.knopf(
        FOTO + vec2(260.0, 0.0),
        eframe::egui::PointerButton::Primary,
        false,
    );
    t.ruhen();
    assert_eq!((t.ja(), t.aktuell()), (1, "IMG_2"));
    t.geladen();

    // Zweiter Start
    t.neu_starten();
    assert!(!einfuehrung_da(&t), "beim zweiten Start wieder da");
    assert!(t.z().einstellungen.einfuehrung_gesehen);

    // Über „So geht’s“ noch einmal, mit der Tastatur
    t.klick("einst");
    t.klick("ek:hilfe");
    assert_eq!(t.z().einstellungen_offen, Some(Bereich::SoGehts));
    for reiter in ["Touchpad", "Maus", "Werkzeuge"] {
        t.klick(&format!("hg:{reiter}"));
        t.schuss(&format!("so-gehts-{reiter}"));
        uebergaenge(&mut t, Uebergaenge::Aus);
        t.schuss(&format!("standbild-{reiter}"));
        uebergaenge(&mut t, Uebergaenge::Weich);
    }
    t.tab("einfuehrung");
    assert_eq!(t.z().einstellungen_offen, None);
    assert!(t.sichtbar("1 von 4"));
    assert_eq!(t.gewaehlt().as_deref(), Some("einf:weiter"));

    // Mitten darin geschlossen, zeigt sie sich beim nächsten Mal von vorn
    t.taste(Key::Enter);
    assert!(t.sichtbar("2 von 4"));
    t.neu_starten();
    assert!(t.sichtbar("1 von 4"));
    t.klick("einf:Maus");
    t.schuss("einfuehrung-maus");
    t.klick("einf:weg");
    assert!(!einfuehrung_da(&t));
    t.neu_starten();
    assert!(!einfuehrung_da(&t));
    t.taste(Key::ArrowRight);
    assert_eq!(t.ja(), 2, "die Tasten gelten wieder");
    assert!(
        t.p()
            .hinweise
            .iter()
            .all(|h| !format!("{h:?}").contains("Fehler"))
    );
    assert_eq!(t.originale(), originale);
}
