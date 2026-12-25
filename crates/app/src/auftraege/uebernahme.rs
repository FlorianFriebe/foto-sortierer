//! Stand aus dem Bilderrahmen-Swiper holen (E45). Er wird dabei nur gelesen.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use ablage::uebernahme::{Quelle, finden, uebernehmen, zielordner_schuetzen};
use bild::laden::Bedarf;
use kern::befehl::{Befehl, Hinweis, Meldung};
use kern::einstellungen::Einstellungen;
use kern::uebernahme::Uebernahme;
use oberflaeche::tasten::{Aktion, Kuerzel};

use super::{Rueckweg, Werkzeug};
use crate::arbeiter::werkstatt::fremd;

/// Sieht nach, wo der Vorgänger ablegt und ob es noch etwas zu übernehmen gibt. Die Startseite
/// wartet nicht darauf.
pub fn suchen(quelle: &Quelle, fertig: bool, rueckweg: &Rueckweg) {
    let quelle = quelle.clone();
    rueckweg.im_hintergrund(move |weg| {
        zielordner_schuetzen(&quelle);
        if fertig {
            return;
        }
        let fund = catch_unwind(AssertUnwindSafe(|| finden(&quelle)));
        match fund {
            Ok(fund) if fund.ist_leer() => {}
            Ok(fund) => weg.befehl(Befehl::Gemeldet(Meldung::VorgaengerGefunden(fund))),
            Err(_) => weg.fehler("Der Stand des Bilderrahmen-Swipers ließ sich nicht lesen."),
        }
    });
}

pub fn ausfuehren(w: &mut Werkzeug<'_>) {
    let Some(quelle) = w.vorgaenger.cloned() else {
        let text = "Hier ist kein Stand aus dem Bilderrahmen-Swiper.";
        return w.hinweise.push(Hinweis::Fehler(text.into()));
    };
    w.rueckweg.im_hintergrund(move |weg| {
        let alles = catch_unwind(AssertUnwindSafe(|| lesen(&quelle)));
        // Ohne Antwort bliebe die Karte bei „Wird übernommen“ stehen.
        let alles = alles.unwrap_or_else(|_| {
            Err("Beim Übernehmen ging etwas schief. Es ist nichts dazugekommen.".into())
        });
        let meldung = match alles {
            Ok(alles) => {
                for satz in &alles.rest {
                    tracing::warn!("Aus dem Bilderrahmen-Swiper: {satz}");
                }
                Meldung::VorgaengerGelesen(Box::new(alles))
            }
            Err(grund) => {
                tracing::warn!("Bilderrahmen-Swiper: {grund}");
                Meldung::VorgaengerUnlesbar(grund)
            }
        };
        weg.befehl(Befehl::Gemeldet(meldung));
    });
}

fn lesen(quelle: &Quelle) -> Result<Uebernahme, String> {
    let jetzt = chrono::Local::now().naive_local();
    let mut alles = uebernehmen(quelle, &masse, jetzt)?;
    tasten_uebersetzen(&mut alles.einstellungen, &mut alles.rest);
    Ok(alles)
}

/// Breite und Höhe, so wie das Foto aufrecht aussieht. HEIC und AVIF verraten sie erst beim Laden.
fn masse(foto: &Path) -> Option<(u32, u32)> {
    let kopf = bild::aufnahme::kopf(foto).ok()?;
    kopf.groesse.or_else(|| {
        let geladen = bild::laden::laden(foto, Bedarf::Hoechstens(64), &fremd);
        Some(geladen.ok()?.groesse)
    })
}

/// Schreibt die Tasten so, wie sie hier heißen. Was hier nicht geht, wird genannt.
fn tasten_uebersetzen(einstellungen: &mut Einstellungen, rest: &mut Vec<String>) {
    for (schluessel, namen) in std::mem::take(&mut einstellungen.tasten) {
        let Some(aktion) = Aktion::ALLE
            .into_iter()
            .find(|a| a.schluessel() == schluessel)
        else {
            rest.push(format!("Tasten für „{schluessel}“ gibt es hier nicht."));
            continue;
        };
        let (mut tasten, mut weg) = (Vec::new(), Vec::new());
        for name in &namen {
            match Kuerzel::lesen(name).filter(|t| t.benannt() && !t.fest()) {
                Some(taste) if tasten.contains(&taste) => {}
                Some(taste) if tasten.len() < aktion.plaetze() => tasten.push(taste),
                Some(taste) => weg.push(taste.text()),
                None => weg.push(name.clone()),
            }
        }
        if !weg.is_empty() {
            rest.push(format!(
                "Diese Taste geht hier nicht für „{}“: {}.",
                aktion.name(),
                weg.join(", ")
            ));
        }
        // Geht hier keine davon, gilt weiter die Vorgabe.
        if (namen.is_empty() || !tasten.is_empty()) && tasten != aktion.vorgabe() {
            let tasten = tasten.into_iter().map(Kuerzel::text).collect();
            einstellungen.tasten.insert(schluessel, tasten);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uebersetzt(alte: &[(&str, &[&str])]) -> (Einstellungen, Vec<String>) {
        let mut e = Einstellungen::default();
        for (aktion, tasten) in alte {
            let tasten = tasten.iter().map(|t| (*t).to_owned()).collect();
            e.tasten.insert((*aktion).to_owned(), tasten);
        }
        let mut rest = Vec::new();
        tasten_uebersetzen(&mut e, &mut rest);
        (e, rest)
    }

    #[test]
    fn tasten_heissen_wie_hier() {
        let (e, rest) = uebersetzt(&[
            ("ja", &["J", "ArrowUp"]),
            ("nein", &["ArrowLeft", "A"]),
            ("text", &[]),
        ]);
        assert_eq!(rest, [""; 0]);
        let ja = Aktion::Ja.tasten(&e);
        let namen: Vec<_> = ja.iter().map(|t| t.text()).collect();
        assert_eq!(e.tasten["ja"], namen, "gespeichert wie selbst vergeben");
        assert_eq!(namen.len(), 2);
        assert!(!e.tasten.contains_key("nein"), "das ist hier die Vorgabe");
        assert!(Aktion::ALLE.iter().any(|a| a.schluessel() == "text"));
        assert!(e.tasten["text"].is_empty(), "bewusst ohne Taste");
    }

    #[test]
    fn was_hier_nicht_geht_wird_genannt() {
        let (e, rest) = uebersetzt(&[("ja", &["Enter", "Quatsch"]), ("rueckgaengig", &["U", "Z"])]);
        assert!(!e.tasten.contains_key("ja"), "die Vorgabe gilt weiter");
        assert_eq!(e.tasten["rueckgaengig"], ["U"]);
        assert_eq!(rest.len(), 2);
        assert!(rest[0].contains("Enter, Quatsch"), "{rest:?}");
        assert!(rest[1].contains(": Z."), "{rest:?}");
    }
}
