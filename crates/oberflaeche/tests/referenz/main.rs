//! Referenzprüfung: vergleicht den Nachbau Zustand für Zustand mit docs/design/zustaende.
//!
//! Jeder Teil der Vorlage gehört zu einem Paket, siehe `bereiche.toml`. Was noch fehlt, steht in
//! `offen/<paket>.txt`. Ist ein Paket fertig, wird seine Datei gelöscht.
//! Vergleichsbilder liegen nach dem Lauf in `target/referenz`.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod bauteile;
mod beispiel;
mod bereiche;
mod bilder;
#[path = "../grafik/mod.rs"]
mod grafik;
mod kopf;
mod tasten;
mod vergleich;
mod vorlage;

use std::collections::BTreeSet;
use std::sync::{
    Mutex, PoisonError,
    atomic::{AtomicUsize, Ordering},
};
use std::time::{Duration, Instant};

use beispiel::Handgriff;
use bereiche::{Bereiche, Offen};
use egui::{Align2, Color32, PointerButton, Rect, Vec2, pos2, vec2};
use egui_kittest::{Harness, kittest::NodeT};
use kern::{
    anwenden::anwenden,
    einstellungen::{Thema, Uebergaenge},
    zustand::Zustand,
};
use oberflaeche::{
    Aussehen,
    bewegung::Takt,
    bilder::Bilder,
    farben::{Farben, rund},
    kennung::{Merkmal, aufgezeichnet, aufzeichnen, kennung, melden},
    rahmen::Fenster,
    schrift::schrift,
};
use vergleich::{Art, Ausnahmen, vergleichen};

fn aussehen(art: &str) -> Aussehen {
    Aussehen {
        farben: Farben::neu(art == "dunkel", Default::default()),
        takt: Takt::neu(Default::default(), false),
        ..Default::default()
    }
}

fn fenster<'a, Z: 'a>(
    groesse: Vec2,
    art: &'static str,
    zeichnen: impl FnMut(&mut egui::Ui, &mut Z) + 'a,
    zustand: Z,
) -> Harness<'a, Z> {
    Harness::builder()
        .with_size(groesse)
        .with_context_setup(move |ctx| {
            oberflaeche::einrichten(ctx, aussehen(art));
            aufzeichnen(ctx);
        })
        .renderer(grafik::rechner())
        .build_ui_state(zeichnen, zustand)
}

fn lage<Z>(fenster: &Harness<'_, Z>, teil: &str) -> Option<egui::Rect> {
    let knoten = fenster
        .root()
        .children_recursive()
        .find(|k| k.accesskit_node().author_id() == Some(teil))?;
    Some(knoten.rect())
}

/// `false`, wenn es das Teil noch nicht gibt.
fn ausfuehren<Z>(fenster: &mut Harness<'_, Z>, handgriff: Handgriff) -> bool {
    let (teil, weg) = match handgriff {
        Handgriff::Klick(teil) => (teil, None),
        Handgriff::Ziehen(teil, weg) => (teil, Some(Vec2::from(weg))),
        Handgriff::Zeigen(teil) => (teil, None),
    };
    let Some(lage) = lage(fenster, teil) else {
        return false;
    };
    let ort = match weg {
        // Dort setzt auch das Werkzeug an, das die Vorlage misst
        Some(_) => lage.left_center() + Vec2::new(lage.width() * 0.35, 0.0),
        None => lage.center(),
    };
    fenster.hover_at(ort);
    fenster.run();
    if matches!(handgriff, Handgriff::Zeigen(_)) {
        return true;
    }
    let knopf = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    fenster.event(knopf(ort, true));
    fenster.run();
    match weg {
        Some(weg) => fenster.hover_at(ort + weg),
        None => {
            fenster.event(knopf(ort, false));
            fenster.remove_cursor();
        }
    }
    fenster.run();
    true
}

/// Maßliste zu einer Fassung. Für Dunkel gibt es keine eigene: Lage und Text gelten wie in Hell,
/// die Farben zeigt das Bild.
fn masse(art: &str) -> &str {
    if art == "dunkel" { "hell" } else { art }
}

/// Das ganze Programm ohne Arbeiter: Was die Oberfläche meldet, führt `kern` gleich aus.
struct Programm {
    fenster: Fenster,
    zustand: Zustand,
    bilder: Bilder,
}

