//! Der Rahmen im ganzen Fenster: Kopfzeile wie in der Vorlage, Meldungen, Aufgeklapptes, Wechsel.

use egui::{Context, Key, Pos2, Rect, Ui, pos2, vec2};
use egui_kittest::{Harness, kittest::NodeT};
use kern::{
    anwenden::anwenden,
    auswahl::Entscheidung,
    befehl::{Auftrag, Befehl, Hinweis},
    einstellungen::{Thema, Uebergaenge},
    zustand::{Ansicht, Zeit, Zustand},
};
use oberflaeche::{
    aufklapp::Aufklappfeld,
    kennung::{Merkmal, aufgezeichnet, aufzeichnen},
    rahmen::Fenster,
    teile::{FertigesBild, Knopf, Sicht, Textfeld},
};

use crate::{beispiel, bilder, grafik, vergleich::vergleichen, vorlage};

/// Programm ohne Arbeiter: führt aus, was die Oberfläche meldet.
struct Programm {
    fenster: Fenster,
    zustand: Zustand,
    befehle: Vec<Befehl>,
    /// Aufklappfeld und Textfeld in der Mitte
    probe: bool,
    text: String,
}

impl Programm {
    fn neu(zustand: Zustand) -> Self {
        Self {
            fenster: Fenster::neu(true),
            zustand,
            befehle: Vec::new(),
            probe: false,
            text: String::new(),
        }
    }

    fn ausfuehren(&mut self, ctx: &Context, befehl: Befehl) {
        let zeit = Zeit {
            ms: (ctx.input(|i| i.time) * 1000.0) as u64,
            uhr: self.zustand.jetzt.uhr,
        };
        let hinweise = anwenden(&mut self.zustand, befehl, zeit)
            .into_iter()
            .filter_map(|a| match a {
                Auftrag::Hinweis(h) => Some(h),
                _ => None,
            });
        self.fenster.melden(hinweise.collect());
    }
}

fn zeichnen(ui: &mut Ui, p: &mut Programm) {
    let befehle = p.fenster.zeichnen(ui, &p.zustand, &Default::default());
    if p.probe {
        let lage = Rect::from_min_size(pos2(600.0, 600.0), vec2(200.0, 100.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(lage), |ui| {
            let knopf = ui.add(Knopf::neu("probe", "Aufklappen"));
            Aufklappfeld::neu(&knopf).zeige(ui, |ui| {
                ui.add(Knopf::neu("darin", "Darin"));
            });
            ui.add(Textfeld::neu("tippen", "Tippen", &mut p.text));
        });
    }
    for befehl in befehle {
        p.befehle.push(befehl.clone());
        p.ausfuehren(ui.ctx(), befehl);
    }
}

fn oeffnen(programm: Programm, groesse: egui::Vec2) -> Harness<'static, Programm> {
    let mut h = Harness::builder()
        .with_size(groesse)
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(400)
        .with_context_setup(|ctx| {
            oberflaeche::einrichten(ctx, Default::default());
            aufzeichnen(ctx);
        })
        .renderer(grafik::rechner())
        .build_ui_state(zeichnen, programm);
    h.run_steps(3);
    h
}

fn fenster(name: &str) -> Harness<'static, Programm> {
    let mut zustand = beispiel::ausgang(name).unwrap().zustand;
    zustand.einstellungen.aussehen.thema = Thema::Hell;
    oeffnen(Programm::neu(zustand), vec2(1280.0, 768.0))
}

fn druecken(h: &mut Harness<'_, Programm>, key: Key) {
    h.key_press(key);
    h.run_steps(2);
}

fn klick(h: &mut Harness<'_, Programm>, ort: Pos2) {
    h.hover_at(ort);
    h.run_steps(1);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: ort,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        });
        h.run_steps(1);
    }
    h.run_steps(1);
}

