//! Abnahmetests für Paket E45: Karte „Aus dem Bilderrahmen-Swiper übernehmen“ auf der Startseite.
#![allow(clippy::unwrap_used)]

use chrono::NaiveDate;
use egui::{Key, Modifiers, PointerButton, Rect, Vec2, accesskit::Role, vec2};
use egui_kittest::{Harness, kittest::NodeT};
use kern::{
    befehl::Befehl,
    einstellungen::{Einstellungen, Uebergaenge},
    uebernahme::{Fund, Vorgaenger},
    zustand::{Bereich, Zeit, Zustand},
};
use oberflaeche::{
    Aussehen,
    bewegung::Takt,
    bilder::Bilder,
    farben::Farben,
    kennung::{aufgezeichnet, aufzeichnen},
    rahmen::Fenster,
};

struct App {
    fenster: Fenster,
    z: Zustand,
    bilder: Bilder,
    befehle: Vec<Befehl>,
}

fn zustand() -> Zustand {
    let mut e = Einstellungen {
        einfuehrung_gesehen: true,
        ..Default::default()
    };
    e.aussehen.uebergaenge = Uebergaenge::Aus;
    let tag = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
    let uhr = tag.and_hms_opt(20, 0, 0).unwrap();
    let mut z = Zustand::neu(e, vec![], Zeit { ms: 0, uhr });
    z.vorgaenger = Some(Vorgaenger {
        fund: Fund {
            auswahlen: 3,
            ja: 120,
            nein: 80,
            bearbeitet: 90,
            orte: 4,
            stile: 2,
            vorlagen: 2,
            tasten: 5,
            unlesbar: vec!["Unlesbare Angabe: Orte.".into()],
        },
        laeuft: false,
    });
    z
}

fn harness(groesse: Vec2, dunkel: bool, z: Zustand) -> Harness<'static, App> {
    let app = App {
        fenster: Fenster::neu(false),
        z,
        bilder: Bilder::default(),
        befehle: vec![],
    };
    let mut h = Harness::builder()
        .with_size(groesse)
        .with_context_setup(move |ctx| {
            let aussehen = Aussehen {
                farben: Farben::neu(dunkel, Default::default()),
                takt: Takt::neu(Uebergaenge::Aus, false),
                ..Default::default()
            };
            oberflaeche::einrichten(ctx, aussehen);
            aufzeichnen(ctx);
        })
        .build_ui_state(
            |ui, app: &mut App| {
                let neue = app.fenster.zeichnen(ui, &app.z, &app.bilder);
                app.befehle.extend(neue);
            },
            app,
        );
    h.run();
    h
}

fn texte(h: &Harness<'_, App>) -> Vec<String> {
    let teile = aufgezeichnet(&h.ctx).into_iter();
    teile.filter_map(|m| Some(m.text?.text)).collect()
}

fn lage(h: &Harness<'_, App>, teil: &str) -> Rect {
    let alle = aufgezeichnet(&h.ctx);
    let gefunden = alle.iter().find(|m| m.teil == teil);
    gefunden.unwrap_or_else(|| panic!("{teil} fehlt")).lage
}

fn klick(h: &mut Harness<'_, App>, teil: &str) {
    let pos = lage(h, teil).center();
    h.hover_at(pos);
    h.run();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.run();
    }
}

fn gewaehlt(h: &Harness<'_, App>) -> Option<String> {
    let mut alle = h.root().children_recursive();
    let hier = alle.find(|k| k.accesskit_node().is_focused())?;
    hier.accesskit_node().author_id().map(str::to_owned)
}

#[test]
fn zahlen_und_knoepfe_passen_in_jedes_fenster() {
    for (groesse, dunkel) in [(vec2(1280.0, 788.0), false), (vec2(980.0, 588.0), true)] {
        let h = harness(groesse, dunkel, zustand());
        let texte = texte(&h);
        for satz in [
            "Aus dem Bilderrahmen-Swiper übernehmen",
            "Der Bilderrahmen-Swiper wird nur gelesen. Du kannst ihn weiter benutzen.",
            "Unlesbare Angabe: Orte.",
        ] {
            assert!(texte.iter().any(|t| t == satz), "{satz}: {texte:?}");
        }
        assert!(
            texte
                .iter()
                .any(|t| t.starts_with("3 Auswahlen · 120 Fotos behalten"))
        );
        let karte = lage(&h, "vorgaenger");
        assert!(karte.top() > lage(&h, "neu").bottom());
        assert!(karte.bottom() <= groesse.y, "ganz zu sehen");
        for teil in ["vorgaenger:ja", "vorgaenger:weg"] {
            assert!(karte.contains_rect(lage(&h, teil)), "{teil}");
        }
        for m in aufgezeichnet(&h.ctx).iter().filter(|m| m.text.is_some()) {
            let innen = karte.expand(0.5);
            let hier = innen.contains(m.lage.left_top());
            assert!(!hier || innen.contains_rect(m.lage), "{m:?}");
        }
    }
}

#[test]
fn maus_und_tastatur_geben_dieselben_befehle() {
    let alle = [
        ("vorgaenger:ja", Befehl::VorgaengerUebernehmen),
        ("vorgaenger:weg", Befehl::VorgaengerAusblenden),
    ];
    for (teil, befehl) in alle {
        let mut h = harness(vec2(1280.0, 788.0), false, zustand());
        klick(&mut h, teil);
        assert!(h.state().befehle.contains(&befehl), "{teil} mit der Maus");
        h.state_mut().befehle.clear();
        for _ in 0..30 {
            if gewaehlt(&h).as_deref() == Some(teil) {
                break;
            }
            h.key_press(Key::Tab);
            h.run();
        }
        assert_eq!(gewaehlt(&h).as_deref(), Some(teil));
        h.key_press(Key::Enter);
        h.run();
        assert!(h.state().befehle.contains(&befehl), "{teil} mit Enter");
    }
}

#[test]
fn waehrend_es_laeuft_und_hinter_den_einstellungen_ruht_die_karte() {
    let mut laeuft = zustand();
    laeuft.vorgaenger.as_mut().unwrap().laeuft = true;
    let mut verdeckt = zustand();
    verdeckt.einstellungen_offen = Some(Bereich::Tasten);
    for (z, wort) in [(laeuft, "Wird übernommen …"), (verdeckt, "Übernehmen")] {
        let h = harness(vec2(1280.0, 788.0), false, z);
        let knoten = h.root().children_recursive().find(|k| {
            let k = k.accesskit_node();
            k.role() == Role::Button && k.label().as_deref() == Some(wort)
        });
        let knoten = knoten.unwrap_or_else(|| panic!("{wort} fehlt"));
        assert!(knoten.accesskit_node().is_disabled(), "{wort}");
    }
}

#[test]
fn vorleseprogramme_nennen_alles_auch_den_rest() {
    let mut z = zustand();
    let merker = &mut z.einstellungen.vorgaenger;
    merker.uebernommen = true;
    merker.rest = vec!["Nicht erreichbar: E:\\Fotos.".into()];
    let h = harness(vec2(1280.0, 788.0), false, z);
    let namen: Vec<String> = h
        .root()
        .children_recursive()
        .filter_map(|k| k.accesskit_node().label())
        .collect();
    let karte = namen
        .iter()
        .find(|n| n.starts_with("Aus dem Bilderrahmen-Swiper übernommen"));
    assert!(karte.unwrap().contains("Nicht erreichbar: E:\\Fotos."));
    for name in ["Noch einmal übernehmen", "Ausblenden"] {
        assert!(namen.iter().any(|n| n == name), "{name}: {namen:?}");
    }
}
