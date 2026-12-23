//! Zähler, Ordnerliste und Hinweise, mit echten Klicks und Tasten.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod programm;

use egui::{Event, Key, Modifiers, Pos2, RawInput, Rect, accesskit, pos2, vec2};
use kern::{
    auswahl::{Entscheidung, FotoId, OrdnerWahl},
    befehl::Befehl,
    einstellungen::Uebergaenge,
    zustand::{Ansicht, FotoInfo, Werkzeug},
};
use oberflaeche::kennung::{Merkmal, aufgezeichnet};
use programm::{GROESSE, MITTE, Programm, beispiel::foto, knopf, taste};

/// Das kleinste Fenster ohne Titelleiste
const KLEIN: Rect = Rect {
    min: Pos2::ZERO,
    max: pos2(980.0, 588.0),
};

fn aussuchen() -> Programm {
    let mut p = Programm::neu("aussuchen");
    p.ruhen();
    p
}

fn teile(p: &Programm) -> Vec<Merkmal> {
    aufgezeichnet(&p.ctx)
}

fn texte(p: &Programm) -> Vec<String> {
    let teile = teile(p).into_iter();
    teile.filter_map(|m| Some(m.text?.text)).collect()
}

fn steht_da(p: &Programm, text: &str) -> bool {
    texte(p).iter().any(|t| t == text)
}

/// Der Zähler. „Ansehen“ hat auch der Schritt in der Mitte, der liegt weiter links.
fn zaehler(p: &Programm) -> Option<Rect> {
    let teile = teile(p).into_iter();
    let mut alle: Vec<_> = teile.filter(|m| m.teil == "go:ansehen").collect();
    alle.retain(|m| m.lage.height() > 40.0 && m.lage.top() < 60.0);
    alle.first().map(|m| m.lage)
}

fn druecken(p: &mut Programm, ort: Pos2) {
    p.bild(16.0, vec![Event::PointerMoved(ort)]);
    p.bild(16.0, vec![knopf(ort, true)]);
    p.bild(16.0, vec![knopf(ort, false)]);
    p.bild(16.0, vec![Event::PointerMoved(MITTE)]);
}

fn klick(p: &mut Programm, teil: &str) {
    let ort = p.lage(teil).unwrap_or_else(|| panic!("{teil} fehlt"));
    druecken(p, ort.center());
}

/// Mit Tab bis zu einem Bauteil.
fn tab_bis(p: &mut Programm, teil: &str) {
    for _ in 0..60 {
        p.bild(16.0, taste(Key::Tab, Modifiers::NONE));
        p.bild(16.0, vec![]);
        if gewaehlt(p).as_deref() == Some(teil) {
            return;
        }
    }
    panic!("{teil} ist mit Tab nicht zu erreichen");
}

/// Alles, was ein Vorleseprogramm vom nächsten Bild erfährt.
fn vorgelesen(p: &mut Programm) -> accesskit::TreeUpdate {
    p.ctx.enable_accesskit();
    p.ms += 16.0;
    let eingabe = RawInput {
        screen_rect: Some(GROESSE),
        time: Some(p.ms / 1000.0),
        ..Default::default()
    };
    let (fenster, z, bilder) = (&mut p.fenster, &p.z, &p.bilder);
    let mut aus = p.ctx.run_ui(eingabe, |ui| {
        fenster.zeichnen(ui, z, bilder);
    });
    aus.textures_delta.clear();
    aus.platform_output.accesskit_update.unwrap()
}

/// Kennung dessen, was die Tastatur gerade bedient.
fn gewaehlt(p: &mut Programm) -> Option<String> {
    let baum = vorgelesen(p);
    let knoten = baum.nodes.iter().find(|(id, _)| *id == baum.focus)?;
    knoten.1.author_id().map(str::to_owned)
}

