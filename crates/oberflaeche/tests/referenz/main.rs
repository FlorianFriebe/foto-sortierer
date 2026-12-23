//! Referenzprüfung: vergleicht den Nachbau Zustand für Zustand mit docs/design/zustaende.
//!
//! Ein Zustand wird geprüft, sobald [`nachbau`] ihn kennt. Bis dahin steht er in `offen.txt`.
//! Vergleichsbilder liegen nach dem Lauf in `target/referenz`.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod bauteile;
mod beispiel;
mod bilder;
#[path = "../grafik/mod.rs"]
mod grafik;
mod kopf;
mod tasten;
mod vergleich;
mod vorlage;

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use beispiel::Handgriff;
use egui::{Align2, Color32, PointerButton, Rect, Vec2, pos2, vec2};
use egui_kittest::{Harness, kittest::NodeT};
use kern::zustand::Zustand;
use oberflaeche::{
    Aussehen,
    bewegung::Takt,
    farben::{Farben, rund},
    kennung::{Merkmal, aufgezeichnet, aufzeichnen, kennung, melden},
    schrift::schrift,
};
use vergleich::{Art, Ausnahmen, vergleichen};

/// Zeichnet eine Ansicht zu einem Zustand.
type Ansicht = fn(&mut egui::Ui, &mut Zustand);

/// Fertige Ansichten. Wer eine baut, trägt sie hier ein und streicht sie aus `offen.txt`.
fn nachbau(zustand: &str) -> Option<Ansicht> {
    #[expect(clippy::match_single_binding, reason = "die Ansichten kommen ab B19")]
    match zustand {
        _ => None,
    }
}

/// So viele Zustände sind höchstens offen. Die Zahl darf nur kleiner werden.
const HOECHSTENS_OFFEN: usize = 39;

fn offen() -> Vec<&'static str> {
    include_str!("offen.txt").lines().collect()
}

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

fn mitte(fenster: &Harness<'_, Zustand>, teil: &str) -> egui::Pos2 {
    fenster
        .root()
        .children_recursive()
        .find(|k| k.accesskit_node().author_id() == Some(teil))
        .unwrap_or_else(|| panic!("kein Bauteil mit der Kennung {teil}"))
        .rect()
        .center()
}

fn ausfuehren(fenster: &mut Harness<'_, Zustand>, handgriff: Handgriff) {
    let (teil, weg) = match handgriff {
        Handgriff::Klick(teil) => (teil, None),
        Handgriff::Ziehen(teil, weg) => (teil, Some(Vec2::from(weg))),
    };
    let ort = mitte(fenster, teil);
    fenster.hover_at(ort);
    fenster.run();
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
}

/// Maßliste zu einer Fassung. Für Dunkel gibt es keine eigene: Lage und Text gelten wie in Hell,
/// die Farben zeigt das Bild.
fn masse(art: &str) -> &str {
    if art == "dunkel" { "hell" } else { art }
}

/// Vergleicht einen gebauten Zustand mit der Vorlage und legt das Vergleichsbild ab.
fn pruefe_zustand(
    zustand: &str,
    art: &'static str,
    ansicht: Ansicht,
    ausnahmen: &Ausnahmen,
) -> Vec<String> {
    let soll = vorlage::lesen(zustand, masse(art)).unwrap();
    let ausgang = beispiel::ausgang(zustand).unwrap();
    let mut fenster = fenster(soll.fenster, art, ansicht, ausgang.zustand);
    fenster.run();
    for handgriff in ausgang.danach {
        ausfuehren(&mut fenster, handgriff);
    }
    let ist = aufgezeichnet(&fenster.ctx);
    bilder::ablegen("zustaende", zustand, art, &fenster.render().unwrap());
    vergleichen(&soll.teile, &ist)
        .into_iter()
        .filter(|a| art != "dunkel" || a.art != Art::Farbe)
        .filter(|a| !ausnahmen.erlaubt(zustand, a))
        .map(|a| format!("{zustand}-{art}: {a}"))
        .collect()
}

