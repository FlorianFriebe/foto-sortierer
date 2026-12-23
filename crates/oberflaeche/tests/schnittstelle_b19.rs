//! Oberflächentests für die Startseiten-Schnittstelle: Tasten und Meldung mit Rückgängig.
#![allow(clippy::unwrap_used)]

mod programm;

use egui::{Event, Key, Modifiers};
use kern::{
    anwenden,
    befehl::{Auftrag, Befehl},
    zustand::{Bereich, Zeit},
};
use oberflaeche::{
    kennung::aufgezeichnet,
    tasten::{Kuerzel, befehl},
};
use programm::{Programm, knopf, taste};

fn mit_hinweisen(p: &mut Programm, b: Befehl) {
    let zeit = Zeit {
        ms: p.ms as u64,
        ..p.z.jetzt
    };
    let hinweise = anwenden(&mut p.z, b, zeit)
        .into_iter()
        .filter_map(|a| match a {
            Auftrag::Hinweis(h) => Some(h),
            _ => None,
        })
        .collect();
    p.fenster.melden(hinweise);
}

fn texte(p: &Programm) -> Vec<String> {
    aufgezeichnet(&p.ctx)
        .into_iter()
        .filter_map(|m| Some(m.text?.text))
        .collect()
}

fn rueckgaengig_ort(p: &Programm) -> egui::Pos2 {
    let meldung = p.lage("toast bar").expect("Meldung sichtbar");
    aufgezeichnet(&p.ctx)
        .into_iter()
        .find(|m| {
            meldung.contains_rect(m.lage) && m.text.as_ref().is_some_and(|t| t.text == "Rückgängig")
        })
        .expect("Rückgängig-Knopf in der Meldung")
        .lage
        .center()
}

#[test]
fn tasten_rueckgaengig_auf_der_startseite() {
    let mut p = Programm::neu("start");
    let druecken = |p: &Programm, name: &str| befehl(&p.z, Kuerzel::lesen(name).unwrap(), false);
    assert_eq!(druecken(&p, "Rücktaste"), Some(Befehl::Rueckgaengig));
    assert_eq!(druecken(&p, "Strg+Z"), Some(Befehl::Rueckgaengig));
    assert_eq!(druecken(&p, "→"), None);

    // Hinter offenen Einstellungen geschieht nichts
    p.tun(Befehl::EinstellungenOeffnen(Bereich::Aussehen));
    assert_eq!(druecken(&p, "Rücktaste"), None);
    assert_eq!(druecken(&p, "Strg+Z"), None);
}

#[test]
fn umbenennen_und_entfernen_lassen_sich_per_meldung_und_taste_zuruecknehmen() {
    let mut p = Programm::neu("start");
    let id = p.z.auswahlen[0].id.clone();
    let alter_name = p.z.auswahlen[0].name.clone();

    // Umbenennen -> Meldung mit „Rückgängig“-Knopf -> Klick nimmt es zurück
    mit_hinweisen(&mut p, Befehl::Umbenennen(id.clone(), "Flur".into()));
    p.ruhen();
    assert_eq!(p.z.auswahlen[0].name, "Flur");
    assert!(texte(&p).contains(&"Heißt jetzt „Flur“.".into()));
    let knopf_ort = rueckgaengig_ort(&p);
    p.bild(16.0, vec![Event::PointerMoved(knopf_ort)]);
    p.bild(16.0, vec![knopf(knopf_ort, true)]);
    p.bild(16.0, vec![knopf(knopf_ort, false)]);
    p.bild(16.0, vec![]);
    assert_eq!(p.z.auswahlen[0].name, alter_name);

    // Entfernen -> Meldung mit „Rückgängig“-Knopf -> Klick holt Auswahl zurück
    mit_hinweisen(&mut p, Befehl::AuswahlEntfernen(id.clone()));
    p.ruhen();
    assert_eq!(p.z.auswahlen.len(), 1);
    assert!(texte(&p).contains(&format!(
        "„{alter_name}“ ist aus der Liste. Fertige Bilder bleiben."
    )));
    let knopf_ort = rueckgaengig_ort(&p);
    p.bild(16.0, vec![Event::PointerMoved(knopf_ort)]);
    p.bild(16.0, vec![knopf(knopf_ort, true)]);
    p.bild(16.0, vec![knopf(knopf_ort, false)]);
    p.bild(16.0, vec![]);
    assert_eq!(p.z.auswahlen.len(), 2);
    assert_eq!(p.z.auswahlen[0].id, id);

    // Dasselbe per Strg+Z und Rücktaste direkt im Fenster
    mit_hinweisen(&mut p, Befehl::Umbenennen(id.clone(), "Neu".into()));
    p.bild(16.0, vec![]);
    assert_eq!(p.z.auswahlen[0].name, "Neu");
    p.bild(16.0, taste(Key::Z, Modifiers::COMMAND));
    assert_eq!(p.z.auswahlen[0].name, alter_name);

    mit_hinweisen(&mut p, Befehl::AuswahlEntfernen(id.clone()));
    p.bild(16.0, vec![]);
    assert_eq!(p.z.auswahlen.len(), 1);
    p.bild(16.0, taste(Key::Backspace, Modifiers::NONE));
    assert_eq!(p.z.auswahlen.len(), 2);
    assert_eq!(p.z.auswahlen[0].id, id);
}