/// Name eines Bauteils für Vorleseprogramme.
fn name(p: &mut Programm, teil: &str) -> Option<String> {
    let baum = vorgelesen(p);
    let mut knoten = baum.nodes.iter().map(|(_, k)| k);
    let hier = knoten.find(|k| k.author_id() == Some(teil) && k.label() != Some("Ansehen"))?;
    hier.label().map(str::to_owned)
}

/// Ändert, was über das Foto bekannt ist, das gerade dran ist.
fn aendern(p: &mut Programm, tun: impl FnOnce(&mut FotoInfo)) {
    let hier = p.aktuell();
    let mut fotos = p.z.bestand.values_mut().flatten();
    tun(fotos.find(|f| f.id == hier).unwrap());
}

fn zeigen(p: &mut Programm, nummer: usize) {
    p.tun(Befehl::FotoZeigen(foto(nummer).id));
    p.ruhen();
}

fn hinweise(p: &Programm) -> Vec<String> {
    let leiste = p.lage("bar unten");
    let Some(leiste) = leiste.filter(|l| l.top() < 100.0) else {
        return Vec::new();
    };
    let drin = |m: &Merkmal| m.teil == "text" && leiste.contains_rect(m.lage);
    let teile = teile(p).into_iter().filter(drin);
    teile.filter_map(|m| Some(m.text?.text)).collect()
}

/// Zum Foto, das dran ist, gibt es in „Sommer am Meer“ schon ein behaltenes.
fn mit_gleichem() -> (Programm, FotoId) {
    let mut p = aussuchen();
    let anderes = foto(0).id;
    p.bilder
        .schon_behalten_setzen(&p.aktuell(), Some(anderes.clone()));
    p.ruhen();
    (p, anderes)
}

// ---- Hinweise ----

#[test]
fn ohne_anlass_steht_kein_hinweis_da() {
    let p = aussuchen();
    assert!(hinweise(&p).is_empty(), "{:?}", hinweise(&p));
}

#[test]
fn aehnliche_zaehlen_nur_offene_und_fuehren_zum_vergleich() {
    let mut p = aussuchen();
    zeigen(&mut p, 2);
    assert_eq!(hinweise(&p), ["3 fast gleiche Fotos", "Vergleichen"]);
    let leiste = p.lage("bar unten").unwrap();
    assert!((leiste.center().x - 640.0).abs() < 0.6, "{leiste}");
    let mut q = aussuchen();
    zeigen(&mut q, 2);
    klick(&mut p, "serie");
    assert_eq!(p.z.vergleich.as_ref().unwrap().fotos.len(), 3);
    q.bild(16.0, taste(Key::S, Modifiers::NONE));
    assert!(q.z.vergleich.is_some());

    let mut p = aussuchen();
    zeigen(&mut p, 2);
    p.tun(Befehl::Entscheiden(Entscheidung::Nein));
    p.ruhen();
    // Das nächste gehört auch dazu
    assert_eq!(hinweise(&p)[0], "2 fast gleiche Fotos");
    p.tun(Befehl::Entscheiden(Entscheidung::Nein));
    p.ruhen();
    assert_eq!(p.aktuell(), foto(4).id);
    assert_eq!(hinweise(&p), ["Leicht verwackelt"], "allein nicht ähnlich");
}

#[test]
fn verwackelt_steht_vor_den_aehnlichen() {
    let mut p = aussuchen();
    zeigen(&mut p, 4);
    assert_eq!(
        hinweise(&p),
        ["Leicht verwackelt", "3 fast gleiche Fotos", "Vergleichen"]
    );
}

#[test]
fn zu_klein_nennt_beide_groessen() {
    let mut p = aussuchen();
    let rahmen = p.auswahl().rahmen.clone();
    aendern(&mut p, |f| {
        (f.breite, f.hoehe) = (rahmen.breite * 3 / 4, rahmen.hoehe * 3 / 4);
    });
    p.ruhen();
    assert!(hinweise(&p).is_empty(), "drei Viertel reichen");
    aendern(&mut p, |f| (f.breite, f.hoehe) = (1200, 800));
    p.ruhen();
    let text = format!(
        "Zu klein: 1200 × 800 für {} × {}",
        rahmen.breite, rahmen.hoehe
    );
    assert_eq!(hinweise(&p), [text]);
}