fn lage(h: &Harness<'_, Programm>, teil: &str) -> Option<Rect> {
    let teile = aufgezeichnet(&h.ctx);
    teile.iter().find(|m| m.teil == teil).map(|m| m.lage)
}

/// Lage eines Bauteils, das sich bedienen lässt.
fn knoten(h: &Harness<'_, Programm>, teil: &str) -> Rect {
    let mut alle = h.root().children_recursive();
    alle.find(|k| k.accesskit_node().author_id() == Some(teil))
        .unwrap_or_else(|| panic!("kein Bauteil {teil}"))
        .rect()
}

fn text(h: &Harness<'_, Programm>, wort: &str) -> bool {
    let teile = aufgezeichnet(&h.ctx);
    teile
        .iter()
        .any(|m| m.text.as_ref().is_some_and(|t| t.text == wort))
}

/// Von der Vorlage das, was der Rahmen selbst zeichnet.
fn nur_rahmen(teile: Vec<Merkmal>, start: bool) -> Vec<Merkmal> {
    let gehoert = |m: &Merkmal| {
        let mitte = m.lage.center();
        let breite = teile
            .iter()
            .find(|m| m.teil == "einst")
            .map_or(0.0, |m| m.lage.left());
        mitte.y < 60.0
            && if start {
                true
            } else {
                mitte.x < 60.0
                    || mitte.x > breite
                    || teile
                        .iter()
                        .any(|n| n.teil == "bar nav" && n.lage.contains(mitte))
            }
    };
    teile.iter().filter(|m| gehoert(m)).cloned().collect()
}

#[test]
fn kopfzeile_wie_in_der_vorlage() {
    let mut fehler = Vec::new();
    for name in [
        "start",
        "ordner-leer",
        "aussuchen",
        "aussuchen-fertig",
        "ansehen",
    ] {
        for art in ["hell", "dunkel", "klein"] {
            let masse = if art == "dunkel" { "hell" } else { art };
            let Some(soll) = vorlage::lesen(name, masse) else {
                continue;
            };
            let mut zustand = beispiel::ausgang(name).unwrap().zustand;
            zustand.einstellungen.aussehen.thema = if art == "dunkel" {
                Thema::Dunkel
            } else {
                Thema::Hell
            };
            let mut h = oeffnen(Programm::neu(zustand), soll.fenster);
            let start = name == "start";
            let ist = nur_rahmen(aufgezeichnet(&h.ctx), start);
            let soll = nur_rahmen(soll.teile, start);
            assert!(soll.len() >= 4, "{name}-{art}: {}", soll.len());
            bilder::ablegen("rahmen", name, art, &h.render().unwrap(), &[]);
            fehler.extend(
                vergleichen(&soll, &ist)
                    .into_iter()
                    .filter(|a| art != "dunkel" || a.art != crate::vergleich::Art::Farbe)
                    .map(|a| format!("{name}-{art}: {a}")),
            );
        }
    }
    assert!(fehler.is_empty(), "{}", fehler.join("\n"));
}

#[test]
fn haken_nur_bei_erledigten_schritten() {
    use oberflaeche::schritte::erledigt;

    let z = |name| beispiel::ausgang(name).unwrap().zustand;
    assert!(!erledigt(&z("ordner-auswahl"), Ansicht::Ordner), "Entwurf");
    let laufend = z("aussuchen");
    assert!(erledigt(&laufend, Ansicht::Ordner));
    assert!(!erledigt(&laufend, Ansicht::Aussuchen));
    assert!(erledigt(&z("aussuchen-fertig"), Ansicht::Aussuchen));
}