impl Programm {
    fn zeichnen(ui: &mut egui::Ui, p: &mut Option<Self>, ausgang: &Zustand) {
        let p = p.get_or_insert_with(|| {
            let mut zustand = ausgang.clone();
            // Wie in der Vorlage: Eingestellt ist „Windows“, und der PC ist hell oder dunkel
            zustand.einstellungen.aussehen.thema = Thema::Windows;
            zustand.einstellungen.aussehen.uebergaenge = Uebergaenge::Aus;
            let mut bilder = Bilder::default();
            bilder.schaerfstes_setzen(Some(beispiel::schaerfstes()));
            Self {
                fenster: Fenster::neu(false),
                zustand,
                bilder,
            }
        });
        for befehl in p.fenster.zeichnen(ui, &p.zustand, &p.bilder) {
            let zeit = p.zustand.jetzt;
            drop(anwenden(&mut p.zustand, befehl, zeit));
        }
        let texte = beispiel::texte_nachladen(ui.ctx(), &p.zustand, &mut p.bilder);
        if beispiel::nachladen(ui.ctx(), &mut p.bilder) || texte {
            ui.ctx().request_repaint();
        }
    }
}

/// Vergleicht einen Zustand mit der Vorlage und legt das Vergleichsbild ab. Was noch kein Paket
/// gebaut hat, zählt nicht und ist im Bild grau.
fn pruefe_zustand(
    zustand: &str,
    art: &'static str,
    bereiche: &Bereiche,
    ausnahmen: &Ausnahmen,
) -> Vec<String> {
    let soll = vorlage::lesen(zustand, masse(art)).unwrap();
    let gehoert = bereiche.zuordnen(zustand, &soll);
    let offen: Vec<bool> = gehoert
        .iter()
        .map(|regel| regel.is_none_or(|r| bereiche.ist_offen(zustand, r)))
        .collect();
    let ausgang = beispiel::ausgang(zustand).unwrap();
    let mut fenster = fenster(
        soll.fenster,
        art,
        |ui, p| Programm::zeichnen(ui, p, &ausgang.zustand),
        None,
    );
    let pc = match art {
        "dunkel" => egui::Theme::Dark,
        _ => egui::Theme::Light,
    };
    fenster.input_mut().system_theme = Some(pc);
    fenster.run();
    for handgriff in ausgang.danach {
        if !ausfuehren(&mut fenster, handgriff) {
            // Ohne dieses Teil ist der Rest des Zustands nicht zu erreichen
            assert!(offen.contains(&true), "{zustand}: {handgriff:?} fehlt");
            break;
        }
    }
    let mut ist = aufgezeichnet(&fenster.ctx);
    // Was ganz neben dem Fenster liegt, etwa das Ende einer Reihe zum Rollen, führt die Vorlage
    // nicht. Läge ein Teil versehentlich dort, fehlte es im Fenster
    let sichtbar = Rect::from_min_size(egui::Pos2::ZERO, soll.fenster);
    ist.retain(|m| m.lage.intersects(sichtbar));
    let felder: Vec<(Rect, bool)> = soll
        .teile
        .iter()
        .zip(&offen)
        .map(|(teil, offen)| (teil.lage, *offen))
        .collect();
    bilder::ablegen(
        "zustaende",
        zustand,
        art,
        &fenster.render().unwrap(),
        &felder,
    );
    vergleichen(&soll.teile, &ist)
        .into_iter()
        .filter(|a| {
            let hier = a.soll.or_else(|| {
                let mitte = ist[a.ist?].lage.center();
                bereiche::oberstes(&soll, mitte.x, mitte.y)
            });
            hier.is_none_or(|i| !offen[i])
        })
        .filter(|a| art != "dunkel" || a.art != Art::Farbe)
        .filter(|a| !ausnahmen.erlaubt(zustand, a))
        .map(|a| {
            let paket = a.soll.and_then(|i| gehoert[i]);
            let paket = paket.map_or("ohne Paket", |r| r.paket.as_str());
            format!("{zustand}-{art} ({paket}): {a}")
        })
        .collect()
}

