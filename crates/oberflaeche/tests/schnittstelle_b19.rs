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
fn ordner_ersetzen_meldung_nennt_fehlende_und_laesst_sich_zuruecknehmen() {
    use kern::befehl::Meldung;

    let mut p = Programm::neu("start");
    let id = p.z.auswahlen[0].id.clone();
    let alt = p.z.auswahlen[0].ordner[0].pfad.clone();
    let mut neue_fotos = p.z.bestand[&alt].clone();
    let neu = "E:\\Ersatz\\Sommer";
    // Nur ein Foto im neuen Ordner, mit neuem Pfad
    neue_fotos.truncate(1);
    let alt_pfad = neue_fotos[0].pfad.to_string_lossy();
    let relativ = alt_pfad
        .strip_prefix(&alt)
        .and_then(|rest| rest.strip_prefix(['\\', '/']))
        .unwrap()
        .to_owned();
    let alt_id = neue_fotos[0].id.als_text().to_owned();
    let (_, abdruck) = alt_id
        .rsplit_once('|')
        .and_then(|(vor, _)| {
            let (pfad, _) = vor.rsplit_once('|')?;
            Some((pfad, &alt_id[pfad.len() + 1..]))
        })
        .unwrap();
    let (groesse, geaendert) = abdruck.split_once('|').unwrap();
    let neu_pfad = format!("{neu}\\{relativ}");
    neue_fotos[0].pfad = neu_pfad.clone().into();
    neue_fotos[0].id = kern::auswahl::FotoId::neu(
        &neu_pfad,
        groesse.parse().unwrap(),
        geaendert.parse().unwrap(),
    );

    // Zwei entschiedene Fotos im alten Ordner, eines fehlt im neuen
    let fehlend_alt = p.z.bestand[&alt][1].id.clone();
    let da_alt = p.z.bestand[&alt][0].id.clone();
    p.z.auswahlen[0].fotos.clear();
    p.z.auswahlen[0].fotos.insert(
        da_alt,
        kern::auswahl::FotoStand {
            entscheidung: Some(kern::auswahl::Entscheidung::Ja),
            ..Default::default()
        },
    );
    p.z.auswahlen[0].fotos.insert(
        fehlend_alt,
        kern::auswahl::FotoStand {
            entscheidung: Some(kern::auswahl::Entscheidung::Nein),
            ..Default::default()
        },
    );
    p.z.bestand.remove(&alt);

    mit_hinweisen(
        &mut p,
        Befehl::Gemeldet(Meldung::OrdnerFuerErsatzGelesen {
            auswahl: id,
            alt: alt.clone(),
            ordner: neu.into(),
            fotos: neue_fotos,
        }),
    );
    p.ruhen();
    assert_eq!(p.z.auswahlen[0].ordner[0].pfad, neu);
    assert!(
        texte(&p).contains(&"„Sommer“ ist wieder da. 1 Foto wurde dort nicht gefunden.".into()),
        "{:?}",
        texte(&p)
    );
    let knopf_ort = rueckgaengig_ort(&p);
    p.bild(16.0, vec![Event::PointerMoved(knopf_ort)]);
    p.bild(16.0, vec![knopf(knopf_ort, true)]);
    p.bild(16.0, vec![knopf(knopf_ort, false)]);
    p.bild(16.0, vec![]);
    assert_eq!(p.z.auswahlen[0].ordner[0].pfad, alt);
}