#[test]
fn schneller_wechsel_hinterlaesst_keine_reste() {
    let mut h = fenster("aussuchen");
    h.state_mut().probe = true;
    h.run_steps(2);
    let textur = egui::load::SizedTexture::new(egui::TextureId::default(), [300.0, 200.0]);
    let alles = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
    let foto = FertigesBild::neu(textur, Sicht::neu(textur.size, alles));
    let ansichten = [Ansicht::Ansehen, Ansicht::Ordner, Ansicht::Aussuchen];
    for (i, ansicht) in ansichten.into_iter().cycle().take(30).enumerate() {
        let ctx = h.ctx.clone();
        let von = Rect::from_center_size(pos2(300.0 + 20.0 * i as f32, 300.0), vec2(300.0, 200.0));
        let nach = von.translate(vec2(400.0, 100.0));
        h.state_mut()
            .fenster
            .fluege
            .holen(&ctx, "karte", foto, von, nach, Default::default());
        if i % 4 == 0 {
            let ort = lage(&h, "probe").unwrap().center();
            klick(&mut h, ort);
        }
        h.state_mut()
            .ausfuehren(&ctx, Befehl::AnsichtOeffnen(ansicht));
        h.run_steps(1 + i % 5);
    }
    h.remove_cursor();
    h.run_steps(400);
    assert_eq!(h.state().zustand.ansicht, Ansicht::Aussuchen);
    assert!(!h.state().fenster.fluege.laeuft());
    let bild = h.render().unwrap();

    let mut frisch = fenster("aussuchen");
    frisch.state_mut().probe = true;
    frisch.run_steps(400);
    let anders = bild
        .pixels()
        .zip(frisch.render().unwrap().pixels())
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(anders, 0, "Bildpunkte weichen ab");
}

#[test]
fn aufgeklapptes_bleibt_im_fenster_und_schliesst_zuerst() {
    let mut h = fenster("zuschnitt-quer");
    h.state_mut().probe = true;
    h.run_steps(2);
    let knopf = lage(&h, "probe").unwrap();
    klick(&mut h, knopf.center());
    h.run_steps(60);
    let feld = lage(&h, "pop").unwrap();
    assert!(
        (feld.bottom() - (knopf.top() - 10.0)).abs() < 1.0,
        "darüber"
    );
    assert!((feld.center().x - knopf.center().x).abs() < 1.0);
    assert!(h.ctx.content_rect().contains_rect(feld));

    druecken(&mut h, Key::Escape);
    h.run_steps(30);
    assert!(lage(&h, "pop").is_none());
    assert!(h.state().befehle.is_empty(), "Esc schließt nur das Oberste");
    druecken(&mut h, Key::Escape);
    assert_eq!(h.state().befehle, [Befehl::Schliessen]);
    assert_eq!(h.state().zustand.werkzeug, None);

    klick(&mut h, knopf.center());
    h.run_steps(60);
    assert!(lage(&h, "pop").is_some());
    klick(&mut h, pos2(100.0, 500.0));
    h.run_steps(30);
    assert!(lage(&h, "pop").is_none(), "Klick daneben");
}

#[test]
fn in_textfeldern_gelten_die_tasten_nicht() {
    let mut h = fenster("zuschnitt-quer");
    h.state_mut().probe = true;
    h.run_steps(2);
    let feld = knoten(&h, "tippen");
    klick(&mut h, feld.center());
    for key in [Key::D, Key::ArrowRight, Key::Backspace, Key::Escape] {
        druecken(&mut h, key);
    }
    assert!(h.state().befehle.is_empty(), "{:?}", h.state().befehle);
    druecken(&mut h, Key::D);
    let entschieden = [Befehl::Entscheiden(Entscheidung::Ja)];
    assert_eq!(h.state().befehle, entschieden, "nach Esc wieder");
}