#[test]
fn jedes_teil_gehoert_zu_einem_paket() {
    let alle = beispiel::namen();
    assert_eq!(alle.len(), 39);
    let bereiche = Bereiche::laden();
    let mut fehler = Vec::new();
    // Zustand und Behälter, die wirklich vorkommen, je Paket
    let mut gibt_es = BTreeSet::new();
    for (zustand, art) in fassungen() {
        let soll = vorlage::lesen(&zustand, masse(art)).unwrap();
        for (i, regel) in bereiche.zuordnen(&zustand, &soll).into_iter().enumerate() {
            match regel {
                Some(r) => {
                    gibt_es.insert(Offen {
                        paket: r.paket.clone(),
                        zustand: zustand.clone(),
                        behaelter: r.behaelter.clone(),
                    });
                }
                None => fehler.push(format!(
                    "{zustand}-{art}: {} {:?}",
                    soll.namen[i], soll.teile[i].lage
                )),
            }
        }
    }
    assert!(fehler.is_empty(), "ohne Paket:\n{}", fehler.join("\n"));
    for regel in bereiche.regeln() {
        assert!(
            gibt_es
                .iter()
                .any(|o| o.paket == regel.paket && o.behaelter == regel.behaelter),
            "kein Teil passt zu {regel:?}"
        );
    }
    for offen in bereiche.offen() {
        assert!(gibt_es.contains(offen), "{offen:?} kommt nicht vor");
    }
}

#[test]
fn gebaute_teile_entsprechen_der_vorlage() {
    let (bereiche, ausnahmen) = (Bereiche::laden(), Ausnahmen::laden());
    let (fehler, _) = verteilt(&fassungen(), |name, art| {
        pruefe_zustand(name, art, &bereiche, &ausnahmen)
    });
    assert!(
        fehler.is_empty(),
        "{} Abweichungen:\n{}",
        fehler.len(),
        fehler.join("\n")
    );
}

#[test]
fn jede_ausnahme_hat_einen_grund() {
    let alle = beispiel::namen();
    for a in Ausnahmen::laden().ausnahme {
        assert!(a.grund.ends_with('.'), "{}: Grund fehlt", a.teil);
        assert!(
            a.zustand == "*" || alle.contains(&a.zustand),
            "Ausnahme für unbekannten Zustand {}",
            a.zustand
        );
    }
}

/// Steht ein Wortlaut dabei, bleibt jede andere Abweichung ein Fehler.
#[test]
fn ausnahme_mit_text_gilt_nur_fuer_diesen_text() {
    let soll = aussuchen();
    let mut ist = soll.clone();
    let mut anders = |wort: &str| {
        let hier = |m: &&mut Merkmal| m.text.as_ref().is_some_and(|t| t.text == wort);
        let teil = ist.iter_mut().find(hier).unwrap();
        teil.text.as_mut().unwrap().text = "Anders".into();
    };
    anders("Zuschnitt");
    anders("Anpassen");
    let mut ausnahmen: Ausnahmen = toml::from_str(
        r#"[[ausnahme]]
        zustand = "aussuchen"
        teil = "text"
        art = "text"
        text = "Zuschnitt"
        grund = "Probe.""#,
    )
    .unwrap();
    let offen = |ausnahmen: &Ausnahmen| -> Vec<Option<String>> {
        let alle = vergleichen(&soll, &ist).into_iter();
        alle.filter(|a| !ausnahmen.erlaubt("aussuchen", a))
            .map(|a| a.text)
            .collect()
    };
    assert_eq!(offen(&ausnahmen), [Some("Anpassen".to_owned())]);
    ausnahmen.ausnahme[0].text = None;
    assert!(offen(&ausnahmen).is_empty());
}

/// Jeder der 39 Zustände lässt sich mit den Beispieldaten herstellen.
#[test]
fn beispieldaten_fuehren_zu_jedem_zustand() {
    use kern::zustand::{Ansicht, Werkzeug};

    for name in beispiel::namen() {
        let z = beispiel::ausgang(&name)
            .unwrap_or_else(|| panic!("{name} fehlt"))
            .zustand;
        let ansicht = match name.split('-').next().unwrap() {
            "start" | "einstellungen" => Ansicht::Start,
            "ordner" => Ansicht::Ordner,
            "ansehen" => Ansicht::Ansehen,
            _ => Ansicht::Aussuchen,
        };
        assert_eq!(z.ansicht, ansicht, "{name}");
        let werkzeug = match name.split('-').next().unwrap() {
            "zuschnitt" => Some(Werkzeug::Zuschnitt),
            "anpassen" => Some(Werkzeug::Anpassen),
            "text" => Some(Werkzeug::Text),
            _ if name == "vollansicht-zuschnitt" => Some(Werkzeug::Zuschnitt),
            _ => None,
        };
        assert_eq!(z.werkzeug, werkzeug, "{name}");
        assert_eq!(z.einstellungen_offen.is_some(), name.starts_with("einst"));
        assert_eq!(z.vergleich.is_some(), name.starts_with("aehnliche"));
        assert_eq!(z.vollansicht, name.starts_with("vollansicht"));
    }

    let start = beispiel::start();
    assert_eq!(start.bestand.values().flatten().count(), 14);
    for i in 0..14 {
        assert!(beispiel::bilddatei(i).is_file());
    }
    let zahlen: Vec<_> = start
        .auswahlen
        .iter()
        .map(|a| start.zahlen(a))
        .map(|z| (z.ja + z.nein, z.gesamt, z.ja))
        .collect();
    assert_eq!(zahlen, [(3, 14, 2), (2, 5, 2)], "wie auf der Startseite");
    let fertig = beispiel::ausgang("aussuchen-fertig").unwrap().zustand;
    assert_eq!(fertig.aktuell(), None);
}