#[test]
fn ohne_aufnahmedatum_steht_da_welcher_tag_gilt() {
    let mut p = aussuchen();
    aendern(&mut p, |f| f.aufnahme_bekannt = false);
    p.ruhen();
    assert_eq!(hinweise(&p), ["Kein Aufnahmedatum, nehme 04.09.2025"]);
    // Solange das Foto noch nicht gelesen ist, steht nichts davon fest
    aendern(&mut p, |f| (f.breite, f.hoehe) = (0, 0));
    p.ruhen();
    assert!(hinweise(&p).is_empty());
}

#[test]
fn hoechstens_zwei_nach_rang() {
    let (mut p, anderes) = mit_gleichem();
    aendern(&mut p, |f| {
        f.aufnahme_bekannt = false;
        (f.breite, f.hoehe) = (1200, 800);
    });
    p.ruhen();
    let da = hinweise(&p);
    assert_eq!(da.len(), 2, "{da:?}");
    assert!(da[0].starts_with("Zu klein") && da[1] == "Schon behalten");

    aendern(&mut p, |f| f.verwackelt = true);
    p.ruhen();
    assert_eq!(hinweise(&p), ["Leicht verwackelt", "Schon behalten"]);

    p.bilder
        .schon_behalten_setzen(&foto(4).id, Some(anderes.clone()));
    zeigen(&mut p, 4);
    let erste = ["Leicht verwackelt", "3 fast gleiche Fotos", "Vergleichen"];
    assert_eq!(hinweise(&p), erste);

    p.bilder.schon_behalten_setzen(&foto(2).id, Some(anderes));
    zeigen(&mut p, 2);
    let erste = ["3 fast gleiche Fotos", "Vergleichen", "Schon behalten"];
    assert_eq!(hinweise(&p), erste);
}

#[test]
fn hinweise_weichen_einem_werkzeug_und_der_vollansicht() {
    let mut p = aussuchen();
    zeigen(&mut p, 4);
    for werkzeug in [Werkzeug::Zuschnitt, Werkzeug::Anpassen, Werkzeug::Text] {
        p.tun(Befehl::WerkzeugOeffnen(werkzeug));
        p.ruhen();
        assert!(!steht_da(&p, "Leicht verwackelt"), "{werkzeug:?}");
        p.tun(Befehl::WerkzeugSchliessen);
        p.ruhen();
        assert!(steht_da(&p, "Leicht verwackelt"));
    }
    p.tun(Befehl::Vollansicht(true));
    p.ruhen();
    assert!(!steht_da(&p, "Leicht verwackelt"));
}

#[test]
fn leiste_bleibt_beim_wechsel_der_hinweise_in_der_mitte() {
    let mut p = aussuchen();
    zeigen(&mut p, 2);
    let mitte = |p: &Programm| p.lage("bar unten").unwrap().center().x;
    aendern(&mut p, |f| f.verwackelt = true);
    for bild in 0..5 {
        p.bild(16.0, vec![]);
        assert!(
            (mitte(&p) - 640.0).abs() < 0.6,
            "Bild {bild}: {}",
            mitte(&p)
        );
    }
    assert!(steht_da(&p, "Leicht verwackelt"));
}