#[test]
fn enter_drueckt_den_gewaehlten_knopf_und_pfeile_entscheiden_weiter() {
    let mut h = fenster("zuschnitt-quer");
    druecken(&mut h, Key::Tab);
    druecken(&mut h, Key::ArrowRight);
    assert_eq!(
        h.state().befehle,
        [Befehl::Entscheiden(Entscheidung::Ja)],
        "Pfeile springen nicht zwischen Knöpfen"
    );
    let gewaehlt = |h: &Harness<'_, Programm>| {
        h.root().children_recursive().find_map(|k| {
            let knoten = k.accesskit_node();
            (knoten.is_focused()).then(|| knoten.author_id().map(str::to_owned))?
        })
    };
    // Die Kopfzeile kommt nach dem Inhalt
    for _ in 0..40 {
        if gewaehlt(&h).as_deref() == Some("heim") {
            break;
        }
        druecken(&mut h, Key::Tab);
    }
    assert_eq!(gewaehlt(&h).as_deref(), Some("heim"));
    druecken(&mut h, Key::Enter);
    assert_eq!(h.state().befehle.last(), Some(&Befehl::Startseite));
    assert!(!h.state().befehle.contains(&Befehl::WerkzeugSchliessen));
}

#[test]
fn eine_meldung_zur_zeit_und_rueckgaengig_nur_solange_es_passt() {
    let mut h = fenster("ansehen");
    let ctx = h.ctx.clone();
    let foto = {
        let z = &h.state().zustand;
        z.gezeigte(z.aktiv().unwrap())[0].clone()
    };
    h.state_mut()
        .ausfuehren(&ctx, Befehl::BildEntfernen(foto.clone()));
    h.run_steps(60);
    assert!(text(&h, "Entfernt."));
    bilder::ablegen("meldung", "ansehen", "hell", &h.render().unwrap(), &[]);
    let toast = lage(&h, "toast bar").unwrap();
    assert!((toast.bottom() - (768.0 - 98.0)).abs() < 1.0);
    assert!((toast.center().x - 640.0).abs() < 1.0);
    let zurueck = knoten(&h, "meldung:undo");
    klick(&mut h, zurueck.center());
    assert_eq!(h.state().befehle, [Befehl::Rueckgaengig]);
    h.remove_cursor();
    h.run_steps(5);
    assert!(text(&h, "Wieder da.") && !text(&h, "Entfernt."));

    // Mehrere auf einmal kommen nacheinander, jede verschwindet von allein
    let zwei = vec![
        Hinweis::ZielErreicht(8),
        Hinweis::WeiterMitOrdner("Berge".into()),
    ];
    h.state_mut().fenster.melden(zwei);
    h.run_steps(30);
    assert!(!text(&h, "Wieder da.") && !text(&h, "Weiter mit „Berge“"));
    h.run_steps(220);
    assert!(text(&h, "Weiter mit „Berge“"));
    h.run_steps(240);
    assert!(lage(&h, "toast bar").is_none());
}

#[test]
fn groessere_schrift_vergroessert_nur_soweit_platz_ist() {
    let mut h = fenster("start");
    for _ in 0..4 {
        let strg = egui::Modifiers::CTRL;
        h.key_press_modifiers(strg, Key::Plus);
        h.run_steps(2);
    }
    let gewuenscht = h.state().zustand.einstellungen.aussehen.schriftgroesse;
    assert_eq!(gewuenscht, 140);
    let breite = h.ctx.content_rect().width();
    assert!(breite >= 979.0, "{breite}");
}

#[test]
fn ohne_uebergaenge_geht_alles_sofort() {
    let mut zustand = beispiel::ausgang("aussuchen").unwrap().zustand;
    zustand.einstellungen.aussehen.uebergaenge = Uebergaenge::Aus;
    let mut h = oeffnen(Programm::neu(zustand), vec2(1280.0, 768.0));
    druecken(&mut h, Key::V);
    assert!(h.state().zustand.vollansicht);
    assert!(lage(&h, "bar nav").is_none(), "Kopfzeile ist weg");
    druecken(&mut h, Key::Escape);
    assert!(lage(&h, "bar nav").is_some());
}

#[test]
fn nichts_zeichnet_ohne_anlass_weiter() {
    let mut h = fenster("aussuchen");
    h.run_steps(60);
    h.run();
}