// ---------- Prüfung der Prüfung ----------

/// Paust eine Maßliste ab: zeichnet jedes Teil genau dort, wo es in der Vorlage liegt.
fn abpausen(ui: &mut egui::Ui, teile: &mut Vec<Merkmal>) {
    let maler = ui.painter().clone();
    maler.rect_filled(ui.clip_rect(), 0.0, Aussehen::von(ui.ctx()).farben.grund);
    for teil in teile {
        if let Some(grund) = teil.grund {
            maler.rect_filled(teil.lage, rund(teil.ecken.unwrap_or(0.0)), grund);
        }
        if let Some(t) = &teil.text {
            let ort = teil.lage.left_center();
            maler.text(
                ort,
                Align2::LEFT_CENTER,
                &t.text,
                schrift(t.groesse, t.schnitt),
                t.farbe,
            );
        }
        melden(ui.ctx(), || teil.clone());
    }
}

/// Zustand und Fassung, zum Beispiel `("start", "klein")`.
fn fassungen() -> Vec<(String, &'static str)> {
    let mut alle = Vec::new();
    for name in beispiel::namen() {
        for art in ["hell", "dunkel", "klein"] {
            if art != "klein" || vorlage::lesen(&name, art).is_some() {
                alle.push((name.clone(), art));
            }
        }
    }
    alle
}