#[test]
fn halten_auf_schon_behalten_zeigt_das_andere_foto() {
    let (mut p, _) = mit_gleichem();
    assert_eq!(hinweise(&p), ["Schon behalten"]);
    let vorher = (p.aktuell(), p.auswahl().verlauf.len());
    let ort = p.lage("schon-behalten").unwrap().center();
    p.bild(16.0, vec![Event::PointerMoved(ort)]);
    p.bild(16.0, vec![knopf(ort, true)]);
    p.bild(100.0, vec![]);
    assert!(p.lage("anderes-foto").is_none(), "noch zu kurz");
    p.bild(150.0, vec![]);
    p.bild(16.0, vec![]);
    let gross = p.lage("anderes-foto").expect("beim Halten");
    assert!(gross.width() > 800.0, "{gross}");
    assert!(steht_da(&p, "IMG_2034 aus „Sommer am Meer“"));
    // Bleibt, solange man hält, auch wenn der Finger etwas wandert
    for _ in 0..40 {
        p.bild(16.0, vec![Event::PointerMoved(ort + vec2(30.0, 5.0))]);
    }
    assert!(p.lage("anderes-foto").is_some());
    p.bild(16.0, vec![knopf(ort, false)]);
    p.bild(16.0, vec![]);
    p.bild(16.0, vec![]);
    assert!(p.lage("anderes-foto").is_none(), "nach dem Loslassen");
    assert_eq!((p.aktuell(), p.auswahl().verlauf.len()), vorher);
}

#[test]
fn klick_auf_schon_behalten_laesst_das_andere_foto_stehen() {
    let (mut p, _) = mit_gleichem();
    klick(&mut p, "schon-behalten");
    p.ruhen();
    assert!(p.lage("anderes-foto").is_some());
    // Keine Taste entscheidet über das Foto dahinter
    let vorher = (p.aktuell(), p.auswahl().verlauf.len());
    for key in [Key::ArrowRight, Key::ArrowLeft, Key::Z, Key::G] {
        p.bild(16.0, taste(key, Modifiers::NONE));
    }
    assert_eq!((p.aktuell(), p.auswahl().verlauf.len()), vorher);
    assert!(p.z.werkzeug.is_none() && p.z.ansicht == Ansicht::Aussuchen);
    p.bild(16.0, taste(Key::Escape, Modifiers::NONE));
    p.bild(16.0, vec![]);
    assert!(p.lage("anderes-foto").is_none());
    assert_eq!(p.z.ansicht, Ansicht::Aussuchen, "Esc schließt nur das Foto");
    // Danach gelten die Tasten wieder
    p.bild(16.0, taste(Key::ArrowLeft, Modifiers::NONE));
    assert_eq!(p.auswahl().verlauf.len(), vorher.1 + 1);

    // Auch ein Klick schließt es
    let (mut p, _) = mit_gleichem();
    klick(&mut p, "schon-behalten");
    p.ruhen();
    druecken(&mut p, MITTE);
    p.bild(16.0, vec![]);
    assert!(p.lage("anderes-foto").is_none());
}

#[test]
fn schon_behalten_mit_der_tastatur() {
    let (mut p, _) = mit_gleichem();
    tab_bis(&mut p, "schon-behalten");
    p.bild(16.0, taste(Key::Enter, Modifiers::NONE));
    p.ruhen();
    assert!(p.lage("anderes-foto").is_some());
    assert_eq!(
        name(&mut p, "anderes-foto").as_deref(),
        Some("IMG_2034 aus „Sommer am Meer“")
    );
    p.bild(16.0, taste(Key::Enter, Modifiers::NONE));
    p.bild(16.0, vec![]);
    p.bild(16.0, vec![]);
    assert!(p.lage("anderes-foto").is_none());
    assert_eq!(gewaehlt(&mut p).as_deref(), Some("schon-behalten"));
}

#[test]
fn schon_behalten_nur_solange_es_stimmt() {
    let (mut p, anderes) = mit_gleichem();
    p.tun(Befehl::BildEntfernen(anderes));
    p.ruhen();
    assert!(hinweise(&p).is_empty(), "das andere ist kein Ja mehr");
}