#[test]
fn befund_6_rueckgaengig_knopf_verschwindet_nach_ansichtswechsel() {
    let meldung_texte = |p: &Programm| -> Vec<String> {
        let meldung = p.lage("toast bar").expect("Meldung noch sichtbar");
        aufgezeichnet(&p.ctx)
            .into_iter()
            .filter(|m| meldung.contains_rect(m.lage))
            .filter_map(|m| Some(m.text?.text))
            .collect()
    };

    let mut p = Programm::neu("start");
    let id = p.z.auswahlen[0].id.clone();
    let foto = p.z.bestand[&p.z.auswahlen[0].ordner[0].pfad][0].id.clone();
    // Auswahl hat bereits 1 Verlaufsschritt (gleiche Länge wie start_verlauf nach Umbenennen/Entfernen)
    p.z.auswahlen[0]
        .verlauf
        .push(kern::verlauf::Schritt::Entschieden {
            vorher: kern::verlauf::Vorher {
                foto,
                entscheidung: None,
                zugeschnitten: false,
                bleibt: false,
            },
            phase: kern::auswahl::Phase::Aussuchen,
        });

    // 1. Umbenennen: auf Startseite sichtbar, nach Wechsel nach Aussuchen weg
    mit_hinweisen(&mut p, Befehl::Umbenennen(id.clone(), "Flur".into()));
    p.ruhen();
    assert!(meldung_texte(&p).contains(&"Rückgängig".into()));
    p.z.offen = Some(id.clone());
    p.z.ansicht = kern::zustand::Ansicht::Aussuchen;
    p.bild(16.0, vec![]);
    assert!(
        !meldung_texte(&p).contains(&"Rückgängig".into()),
        "in Aussuchen darf der Rückgängig-Knopf von Umbenennen nicht erscheinen"
    );

    // 2. Entfernen: auf Startseite sichtbar, nach Wechsel in andere Auswahl in Aussuchen weg
    p.z.ansicht = kern::zustand::Ansicht::Start;
    let zweite = p.z.auswahlen[1].id.clone();
    let foto2 = p.z.bestand[&p.z.auswahlen[1].ordner[0].pfad][0].id.clone();
    p.z.auswahlen[1]
        .verlauf
        .push(kern::verlauf::Schritt::Entschieden {
            vorher: kern::verlauf::Vorher {
                foto: foto2,
                entscheidung: None,
                zugeschnitten: false,
                bleibt: false,
            },
            phase: kern::auswahl::Phase::Aussuchen,
        });
    p.z.start_verlauf.clear();
    mit_hinweisen(&mut p, Befehl::AuswahlEntfernen(id));
    p.ruhen();
    assert!(meldung_texte(&p).contains(&"Rückgängig".into()));
    p.z.offen = Some(zweite);
    p.z.ansicht = kern::zustand::Ansicht::Aussuchen;
    p.bild(16.0, vec![]);
    assert!(
        !meldung_texte(&p).contains(&"Rückgängig".into()),
        "in Aussuchen darf der Rückgängig-Knopf von Entfernen nicht erscheinen"
    );
}

