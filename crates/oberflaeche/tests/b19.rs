//! Abnahmetests für Paket B19 „Startseite“.
#![allow(clippy::unwrap_used)]

use chrono::{NaiveDate, NaiveDateTime};
use egui::{Key, Modifiers, PointerButton, Pos2, Rect, Vec2, vec2};
use egui_kittest::{Harness, kittest::NodeT};
use kern::{
    anwenden::anwenden,
    auswahl::{Auswahl, AuswahlId, Entscheidung, FotoId, FotoStand, OrdnerWahl, Rahmen},
    befehl::{Auftrag, Befehl, Hinweis},
    einstellungen::{Einstellungen, Uebergaenge},
    zustand::{Ansicht, FotoInfo, OrdnerFehler, Zeit, Zustand},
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
    /// Aufträge außer Hinweisen
    auftraege: Vec<Auftrag>,
}

impl App {
    fn neu(mut z: Zustand) -> Self {
        z.einstellungen.aussehen.uebergaenge = Uebergaenge::Aus;
        z.einstellungen.einfuehrung_gesehen = true;
        Self {
            fenster: Fenster::neu(false),
            z,
            bilder: Bilder::default(),
            auftraege: Vec::new(),
        }
    }

    fn zeichnen(&mut self, ui: &mut egui::Ui) {
        for befehl in self.fenster.zeichnen(ui, &self.z, &self.bilder) {
            let zeit = self.z.jetzt;
            let auftraege = anwenden(&mut self.z, befehl, zeit);
            let mut hinweise: Vec<Hinweis> = Vec::new();
            for auftrag in auftraege {
                match auftrag {
                    Auftrag::Hinweis(h) => hinweise.push(h),
                    sonst => self.auftraege.push(sonst),
                }
            }
            self.fenster.melden(hinweise);
        }
    }
}

fn am(jahr: i32, monat: u32, tag: u32, stunde: u32, minute: u32) -> NaiveDateTime {
    NaiveDate::from_ymd_opt(jahr, monat, tag)
        .unwrap()
        .and_hms_opt(stunde, minute, 0)
        .unwrap()
}

fn jetzt() -> Zeit {
    Zeit {
        ms: 0,
        uhr: am(2026, 12, 22, 20, 0),
    }
}

fn foto(ordner: &str, nr: u32) -> FotoInfo {
    let pfad = format!("{ordner}\\IMG_{nr}.jpg");
    FotoInfo {
        id: FotoId::neu(&pfad, u64::from(nr), 0),
        pfad: pfad.into(),
        name: format!("IMG_{nr}"),
        breite: 3000,
        hoehe: 2000,
        zeit: am(2025, 7, 12, 10, nr % 60),
        aufnahme_bekannt: true,
        geaendert: 0,
        aehnlich: None,
        verwackelt: false,
        vorschlag: None,
    }
}

fn auswahl(id: &str, name: &str, ordner: &str, geaendert: NaiveDateTime) -> Auswahl {
    let mut a = Auswahl::neu(AuswahlId(id.into()), geaendert);
    // Ohne Zielordner geht es nicht weiter.
    a.ablage.ort = "D:\\Bilderrahmen".into();
    a.name = name.into();
    a.ordner = vec![OrdnerWahl::neu(ordner)];
    a
}

fn basis_zustand() -> Zustand {
    let ordner_a = "D:\\Fotos\\Urlaub";
    let ordner_b = "D:\\Fotos\\Oma";
    let fotos_a: Vec<FotoInfo> = (1..=5).map(|n| foto(ordner_a, n)).collect();
    let fotos_b: Vec<FotoInfo> = (10..=14).map(|n| foto(ordner_b, n)).collect();

    let mut wohnzimmer = auswahl(
        "wohnzimmer",
        "Wohnzimmer",
        ordner_a,
        am(2026, 12, 22, 18, 40),
    );
    wohnzimmer.ziel = Some(8);
    wohnzimmer.aktuell = Some(fotos_a[2].id.clone());
    wohnzimmer.fotos.insert(
        fotos_a[0].id.clone(),
        FotoStand {
            entscheidung: Some(Entscheidung::Ja),
            ..Default::default()
        },
    );
    wohnzimmer.fotos.insert(
        fotos_a[1].id.clone(),
        FotoStand {
            entscheidung: Some(Entscheidung::Nein),
            ..Default::default()
        },
    );

    let mut oma = auswahl("oma", "Geschenk für Oma", ordner_b, am(2026, 12, 20, 11, 0));
    oma.rahmen = Rahmen::neu("8 Zoll", 1024, 768);
    oma.aktuell = Some(fotos_b[0].id.clone());

    let mut z = Zustand::neu(Einstellungen::default(), vec![wohnzimmer, oma], jetzt());
    z.bestand.insert(ordner_a.into(), fotos_a);
    z.bestand.insert(ordner_b.into(), fotos_b);
    z
}