#[test]
fn auf_der_leiste_wischt_niemand() {
    let mut p = aussuchen();
    zeigen(&mut p, 4);
    let hier = p.aktuell();
    for teil in ["bar unten", "serie"] {
        let ort = p.lage(teil).unwrap().left_center() + vec2(12.0, 0.0);
        p.bild(16.0, vec![Event::PointerMoved(ort)]);
        p.bild(16.0, vec![knopf(ort, true)]);
        for i in 1..=15 {
            let weiter = ort + vec2(20.0 * i as f32, 0.0);
            p.bild(16.0, vec![Event::PointerMoved(weiter)]);
        }
        p.bild(16.0, vec![knopf(ort + vec2(300.0, 0.0), false)]);
        p.ruhen();
        assert_eq!(p.aktuell(), hier, "{teil}");
        assert!(p.z.vergleich.is_none(), "{teil}");
    }
}

// ---- Zähler ----

fn stapel(p: &Programm) -> usize {
    teile(p).iter().filter(|m| m.teil == "mini").count()
}

#[test]
fn zaehler_zaehlt_mit_und_das_foto_fliegt_dorthin() {
    let mut p = aussuchen();
    let vorher = zaehler(&p).unwrap();
    assert!(steht_da(&p, "2") && steht_da(&p, "von 8"));
    assert_eq!(stapel(&p), 2);
    let platz = p.fenster.fluege.zuletzt("stapel").unwrap();
    assert!(vorher.contains_rect(platz), "{platz} in {vorher}");
    p.bild(16.0, taste(Key::ArrowRight, Modifiers::NONE));
    p.bild(16.0, vec![]);
    p.bild(16.0, vec![]);
    assert!(p.fenster.fluege.laeuft());
    assert!(steht_da(&p, "3"));
    p.ruhen();
    assert_eq!(stapel(&p), 3);
    for _ in 0..2 {
        p.bild(16.0, taste(Key::ArrowRight, Modifiers::NONE));
        p.ruhen();
    }
    assert!(steht_da(&p, "5"));
    assert_eq!(stapel(&p), 3, "höchstens drei");
    p.bild(16.0, taste(Key::Backspace, Modifiers::NONE));
    p.ruhen();
    assert!(steht_da(&p, "4"));
    assert_eq!(
        name(&mut p, "go:ansehen").as_deref(),
        Some("4 von 8 behalten, ansehen")
    );
}

#[test]
fn zaehler_oeffnet_die_behaltenen() {
    let mut p = aussuchen();
    let ort = zaehler(&p).unwrap().center();
    druecken(&mut p, ort);
    assert_eq!(p.z.ansicht, Ansicht::Ansehen);
    let mut p = aussuchen();
    // Der erste Treffer ist der Schritt in der Mitte oder der Zähler, beide öffnen „Ansehen“
    for _ in 0..60 {
        p.bild(16.0, taste(Key::Tab, Modifiers::NONE));
        let baum = vorgelesen(&mut p);
        let hier = baum.nodes.iter().find(|(id, _)| *id == baum.focus);
        if hier.is_some_and(|(_, k)| k.label() == Some("2 von 8 behalten, ansehen")) {
            p.bild(16.0, taste(Key::Enter, Modifiers::NONE));
            p.bild(16.0, vec![]);
            assert_eq!(p.z.ansicht, Ansicht::Ansehen);
            return;
        }
    }
    panic!("mit Tab nicht zu erreichen");
}

#[test]
fn ohne_zielmenge_nur_die_zahl_und_ohne_ja_ein_leerer_platz() {
    let mut p = aussuchen();
    assert!(p.lage("ring").is_some());
    p.tun(Befehl::ZielmengeAn(false));
    p.ruhen();
    assert!(p.lage("ring").is_none() && !steht_da(&p, "von 8"));
    assert!(p.lage("leer").is_none());
    for nr in [0, 1] {
        p.tun(Befehl::BildEntfernen(foto(nr).id));
    }
    p.ruhen();
    assert!(steht_da(&p, "0") && p.lage("leer").is_some());
    assert_eq!(
        name(&mut p, "go:ansehen").as_deref(),
        Some("0 behalten, ansehen")
    );
}