#[test]
fn ersetzter_ordner_wird_gemeldet_und_nur_auf_der_startseite_zurueckgenommen() {
    let mut p = Programm::neu("start");
    let auswahl = p.z.auswahlen[0].id.clone();
    let alt = p.z.auswahlen[0].ordner[0].pfad.clone();
    let mut fotos = p.z.bestand.remove(&alt).unwrap();
    let neu = format!("{alt} neu");
    let stand = kern::auswahl::FotoStand {
        entscheidung: Some(kern::auswahl::Entscheidung::Ja),
        ..Default::default()
    };
    p.z.auswahlen[0].fotos.clear();
    for f in &mut fotos {
        let pfad = |ordner: &str| format!("{ordner}\\{}.jpg", f.name);
        let id = kern::auswahl::FotoId::neu(&pfad(&alt), 1, 1);
        p.z.auswahlen[0].fotos.insert(id, stand.clone());
        f.id = kern::auswahl::FotoId::neu(&pfad(&neu), 1, 1);
    }
    let mut ohne = p.z.auswahlen[0].clone();
    ohne.fotos.clear();
    let alle = fotos.clone();
    let weg = 2;
    fotos.truncate(fotos.len() - weg);
    let gelesen = |fotos| {
        Befehl::Gemeldet(kern::befehl::Meldung::ErsatzGelesen {
            auswahl: auswahl.clone(),
            alt: alt.clone(),
            ordner: neu.clone(),
            fotos,
        })
    };
    let name = kern::auswahl::OrdnerWahl::neu(neu.as_str())
        .name()
        .to_owned();

    let mut fremd = fotos[0].clone();
    fremd.id = kern::auswahl::FotoId::neu("fremd", 1, 1);
    mit_hinweisen(&mut p, gelesen(vec![fremd]));
    p.ruhen();
    assert!(texte(&p).contains(&format!(
        "In „{name}“ ist kein Foto, das du schon entschieden hast. Es bleibt alles, wie es war."
    )));

    mit_hinweisen(&mut p, gelesen(fotos));
    p.ruhen();
    assert_eq!(p.z.auswahlen[0].ordner[0].pfad, neu);
    assert!(texte(&p).contains(&format!(
        "Deine Entscheidungen gelten jetzt in „{name}“. \
         2 entschiedene Fotos fehlen dort, ihre Entscheidungen bleiben gemerkt."
    )));
    let ort = rueckgaengig_ort(&p);
    p.z.offen = Some(auswahl.clone());
    p.z.ansicht = kern::zustand::Ansicht::Aussuchen;
    p.bild(16.0, vec![]);
    let meldung = p.lage("toast bar").expect("Meldung noch sichtbar");
    let knopf_da = aufgezeichnet(&p.ctx)
        .into_iter()
        .any(|m| meldung.contains_rect(m.lage) && m.text.is_some_and(|t| t.text == "Rückgängig"));
    assert!(!knopf_da, "in Aussuchen nähme er eine Entscheidung zurück");
    p.z.ansicht = kern::zustand::Ansicht::Start;
    p.bild(16.0, vec![Event::PointerMoved(ort)]);
    p.bild(16.0, vec![knopf(ort, true)]);
    p.bild(16.0, vec![knopf(ort, false)]);
    p.bild(16.0, vec![]);
    assert_eq!(p.z.auswahlen[0].ordner[0].pfad, alt);

    // Ohne Entscheidungen ist von ihnen auch nicht die Rede.
    p.z.auswahlen[0] = ohne;
    mit_hinweisen(&mut p, gelesen(alle));
    p.ruhen();
    let text = format!("„{name}“ steht jetzt anstelle des fehlenden Ordners.");
    assert!(texte(&p).contains(&text));
    let ort = rueckgaengig_ort(&p);
    p.bild(16.0, vec![Event::PointerMoved(ort)]);
    p.bild(16.0, vec![knopf(ort, true)]);
    p.bild(16.0, vec![knopf(ort, false)]);
    p.bild(16.0, vec![]);
    assert_eq!(p.z.auswahlen[0].ordner[0].pfad, alt);
}