fn harness(groesse: Vec2, z: Zustand) -> Harness<'static, App> {
    let mut h = Harness::builder()
        .with_size(groesse)
        .with_context_setup(|ctx| {
            oberflaeche::einrichten(
                ctx,
                Aussehen {
                    farben: Farben::neu(false, Default::default()),
                    takt: Takt::neu(Uebergaenge::Aus, false),
                    ..Default::default()
                },
            );
            aufzeichnen(ctx);
        })
        .build_ui_state(|ui, app: &mut App| app.zeichnen(ui), App::neu(z));
    h.run();
    h
}

fn knoten_lage(h: &Harness<'_, App>, teil: &str) -> Option<Rect> {
    let k = h
        .root()
        .children_recursive()
        .find(|k| k.accesskit_node().author_id() == Some(teil))?;
    let r = k.rect();
    Some(Rect::from_min_max(
        egui::pos2(r.min.x, r.min.y),
        egui::pos2(r.max.x, r.max.y),
    ))
}

fn klick_mit(h: &mut Harness<'_, App>, ort: Pos2, knopf: PointerButton) {
    h.hover_at(ort);
    h.run();
    h.event(egui::Event::PointerButton {
        pos: ort,
        button: knopf,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    h.run();
    h.event(egui::Event::PointerButton {
        pos: ort,
        button: knopf,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    h.run();
}

fn klick_teil(h: &mut Harness<'_, App>, teil: &str) {
    let ort = knoten_lage(h, teil)
        .unwrap_or_else(|| panic!("Teil „{teil}“ nicht gefunden"))
        .center();
    klick_mit(h, ort, PointerButton::Primary);
}

fn rechtsklick_teil(h: &mut Harness<'_, App>, teil: &str) {
    let ort = knoten_lage(h, teil)
        .unwrap_or_else(|| panic!("Teil „{teil}“ nicht gefunden"))
        .center();
    klick_mit(h, ort, PointerButton::Secondary);
}

fn taste(h: &mut Harness<'_, App>, key: Key, modifiers: Modifiers) {
    h.event(egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    });
    h.run();
    h.event(egui::Event::Key {
        key,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers,
    });
    h.run();
}

fn tippen(h: &mut Harness<'_, App>, text: &str) {
    h.event(egui::Event::Text(text.to_owned()));
    h.run();
}

fn texte(h: &Harness<'_, App>) -> Vec<String> {
    aufgezeichnet(&h.ctx)
        .into_iter()
        .filter_map(|m| m.text.map(|t| t.text))
        .collect()
}

#[test]
fn neue_auswahl_per_klick_und_tastatur() {
    let mut h = harness(vec2(1280.0, 768.0), basis_zustand());
    klick_teil(&mut h, "neu");
    assert_eq!(h.state().z.ansicht, Ansicht::Ordner);
    assert!(h.state().z.entwurf.is_some());

    // Zurück zur Startseite und mit Tastatur (Fokus + Enter) starten
    let mut h = harness(vec2(1280.0, 768.0), basis_zustand());
    let neu_id = egui::Id::unique(("teil", "neu"));
    h.ctx.memory_mut(|m| m.request_focus(neu_id));
    h.run();
    taste(&mut h, Key::Enter, Modifiers::NONE);
    assert_eq!(h.state().z.ansicht, Ansicht::Ordner);
    assert!(h.state().z.entwurf.is_some());
}

#[test]
fn pausieren_und_weitermachen_landet_beim_selben_foto() {
    let mut h = harness(vec2(1280.0, 768.0), basis_zustand());
    let ziel_foto = h.state().z.bestand["D:\\Fotos\\Urlaub"][3].id.clone();

    klick_teil(&mut h, "weiter:0");
    assert_eq!(h.state().z.ansicht, Ansicht::Aussuchen);

    let zeit = h.state().z.jetzt;
    drop(anwenden(
        &mut h.state_mut().z,
        Befehl::FotoZeigen(ziel_foto.clone()),
        zeit,
    ));
    let auftraege = anwenden(&mut h.state_mut().z, Befehl::Startseite, zeit);
    let hinweise: Vec<Hinweis> = auftraege
        .into_iter()
        .filter_map(|a| match a {
            Auftrag::Hinweis(h) => Some(h),
            _ => None,
        })
        .collect();
    h.state_mut().fenster.melden(hinweise);
    h.run();
    assert_eq!(h.state().z.ansicht, Ansicht::Start);

    // Per Tastatur wieder öffnen
    let karten_id = egui::Id::unique(("teil", "weiter:0"));
    h.ctx.memory_mut(|m| m.request_focus(karten_id));
    h.run();
    taste(&mut h, Key::Enter, Modifiers::NONE);

    assert_eq!(h.state().z.ansicht, Ansicht::Aussuchen);
    assert_eq!(h.state().z.aktuell(), Some(&ziel_foto));
}

#[test]
fn kartenmenue_umbenennen_per_maus_und_rueckgaengig() {
    let mut h = harness(vec2(1280.0, 768.0), basis_zustand());
    rechtsklick_teil(&mut h, "weiter:0");
    assert!(knoten_lage(&h, "start:menue:umbenennen").is_some());
    assert!(knoten_lage(&h, "start:menue:vorlage").is_some());
    assert!(knoten_lage(&h, "start:menue:entfernen").is_some());

    // Umbenennen wählen und mit Esc abbrechen: Name bleibt unverändert
    klick_teil(&mut h, "start:menue:umbenennen");
    assert!(knoten_lage(&h, "start:eingabe").is_some());
    tippen(&mut h, "Verworfen");
    taste(&mut h, Key::Escape, Modifiers::NONE);
    assert!(knoten_lage(&h, "start:eingabe").is_none());
    assert_eq!(h.state().z.auswahlen[0].name, "Wohnzimmer");

    // Noch einmal öffnen, leeren Namen ablehnen, dann gültigen Namen mit Enter sichern
    rechtsklick_teil(&mut h, "weiter:0");
    klick_teil(&mut h, "start:menue:umbenennen");
    tippen(&mut h, "   ");
    taste(&mut h, Key::Enter, Modifiers::NONE);
    assert!(
        knoten_lage(&h, "start:eingabe").is_some(),
        "Leerer Name darf Dialog nicht schließen"
    );
    assert_eq!(h.state().z.auswahlen[0].name, "Wohnzimmer");

    // Text ersetzen und mit Enter bestätigen
    taste(&mut h, Key::A, Modifiers::CTRL);
    tippen(&mut h, "Flur");
    taste(&mut h, Key::Enter, Modifiers::NONE);
    assert!(knoten_lage(&h, "start:eingabe").is_none());
    assert_eq!(h.state().z.auswahlen[0].name, "Flur");
    assert!(knoten_lage(&h, "meldung:undo").is_some());

    // Rückgängig über den Knopf in der Meldung
    klick_teil(&mut h, "meldung:undo");
    assert_eq!(h.state().z.auswahlen[0].name, "Wohnzimmer");

    // Noch einmal umbenennen, dann im Feld Rücktaste drücken: darf Verlauf nicht rückgängig machen
    rechtsklick_teil(&mut h, "weiter:0");
    klick_teil(&mut h, "start:menue:umbenennen");
    tippen(&mut h, "Kueche");
    klick_teil(&mut h, "start:eingabe:ok");
    assert_eq!(h.state().z.auswahlen[0].name, "Kueche");

    rechtsklick_teil(&mut h, "weiter:0");
    klick_teil(&mut h, "start:menue:umbenennen");
    taste(&mut h, Key::ArrowRight, Modifiers::NONE);
    taste(&mut h, Key::Backspace, Modifiers::NONE);
    klick_teil(&mut h, "start:eingabe:abbrechen");
    assert_eq!(
        h.state().z.auswahlen[0].name,
        "Kueche",
        "Rücktaste im Textfeld darf Umbenennen nicht rückgängig machen"
    );
}

#[test]
fn kartenmenue_als_vorlage_merken_per_tastatur() {
    let mut h = harness(vec2(1280.0, 768.0), basis_zustand());
    let karte_oma = egui::Id::unique(("teil", "weiter:1"));
    h.ctx.memory_mut(|m| m.request_focus(karte_oma));
    h.run();

    // Umschalt+F10 öffnet das Kartenmenü
    taste(&mut h, Key::F10, Modifiers::SHIFT);
    assert!(knoten_lage(&h, "start:menue:umbenennen").is_some());
    // Pfeil nach unten zu „Als Vorlage merken“, dann Enter
    taste(&mut h, Key::ArrowDown, Modifiers::NONE);
    taste(&mut h, Key::Enter, Modifiers::NONE);
    assert!(knoten_lage(&h, "start:eingabe").is_some());

    // Vorbelegten Text ersetzen und mit Enter bestätigen
    tippen(&mut h, "Omas Rahmen");
    taste(&mut h, Key::Enter, Modifiers::NONE);

    assert!(knoten_lage(&h, "start:eingabe").is_none());
    assert_eq!(h.state().z.einstellungen.vorlagen.len(), 1);
    let vorlage = &h.state().z.einstellungen.vorlagen[0];
    assert_eq!(vorlage.name, "Omas Rahmen");
    assert_eq!(vorlage.vorgaben.rahmen, Rahmen::neu("8 Zoll", 1024, 768));
    assert!(
        h.ctx.memory(|m| m.has_focus(karte_oma)),
        "Fokus kehrt zur Karte zurück"
    );
}

#[test]
fn kartenmenue_entfernen_und_rueckgaengig_und_direkter_wechsel() {
    let mut h = harness(vec2(1280.0, 768.0), basis_zustand());

    // Rechtsklick auf Karte 0, dann direkt Rechtsklick auf Karte 1 wechselt das Menü
    rechtsklick_teil(&mut h, "weiter:0");
    assert!(knoten_lage(&h, "start:menue:entfernen").is_some());
    rechtsklick_teil(&mut h, "weiter:1");
    assert!(knoten_lage(&h, "start:menue:entfernen").is_some());

    // Karte 1 („Geschenk für Oma“) aus der Liste nehmen
    klick_teil(&mut h, "start:menue:entfernen");
    assert_eq!(h.state().z.auswahlen.len(), 1);
    assert_eq!(h.state().z.auswahlen[0].name, "Wohnzimmer");
    assert!(knoten_lage(&h, "meldung:undo").is_some());

    // Rückgängig mit Rücktaste stellt Karte 1 an derselben Stelle wieder her
    taste(&mut h, Key::Backspace, Modifiers::NONE);
    assert_eq!(h.state().z.auswahlen.len(), 2);
    assert_eq!(h.state().z.auswahlen[1].name, "Geschenk für Oma");
}

#[test]
fn alle_zeigen_und_weniger_zeigen_ab_neunter_auswahl() {
    let bauen = |anzahl: usize| {
        let ordner = "D:\\Fotos\\Urlaub";
        let fotos = vec![foto(ordner, 1)];
        let auswahlen: Vec<Auswahl> = (0..anzahl)
            .map(|i| {
                auswahl(
                    &format!("a{i}"),
                    &format!("Auswahl {}", i + 1),
                    ordner,
                    am(2026, 12, 22, 18, (i as u32) % 60),
                )
            })
            .collect();
        let mut z = Zustand::neu(Einstellungen::default(), auswahlen, jetzt());
        z.bestand.insert(ordner.into(), fotos);
        z
    };

    // 8 Auswahlen: alle sichtbar, kein Knopf „Alle zeigen“
    let h8 = harness(vec2(1280.0, 900.0), bauen(8));
    assert!(knoten_lage(&h8, "weiter:7").is_some());
    assert!(knoten_lage(&h8, "start:alle").is_none());

    // 10 Auswahlen: zunächst 8 sichtbar, Knopf schaltet auf alle 10 und zurück
    let mut h10 = harness(vec2(1280.0, 1400.0), bauen(10));
    assert!(knoten_lage(&h10, "weiter:7").is_some());
    assert!(knoten_lage(&h10, "weiter:8").is_none());
    assert!(texte(&h10).iter().any(|t| t == "Alle zeigen"));

    klick_teil(&mut h10, "start:alle");
    assert!(knoten_lage(&h10, "weiter:9").is_some());
    assert!(texte(&h10).iter().any(|t| t == "Weniger zeigen"));

    // Per Tastatur wieder zuklappen
    let knopf_id = egui::Id::unique(("teil", "start:alle"));
    h10.ctx.memory_mut(|m| m.request_focus(knopf_id));
    h10.run();
    taste(&mut h10, Key::Enter, Modifiers::NONE);
    assert!(knoten_lage(&h10, "weiter:8").is_none());
    assert!(texte(&h10).iter().any(|t| t == "Alle zeigen"));
}

#[test]
fn leere_startseite_zeigt_neue_auswahl_ohne_weitermachen() {
    let z = Zustand::neu(Einstellungen::default(), vec![], jetzt());
    let mut h = harness(vec2(1280.0, 768.0), z);
    assert!(knoten_lage(&h, "neu").is_some());
    assert!(knoten_lage(&h, "weiter:0").is_none());
    let alle = texte(&h);
    assert!(!alle.iter().any(|t| t == "Weitermachen"));
    assert!(alle.iter().any(|t| t.contains("Noch keine Auswahl")));

    klick_teil(&mut h, "neu");
    assert_eq!(h.state().z.ansicht, Ansicht::Ordner);
}

#[test]
fn nicht_erreichbarer_ordner_bleibt_als_karte_mit_ordner_suchen() {
    let mut z = basis_zustand();
    z.bestand.remove("D:\\Fotos\\Urlaub");
    z.nicht_erreichbar.insert(
        "D:\\Fotos\\Urlaub".into(),
        OrdnerFehler {
            fehlt: true,
            grund: "Ordner nicht gefunden".into(),
        },
    );
    let mut h = harness(vec2(1280.0, 768.0), z);

    assert!(knoten_lage(&h, "weiter:0").is_some());
    let alle = texte(&h);
    assert!(alle.iter().any(|t| t == "Ordner nicht gefunden"));
    assert!(alle.iter().any(|t| t == "Ordner suchen"));
    // Nur die Karte mit dem fehlenden Ordner hat den Knopf, und er liegt ganz in ihr.
    assert!(knoten_lage(&h, "weiter:1:suchen").is_none());
    let karte = knoten_lage(&h, "weiter:0").unwrap();
    let knopf = knoten_lage(&h, "weiter:0:suchen").unwrap();
    assert!(karte.contains_rect(knopf), "{knopf:?} in {karte:?}");
    assert!((knopf.height() - 40.0).abs() < 0.1);

    // Anderer Fehler (nicht fehlt) meldet „Ordner nicht erreichbar“
    h.state_mut().z.nicht_erreichbar.insert(
        "D:\\Fotos\\Urlaub".into(),
        OrdnerFehler {
            fehlt: false,
            grund: "Zugriff verweigert".into(),
        },
    );
    h.run();
    assert!(texte(&h).iter().any(|t| t == "Ordner nicht erreichbar"));

    // Sobald der Ordner wieder erreichbar ist, verschwindet der Hinweis
    h.state_mut().z.nicht_erreichbar.remove("D:\\Fotos\\Urlaub");
    h.run();
    let danach = texte(&h);
    assert!(!danach.iter().any(|t| t == "Ordner nicht erreichbar"));
    assert!(!danach.iter().any(|t| t == "Ordner nicht gefunden"));
    assert!(knoten_lage(&h, "weiter:0:suchen").is_none());
}

/// Der Knopf fragt nach dem fehlenden Ordner, statt die Auswahl zu öffnen.
#[test]
fn ordner_suchen_per_maus_und_tastatur() {
    let alt = "D:\\Fotos\\Urlaub";
    let mut z = basis_zustand();
    z.bestand.remove(alt);
    z.nicht_erreichbar.insert(
        alt.into(),
        OrdnerFehler {
            fehlt: true,
            grund: "Ordner nicht gefunden".into(),
        },
    );
    let gesucht = vec![Auftrag::OrdnerErsetzenSuchen {
        auswahl: z.auswahlen[0].id.clone(),
        alt: alt.into(),
    }];
    let mut h = harness(vec2(1280.0, 768.0), z);

    klick_teil(&mut h, "weiter:0:suchen");
    assert_eq!(h.state().z.ansicht, Ansicht::Start);
    assert_eq!(std::mem::take(&mut h.state_mut().auftraege), gesucht);

    // Mit Tab kommt der Knopf gleich nach seiner Karte.
    let id = |teil: &str| egui::Id::unique(("teil", teil));
    h.ctx.memory_mut(|m| m.request_focus(id("weiter:0")));
    h.run();
    taste(&mut h, Key::Tab, Modifiers::NONE);
    assert_eq!(h.ctx.memory(|m| m.focused()), Some(id("weiter:0:suchen")));
    taste(&mut h, Key::Enter, Modifiers::NONE);
    assert_eq!(h.state().z.ansicht, Ansicht::Start);
    assert_eq!(std::mem::take(&mut h.state_mut().auftraege), gesucht);

    // Rechtsklick auf den Knopf öffnet wie überall auf der Karte ihr Menü.
    rechtsklick_teil(&mut h, "weiter:0:suchen");
    assert!(knoten_lage(&h, "start:menue:umbenennen").is_some());
    taste(&mut h, Key::Escape, Modifiers::NONE);

    // Neben dem Knopf öffnet die Karte weiter ihre Auswahl.
    let karte = knoten_lage(&h, "weiter:0").unwrap();
    let daneben = karte.center_top() + vec2(0.0, 40.0);
    klick_mit(&mut h, daneben, PointerButton::Primary);
    assert_ne!(h.state().z.ansicht, Ansicht::Start);
}

#[test]
fn kleines_fenster_und_lange_namen_bleiben_im_bild() {
    let mut z = basis_zustand();
    z.auswahlen[0].name =
        "Sehr langer Auswahlname fuer den Sommerurlaub mit der ganzen Familie am Mittelmeer 2026"
            .into();
    z.nicht_erreichbar.insert(
        "D:\\Fotos\\Oma".into(),
        OrdnerFehler {
            fehlt: true,
            grund: "Laufwerk nicht angeschlossen".into(),
        },
    );
    let fenster = Rect::from_min_size(egui::Pos2::ZERO, vec2(980.0, 588.0));
    let mut h = harness(fenster.size(), z);

    for teil in ["neu", "weiter:0", "weiter:1"] {
        let lage = knoten_lage(&h, teil).unwrap();
        assert!(
            lage.left() >= fenster.left() && lage.right() <= fenster.right(),
            "{teil} ragt seitlich heraus: {lage:?}"
        );
    }

    // Kartenmenü auf Karte 1 öffnen: bleibt vollständig im 980x588-Fenster
    rechtsklick_teil(&mut h, "weiter:1");
    for eintrag in [
        "start:menue:umbenennen",
        "start:menue:vorlage",
        "start:menue:entfernen",
    ] {
        let lage = knoten_lage(&h, eintrag).unwrap();
        assert!(
            fenster.contains_rect(lage),
            "Menüeintrag {eintrag} abgeschnitten: {lage:?}"
        );
    }
}

#[test]
fn zeitangaben_zeigen_heute_gestern_wochentag_und_datum() {
    let ordner = "D:\\Fotos\\Urlaub";
    let mut z = Zustand::neu(
        Einstellungen::default(),
        vec![
            auswahl("a", "Heute", ordner, am(2026, 12, 22, 18, 40)),
            auswahl("b", "Gestern", ordner, am(2026, 12, 21, 9, 15)),
            auswahl("c", "Sonntag", ordner, am(2026, 12, 20, 11, 0)),
            auswahl("d", "Alt", ordner, am(2026, 11, 1, 14, 0)),
        ],
        jetzt(),
    );
    z.bestand.insert(ordner.into(), vec![foto(ordner, 1)]);
    let h = harness(vec2(1280.0, 900.0), z);
    let alle = texte(&h);
    for erwartet in ["Heute, 18:40", "Gestern", "Sonntag", "01.11.2026"] {
        assert!(
            alle.iter().any(|t| t == erwartet),
            "Zeitangabe „{erwartet}“ fehlt in {alle:?}"
        );
    }
}