#[test]
fn ring_federt_einmal_wenn_die_zielmenge_erreicht_ist() {
    let mut p = aussuchen();
    p.tun(Befehl::ZielmengeSetzen(3));
    p.ruhen();
    let ruhig = p.lage("ring").unwrap();
    p.tun(Befehl::Entscheiden(Entscheidung::Ja));
    let mut groesste = 0.0_f32;
    for _ in 0..60 {
        p.bild(16.0, vec![]);
        groesste = groesste.max(p.lage("ring").unwrap().width());
    }
    assert!(groesste > 30.0, "{groesste}");
    assert!((p.lage("ring").unwrap().width() - ruhig.width()).abs() < 0.01);
    p.tun(Befehl::Entscheiden(Entscheidung::Ja));
    for _ in 0..60 {
        p.bild(16.0, vec![]);
        assert!(p.lage("ring").unwrap().width() < 24.1, "nur einmal");
    }
}

// ---- Ordnerliste ----

fn liste() -> Programm {
    let mut p = aussuchen();
    klick(&mut p, "pop:ordner");
    p.ruhen();
    p
}

#[test]
fn ordner_zeigen_ihren_fortschritt_und_ein_klick_springt() {
    let mut p = liste();
    for text in [
        "2 von 6 entschieden",
        "Hier bist du gerade, 1 von 3 entschieden",
        "0 von 3 entschieden",
        "0 von 2 entschieden",
    ] {
        assert!(steht_da(&p, text), "{text}: {:?}", texte(&p));
    }
    // Zum ersten offenen Foto, die ersten zwei sind entschieden
    klick(&mut p, "spring:0");
    p.ruhen();
    assert_eq!(p.aktuell(), foto(2).id);
    assert!(p.lage("pop").is_none(), "danach ist die Liste zu");
    assert_eq!(
        name(&mut p, "pop:ordner").as_deref(),
        Some("Ordner: Sommer am Meer")
    );
}

#[test]
fn erledigter_ordner_hat_einen_haken() {
    let mut p = liste();
    let symbole = |p: &Programm| {
        let zeile = p.lage("spring:3").unwrap();
        let teile = teile(p);
        let drin = teile
            .iter()
            .filter(|m| m.teil == "symbol" && zeile.contains_rect(m.lage));
        drin.count()
    };
    assert_eq!(symbole(&p), 0);
    for nr in [12, 13] {
        p.tun(Befehl::FotoZeigen(foto(nr).id));
        p.tun(Befehl::Entscheiden(Entscheidung::Nein));
    }
    p.ruhen();
    assert!(steht_da(&p, "2 von 2 entschieden"));
    assert_eq!(symbole(&p), 1);
}

#[test]
fn ordner_ohne_passende_fotos_und_nicht_gewaehlte() {
    let mut p = aussuchen();
    let id = p.z.offen.clone().unwrap();
    let auswahl = p.z.auswahlen.iter_mut().find(|a| a.id == id).unwrap();
    auswahl.ordner[3].gewaehlt = false;
    auswahl.ordner.push(OrdnerWahl::neu("D:\\Fotos\\Leer"));
    klick(&mut p, "pop:ordner");
    p.ruhen();
    assert!(!steht_da(&p, "Winter"));
    assert!(steht_da(&p, "Leer") && steht_da(&p, "Keine passenden Fotos"));
    let hier = p.aktuell();
    klick(&mut p, "spring:3");
    assert_eq!(p.aktuell(), hier);
}

#[test]
fn zielmenge_in_der_liste() {
    let mut p = liste();
    klick(&mut p, "zielz:1");
    p.ruhen();
    assert_eq!(p.auswahl().ziel, Some(9));
    assert!(steht_da(&p, "von 9"), "der Zähler weiß es sofort");
    klick(&mut p, "zielan");
    p.ruhen();
    assert_eq!(p.auswahl().ziel, None);
    assert!(p.lage("zielz:1").is_none());
    klick(&mut p, "zielan");
    p.ruhen();
    assert_eq!(p.auswahl().ziel, Some(9), "die Zahl bleibt gemerkt");
}