#[test]
fn jeder_zustand_ist_gebaut_oder_offen() {
    let alle: BTreeSet<String> = vorlage::zustaende().into_iter().collect();
    assert_eq!(alle.len(), 39);
    let offen = offen();
    assert!(
        offen.len() <= HOECHSTENS_OFFEN,
        "offen.txt darf nur kürzer werden"
    );
    let einmal: BTreeSet<&str> = offen.iter().copied().collect();
    assert_eq!(einmal.len(), offen.len(), "offen.txt nennt etwas doppelt");
    for name in &offen {
        assert!(
            alle.contains(*name),
            "offen.txt nennt {name}, das gibt es nicht"
        );
    }
    for name in &alle {
        assert!(
            nachbau(name).is_some() != einmal.contains(name.as_str()),
            "{name} muss entweder gebaut sein oder in offen.txt stehen"
        );
    }
}

#[test]
fn gebaute_zustaende_entsprechen_der_vorlage() {
    let ausnahmen = Ausnahmen::laden();
    let mut gebaut = fassungen();
    gebaut.retain(|(name, _)| nachbau(name).is_some());
    let fehler = verteilt(&gebaut, |name, art| {
        pruefe_zustand(name, art, nachbau(name).unwrap(), &ausnahmen)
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
    let alle = vorlage::zustaende();
    for a in Ausnahmen::laden().ausnahme {
        assert!(a.grund.ends_with('.'), "{}: Grund fehlt", a.teil);
        assert!(
            a.zustand == "*" || alle.contains(&a.zustand),
            "Ausnahme für unbekannten Zustand {}",
            a.zustand
        );
    }
}

/// Jeder der 39 Zustände lässt sich mit den Beispieldaten herstellen.
#[test]
fn beispieldaten_fuehren_zu_jedem_zustand() {
    use kern::zustand::{Ansicht, Werkzeug};

    for name in vorlage::zustaende() {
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
    for name in vorlage::zustaende() {
        for art in ["hell", "dunkel", "klein"] {
            if art != "klein" || vorlage::lesen(&name, art).is_some() {
                alle.push((name.clone(), art));
            }
        }
    }
    alle
}

/// Verteilt die Fassungen auf alle Kerne und sammelt, was `pruefen` meldet.
fn verteilt(
    fassungen: &[(String, &'static str)],
    pruefen: impl Fn(&str, &'static str) -> Vec<String> + Sync,
) -> Vec<String> {
    let naechste = AtomicUsize::new(0);
    let arbeiten = || {
        let mut fehler = Vec::new();
        while let Some((name, art)) = fassungen.get(naechste.fetch_add(1, Ordering::Relaxed)) {
            fehler.extend(pruefen(name, art));
        }
        fehler
    };
    let kerne = std::thread::available_parallelism().map_or(2, usize::from);
    std::thread::scope(|s| {
        let faeden: Vec<_> = (0..kerne).map(|_| s.spawn(arbeiten)).collect();
        faeden.into_iter().flat_map(|f| f.join().unwrap()).collect()
    })
}

/// Alle Zustände in allen Fassungen, wie sie später geprüft werden, nur mit abgepausten Teilen.
#[test]
fn abgepauste_zustaende_stimmen_und_laufen_schnell_genug() {
    let beginn = Instant::now();
    let fassungen = fassungen();
    assert_eq!(fassungen.len(), 87);
    let fehler = verteilt(&fassungen, |name, art| {
        let soll = vorlage::lesen(name, masse(art)).unwrap();
        let mut fenster = fenster(soll.fenster, art, abpausen, soll.teile.clone());
        fenster.run();
        let ist = aufgezeichnet(&fenster.ctx);
        let bild = fenster.render().unwrap();
        bilder::ablegen("abgepaust", name, art, &bild);
        vergleichen(&soll.teile, &ist)
            .iter()
            .map(|a| format!("{name}-{art}: {a}"))
            .collect()
    });
    assert!(fehler.is_empty(), "{}", fehler.join("\n"));
    let dauer = beginn.elapsed().as_secs_f32();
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
    assert_eq!(mitte(&fenster, "ja"), pos2(83.0, 57.0));
    let knoten = fenster.root().children_recursive();
    let namen: Vec<_> = knoten.filter_map(|k| k.accesskit_node().label()).collect();
    assert!(namen.contains(&"Behalten".to_owned()), "{namen:?}");
}