/// Verteilt die Fassungen auf alle Kerne und sammelt, was `pruefen` meldet. Weil ein Durchgang schon
/// alle Kerne nutzt, läuft immer nur einer. Die Dauer zählt ohne das Warten auf den anderen.
fn verteilt(
    fassungen: &[(String, &'static str)],
    pruefen: impl Fn(&str, &'static str) -> Vec<String> + Sync,
) -> (Vec<String>, Duration) {
    static EINER: Mutex<()> = Mutex::new(());
    let _allein = EINER.lock().unwrap_or_else(PoisonError::into_inner);
    let beginn = Instant::now();
    let naechste = AtomicUsize::new(0);
    let arbeiten = || {
        let mut fehler = Vec::new();
        while let Some((name, art)) = fassungen.get(naechste.fetch_add(1, Ordering::Relaxed)) {
            fehler.extend(pruefen(name, art));
        }
        fehler
    };
    let kerne = std::thread::available_parallelism().map_or(2, usize::from);
    let fehler = std::thread::scope(|s| {
        let faeden: Vec<_> = (0..kerne).map(|_| s.spawn(arbeiten)).collect();
        faeden.into_iter().flat_map(|f| f.join().unwrap()).collect()
    });
    (fehler, beginn.elapsed())
}

/// Alle Zustände in allen Fassungen, wie sie später geprüft werden, nur mit abgepausten Teilen.
#[test]
fn abgepauste_zustaende_stimmen_und_laufen_schnell_genug() {
    let fassungen = fassungen();
    assert_eq!(fassungen.len(), 87);
    let (fehler, dauer) = verteilt(&fassungen, |name, art| {
        let soll = vorlage::lesen(name, masse(art)).unwrap();
        let mut fenster = fenster(soll.fenster, art, abpausen, soll.teile.clone());
        fenster.run();
        let ist = aufgezeichnet(&fenster.ctx);
        let bild = fenster.render().unwrap();
        bilder::ablegen("abgepaust", name, art, &bild, &[]);
        vergleichen(&soll.teile, &ist)
            .iter()
            .map(|a| format!("{name}-{art}: {a}"))
            .collect()
    });
    assert!(fehler.is_empty(), "{}", fehler.join("\n"));
    let dauer = dauer.as_secs_f32();
    println!("{} Fassungen in {dauer:.1} s", fassungen.len());
    assert!(dauer < 60.0, "{dauer:.1} s sind zu lang");
}

fn aussuchen() -> Vec<Merkmal> {
    vorlage::lesen("aussuchen", "hell").unwrap().teile
}

fn stelle(teile: &[Merkmal], name: &str) -> usize {
    teile.iter().position(|m| m.teil == name).unwrap()
}

#[test]
fn verschobene_schaltflaeche_wird_mit_namen_gemeldet() {
    let soll = aussuchen();
    let mut ist = soll.clone();
    let ja = stelle(&ist, "ja");
    ist[ja].lage = ist[ja].lage.translate(vec2(3.0, 0.0));
    let fehler: Vec<String> = vergleichen(&soll, &ist)
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(fehler, ["ja: 3.0 Punkte zu weit rechts"]);

    ist[ja].lage = soll[ja].lage.translate(vec2(-1.9, 1.9));
    assert!(vergleichen(&soll, &ist).is_empty(), "2 Punkte sind erlaubt");
}

#[test]
fn fehlendes_und_ueberzaehliges_bauteil_werden_gemeldet() {
    let soll = aussuchen();
    let mut ist = soll.clone();
    let nein = stelle(&ist, "nein");
    ist.remove(nein);
    ist.push(Merkmal::neu(
        "vielleicht",
        Rect::from_min_size(pos2(600.0, 700.0), vec2(9.0, 9.0)),
    ));
    let fehler = vergleichen(&soll, &ist);
    let kurz: Vec<_> = fehler.iter().map(|a| (a.teil.as_str(), a.art)).collect();
    assert_eq!(
        kurz,
        [("nein", Art::Fehlt), ("vielleicht", Art::Ueberzaehlig)]
    );
}

#[test]
fn farbe_ecken_text_und_groesse_werden_verglichen() {
    let soll = aussuchen();
    let ja = stelle(&soll, "ja");
    let text = soll
        .iter()
        .position(|m| m.text.as_ref().is_some_and(|t| t.text == "Zuschnitt"))
        .unwrap();
    let pruefen = |aendern: &dyn Fn(&mut Vec<Merkmal>)| -> Vec<Art> {
        let mut ist = soll.clone();
        aendern(&mut ist);
        vergleichen(&soll, &ist).iter().map(|a| a.art).collect()
    };
    assert_eq!(pruefen(&|m| m[ja].grund = Some(Color32::RED)), [Art::Farbe]);
    assert_eq!(pruefen(&|m| m[ja].grund = None), [Art::Farbe]);
    assert_eq!(pruefen(&|m| m[ja].ecken = Some(26.0)), [Art::Ecken]);
    assert_eq!(pruefen(&|m| m[ja].lage.max.y += 3.0), [Art::Lage]);
    let schreiben = |m: &mut Vec<Merkmal>, wort: &str| {
        m[text].text.as_mut().unwrap().text = wort.to_owned();
    };
    assert_eq!(pruefen(&|m| schreiben(m, "Zuschneiden")), [Art::Text]);
    assert_eq!(
        pruefen(&|m| m[text].text.as_mut().unwrap().farbe = Color32::RED),
        [Art::Farbe]
    );
}

/// Kennung und Name kommen bei Vorleseprogrammen an, und die Lage stimmt.
#[test]
fn kennung_steht_am_bauteil() {
    let zeichnen = |ui: &mut egui::Ui, _: &mut Zustand| {
        let lage = Rect::from_min_size(pos2(20.0, 30.0), vec2(126.0, 54.0));
        let antwort = ui.allocate_rect(lage, egui::Sense::click());
        antwort.widget_info(|| egui::WidgetInfo::new(egui::Role::Button));
        kennung(ui.ctx(), &antwort, "ja", "Behalten");
    };
    let mut fenster = fenster(vec2(300.0, 200.0), "hell", zeichnen, beispiel::start());
    fenster.run();
    assert_eq!(
        lage(&fenster, "ja").map(|l| l.center()),
        Some(pos2(83.0, 57.0))
    );
    let knoten = fenster.root().children_recursive();
    let namen: Vec<_> = knoten.filter_map(|k| k.accesskit_node().label()).collect();
    assert!(namen.contains(&"Behalten".to_owned()), "{namen:?}");
}