fn tippen(p: &mut Programm, text: &str) {
    for zeichen in text.chars() {
        p.bild(16.0, vec![Event::Text(zeichen.into())]);
    }
}

#[test]
fn ort_gehoert_zum_ordner_des_fotos() {
    let mut p = liste();
    let ort = |p: &Programm, nr: usize| p.auswahl().ordner[nr].ort.clone();
    let feld = |p: &Programm| {
        let mut teile = teile(p).into_iter().filter(|m| m.teil == "feld");
        teile.next_back().unwrap().lage.center()
    };
    let hin = feld(&p);
    druecken(&mut p, hin);
    p.bild(16.0, taste(Key::A, Modifiers::COMMAND));
    tippen(&mut p, "Oberstdorf j n");
    assert_eq!(ort(&p, 1), "Oberstdorf j n");
    assert_eq!(p.aktuell(), foto(7).id, "Buchstaben sind hier keine Tasten");
    tippen(&mut p, &"x".repeat(80));
    assert_eq!(ort(&p, 1).chars().count(), 60);
    klick(&mut p, "spring:2");
    p.ruhen();
    klick(&mut p, "pop:ordner");
    p.ruhen();
    assert!(steht_da(&p, "Ort für „Garten und Wald“"));
    let hin = feld(&p);
    druecken(&mut p, hin);
    p.bild(16.0, taste(Key::Z, Modifiers::COMMAND));
    p.bild(16.0, vec![]);
    assert_eq!(ort(&p, 2), "Zuhause", "Strg+Z holt keinen fremden Ort");
}

#[test]
fn grundeinstellung_und_alles_mit_der_tastatur() {
    let mut p = liste();
    klick(&mut p, "go:ordner");
    p.ruhen();
    assert_eq!(p.z.ansicht, Ansicht::Ordner);
    assert!(p.lage("pop").is_none());

    let mut p = aussuchen();
    tab_bis(&mut p, "pop:ordner");
    p.bild(16.0, taste(Key::Enter, Modifiers::NONE));
    p.ruhen();
    for teil in [
        "spring:0",
        "spring:1",
        "spring:2",
        "spring:3",
        "zielan",
        "zielz:-1",
        "zielz:wert",
        "zielz:1",
        "ordnerliste-ort",
        "go:ordner",
    ] {
        p.bild(16.0, taste(Key::Tab, Modifiers::NONE));
        p.bild(16.0, vec![]);
        assert_eq!(gewaehlt(&mut p).as_deref(), Some(teil));
    }
    p.bild(16.0, taste(Key::Escape, Modifiers::NONE));
    p.ruhen();
    assert!(p.lage("pop").is_none());
    assert_eq!(p.z.ansicht, Ansicht::Aussuchen);
    assert_eq!(gewaehlt(&mut p).as_deref(), Some("pop:ordner"));
    p.bild(16.0, taste(Key::Enter, Modifiers::NONE));
    p.ruhen();
    tab_bis(&mut p, "spring:3");
    assert_eq!(
        name(&mut p, "spring:3").as_deref(),
        Some("Winter, 0 von 2 entschieden")
    );
    p.bild(16.0, taste(Key::Enter, Modifiers::NONE));
    p.ruhen();
    assert_eq!(p.aktuell(), foto(12).id);
}

// ---- Kleines Fenster ----

fn klein(p: &mut Programm, events: Vec<Event>) {
    p.ms += 16.0;
    let eingabe = RawInput {
        screen_rect: Some(KLEIN),
        time: Some(p.ms / 1000.0),
        events,
        ..Default::default()
    };
    let (fenster, z, bilder) = (&mut p.fenster, &p.z, &p.bilder);
    let mut befehle = Vec::new();
    let mut aus = p.ctx.run_ui(eingabe, |ui| {
        befehle = fenster.zeichnen(ui, z, bilder);
    });
    aus.textures_delta.clear();
    for befehl in befehle {
        p.tun(befehl);
    }
}

#[test]
fn im_kleinsten_fenster_ist_nichts_abgeschnitten() {
    let (mut p, anderes) = mit_gleichem();
    p.z.einstellungen.aussehen.uebergaenge = Uebergaenge::Aus;
    p.bilder
        .schon_behalten_setzen(&foto(2).id, Some(anderes.clone()));
    p.tun(Befehl::FotoZeigen(foto(2).id));
    p.tun(Befehl::ZielmengeSetzen(9999));
    for _ in 0..5 {
        klein(&mut p, vec![]);
    }
    let zahl = zaehler(&p).unwrap();
    assert!(p.lage("ring").is_none());
    assert!(steht_da(&p, "von 9999"));
    let leiste = p.lage("bar unten").unwrap();
    assert!(KLEIN.contains_rect(zahl) && KLEIN.contains_rect(leiste));
    // Der Zähler rückt den Schritten in der Mitte nicht zu nah
    let schritte = p.lage("bar nav").unwrap();
    assert!(!schritte.intersects(zahl), "{schritte} und {zahl}");

    // Die zwei breitesten Hinweise zusammen
    aendern(&mut p, |f| {
        (f.breite, f.hoehe) = (1200, 800);
        f.aufnahme_bekannt = false;
        f.aehnlich = None;
    });
    p.bilder.schon_behalten_setzen(&foto(2).id, None);
    let id = p.z.offen.clone().unwrap();
    let auswahl = p.z.auswahlen.iter_mut().find(|a| a.id == id).unwrap();
    (auswahl.rahmen.breite, auswahl.rahmen.hoehe) = (20_000, 20_000);
    for _ in 0..5 {
        klein(&mut p, vec![]);
    }
    assert_eq!(hinweise(&p).len(), 2);
    let leiste = p.lage("bar unten").unwrap();
    assert!(KLEIN.shrink(14.0).contains_rect(leiste), "{leiste}");

    let ort = p.lage("pop:ordner").unwrap().center();
    klein(&mut p, vec![Event::PointerMoved(ort), knopf(ort, true)]);
    klein(&mut p, vec![knopf(ort, false)]);
    for _ in 0..5 {
        klein(&mut p, vec![]);
    }
    let feld = p.lage("pop").unwrap();
    assert!(KLEIN.contains_rect(feld), "{feld}");
    // Was unten übersteht, lässt sich herrollen
    let ort = feld.center();
    klein(&mut p, vec![Event::PointerMoved(ort)]);
    for _ in 0..40 {
        let rad = Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -60.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        };
        klein(&mut p, vec![rad]);
    }
    for _ in 0..30 {
        klein(&mut p, vec![]);
    }
    let knopf = teile(&p)
        .into_iter()
        .find(|m| m.teil == "go:ordner" && m.lage.height() == 40.0);
    let knopf = knopf.unwrap().lage;
    assert!(feld.contains_rect(knopf), "{knopf} in {feld}");
}

#[test]
fn ohne_uebergaenge_steht_alles_sofort() {
    let mut p = aussuchen();
    p.z.einstellungen.aussehen.uebergaenge = Uebergaenge::Aus;
    p.bild(16.0, vec![]);
    p.tun(Befehl::FotoZeigen(foto(4).id));
    p.bild(16.0, vec![]);
    assert_eq!(hinweise(&p).len(), 3);
    assert_eq!(p.lage("bar unten").unwrap().top(), 66.0);
}

#[test]
fn neue_auswahl_bringt_ihren_eigenen_zaehler_mit() {
    let mut p = aussuchen();
    let oma = p.z.auswahlen.iter().find(|a| a.name.contains("Oma"));
    let oma = oma.unwrap().id.clone();
    p.tun(Befehl::Startseite);
    p.ruhen();
    assert!(zaehler(&p).is_none());
    p.tun(Befehl::Weitermachen(oma));
    p.ruhen();
    assert!(steht_da(&p, "2") && !steht_da(&p, "von 8"));
    assert_eq!(stapel(&p), 2);
}
