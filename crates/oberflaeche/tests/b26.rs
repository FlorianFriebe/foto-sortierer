//! Vorschauleiste: Rollen, Springen, Griff, Neins grau, Rechtsklick-Vorschau, 5000 Fotos (B26).
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod programm;

use egui::{
    Color32, ColorImage, Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton,
    Pos2, TouchPhase, pos2, vec2,
};
use kern::{
    auswahl::{Entscheidung, FotoId, OrdnerWahl},
    zustand::FotoInfo,
};
use oberflaeche::{
    Aussehen,
    ansicht::aussuchen::karte,
    bilder::Fassung,
    kennung::{Merkmal, aufgezeichnet},
};
use programm::{MITTE, Programm, knopf, taste};

fn teile(p: &Programm) -> Vec<Merkmal> {
    aufgezeichnet(&p.ctx)
}

fn rechts(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Secondary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

fn rad(delta: egui::Vec2) -> Event {
    Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta,
        phase: TouchPhase::Move,
        source: MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    }
}

fn klicken(p: &mut Programm, ort: Pos2) {
    p.bild(16.0, vec![Event::PointerMoved(ort)]);
    p.bild(16.0, vec![knopf(ort, true)]);
    p.bild(16.0, vec![knopf(ort, false)]);
    p.bild(16.0, vec![Event::PointerMoved(MITTE)]);
}

fn ziehen(p: &mut Programm, von: Pos2, nach: Pos2, schritte: usize) {
    p.bild(16.0, vec![Event::PointerMoved(von), knopf(von, true)]);
    for i in 1..=schritte {
        let t = i as f32 / schritte as f32;
        let ort = von + (nach - von) * t;
        p.bild(16.0, vec![Event::PointerMoved(ort)]);
    }
    p.bild(16.0, vec![knopf(nach, false)]);
    p.bild(16.0, vec![Event::PointerMoved(MITTE)]);
}

/// Erstes sichtbares Foto, das wirklich im sichtbaren Streifen liegt.
fn foto_ort(p: &Programm, nr: usize) -> Pos2 {
    p.lage(&format!("foto:{nr}"))
        .unwrap_or_else(|| panic!("foto:{nr} fehlt"))
        .center()
}

/// S18 + S19: Klick springt, entschiedenes Foto behält seine Entscheidung bis zur neuen, Marken
/// und Ordnertrennstrich stimmen.
#[test]
fn klick_springt_und_entschiedenes_foto_laesst_sich_neu_entscheiden() {
    let mut p = Programm::neu("aussuchen");
    p.ruhen();

    // Abstand im selben Ordner (6 px) vs. über Ordnergrenze (26 px: 6 + 20)
    let f4 = p.lage("foto:4").unwrap();
    let f5 = p.lage("foto:5").unwrap();
    let f6 = p.lage("foto:6").unwrap();
    assert!((f5.left() - f4.right() - 6.0).abs() < 0.5);
    assert!((f6.left() - f5.right() - 26.0).abs() < 0.5);

    // Marken für Ja (grün) und Nein (rot), aktuelles Foto mit Ecken 10
    let farben = Aussehen::von(&p.ctx).farben;
    let alle = teile(&p);
    let f7 = alle.iter().find(|m| m.teil == "foto:7").unwrap();
    assert_eq!(f7.ecken, Some(10.0));
    let f8 = alle.iter().find(|m| m.teil == "foto:8").unwrap();
    assert_eq!(f8.ecken, Some(8.0));
    assert!(
        alle.iter()
            .any(|m| m.teil == "form" && m.grund == Some(farben.ja) && m.ecken == Some(9.0)),
        "Ja-Marke fehlt"
    );
    assert!(
        alle.iter()
            .any(|m| m.teil == "form" && m.grund == Some(farben.rot) && m.ecken == Some(9.0)),
        "Nein-Marke fehlt"
    );

    // Klick auf ein offenes Foto springt dorthin
    let fotos: Vec<_> =
        p.z.fotos(p.auswahl())
            .into_iter()
            .map(|f| f.id.clone())
            .collect();
    let ort = foto_ort(&p, 8);
    klicken(&mut p, ort);
    assert_eq!(p.aktuell(), fotos[8]);

    // S19: Klick auf ein schon mit Ja entschiedenes Foto (foto:1 ist sichtbar)
    let foto1 = fotos[1].clone();
    assert_eq!(p.auswahl().entscheidung(&foto1), Some(Entscheidung::Ja));
    let ort = foto_ort(&p, 1);
    klicken(&mut p, ort);
    p.ruhen();
    assert_eq!(p.aktuell(), foto1);
    assert_eq!(
        p.auswahl().entscheidung(&foto1),
        Some(Entscheidung::Ja),
        "alte Entscheidung gilt weiter"
    );

    // Wegspringen ohne Entscheidung ändert nichts
    let ort = foto_ort(&p, 2);
    klicken(&mut p, ort);
    p.ruhen();
    assert_eq!(p.auswahl().entscheidung(&foto1), Some(Entscheidung::Ja));

    // Zurück zu foto:1 und neu entscheiden (Nein), dann Rückgängig stellt Ja wieder her
    let ort = foto_ort(&p, 1);
    klicken(&mut p, ort);
    p.ruhen();
    p.bild(16.0, taste(Key::ArrowLeft, Modifiers::NONE));
    assert_eq!(p.auswahl().entscheidung(&foto1), Some(Entscheidung::Nein));
    p.bild(16.0, taste(Key::Z, Modifiers::COMMAND));
    assert_eq!(p.aktuell(), foto1);
    assert_eq!(p.auswahl().entscheidung(&foto1), Some(Entscheidung::Ja));

    // S19 auch für ein Nein-Foto (foto:6)
    let foto6 = fotos[6].clone();
    assert_eq!(p.auswahl().entscheidung(&foto6), Some(Entscheidung::Nein));
    let ort = foto_ort(&p, 6);
    klicken(&mut p, ort);
    p.ruhen();
    assert_eq!(p.aktuell(), foto6);
    assert_eq!(p.auswahl().entscheidung(&foto6), Some(Entscheidung::Nein));
    p.bild(16.0, taste(Key::ArrowRight, Modifiers::NONE));
    assert_eq!(p.auswahl().entscheidung(&foto6), Some(Entscheidung::Ja));
}

/// S18: Griff klappt ein und aus, Ziehen ändert die Höhe 30..130, unter 18 klappt zu und merkt
/// sich die vorherige Höhe, Taste B klappt um.
#[test]
fn griff_klappt_ein_und_aus_und_aendert_die_hoehe() {
    let mut p = Programm::neu("aussuchen");
    p.ruhen();
    assert!(p.z.einstellungen.aussehen.vorschauleiste);
    assert_eq!(p.z.einstellungen.aussehen.vorschau_hoehe, 44.0);

    // Klick klappt zu
    let griff = p.lage("griff").unwrap().center();
    klicken(&mut p, griff);
    p.ruhen();
    assert!(!p.z.einstellungen.aussehen.vorschauleiste);
    assert!(
        p.lage("foto:7").is_none(),
        "zugeklappt keine Vorschaubilder"
    );

    // Noch ein Klick klappt wieder auf
    let griff_zu = p.lage("griff").unwrap().center();
    assert!(griff_zu.y > griff.y + 40.0, "Griff liegt unten");
    klicken(&mut p, griff_zu);
    p.ruhen();
    assert!(p.z.einstellungen.aussehen.vorschauleiste);
    assert_eq!(p.z.einstellungen.aussehen.vorschau_hoehe, 44.0);
    assert!(p.lage("foto:7").is_some());

    // Taste B klappt ebenfalls um
    p.bild(16.0, taste(Key::B, Modifiers::NONE));
    p.ruhen();
    assert!(!p.z.einstellungen.aussehen.vorschauleiste);
    p.bild(16.0, taste(Key::B, Modifiers::NONE));
    p.ruhen();
    assert!(p.z.einstellungen.aussehen.vorschauleiste);

    // Nach oben ziehen vergrößert die Höhe (44 + 50 = 94)
    let griff = p.lage("griff").unwrap().center();
    ziehen(&mut p, griff, griff - vec2(0.0, 50.0), 6);
    p.ruhen();
    let hoehe = p.z.einstellungen.aussehen.vorschau_hoehe;
    assert!((hoehe - 94.0).abs() <= 2.0, "Höhe {hoehe}");
    assert!(
        (p.lage("foto:7").unwrap().height() - hoehe).abs() <= 1.0,
        "Vorschaubild folgt der Höhe"
    );

    // Weit nach oben ziehen begrenzt bei 130
    let griff = p.lage("griff").unwrap().center();
    ziehen(&mut p, griff, griff - vec2(0.0, 200.0), 6);
    p.ruhen();
    assert_eq!(p.z.einstellungen.aussehen.vorschau_hoehe, 130.0);

    // Nach unten auf ~35 ziehen bleibt offen
    let griff = p.lage("griff").unwrap().center();
    ziehen(&mut p, griff, griff + vec2(0.0, 95.0), 8);
    p.ruhen();
    assert!(p.z.einstellungen.aussehen.vorschauleiste);
    let gemerkt = p.z.einstellungen.aussehen.vorschau_hoehe;
    assert!((gemerkt - 35.0).abs() <= 2.0, "gemerkt {gemerkt}");

    // Unter 18 ziehen klappt zu und behält die vorherige Höhe
    let griff = p.lage("griff").unwrap().center();
    ziehen(&mut p, griff, griff + vec2(0.0, 30.0), 6);
    p.ruhen();
    assert!(!p.z.einstellungen.aussehen.vorschauleiste);
    assert_eq!(p.z.einstellungen.aussehen.vorschau_hoehe, gemerkt);

    // Wieder aufklappen stellt die gemerkte Höhe her
    let griff = p.lage("griff").unwrap().center();
    klicken(&mut p, griff);
    p.ruhen();
    assert!(p.z.einstellungen.aussehen.vorschauleiste);
    assert_eq!(p.z.einstellungen.aussehen.vorschau_hoehe, gemerkt);

    // Aus dem zugeklappten Zustand nach oben ziehen öffnet und stellt die Höhe ein
    let griff = p.lage("griff").unwrap().center();
    klicken(&mut p, griff);
    p.ruhen();
    assert!(!p.z.einstellungen.aussehen.vorschauleiste);
    let griff = p.lage("griff").unwrap().center();
    ziehen(&mut p, griff, griff - vec2(0.0, 70.0), 6);
    p.ruhen();
    assert!(p.z.einstellungen.aussehen.vorschauleiste);
    let neu = p.z.einstellungen.aussehen.vorschau_hoehe;
    assert!((neu - 70.0).abs() <= 2.0, "aufgezogen {neu}");
}

/// S18: Rollen mit Mausrad, Touchpad und Ziehen; „Zum aktuellen Foto“ erscheint erst, wenn es
/// aus dem Blick ist, und holt es zurück.
#[test]
fn rollen_und_zum_aktuellen_foto() {
    let mut p = Programm::mit_vielen();
    p.ruhen();
    assert!(
        p.lage("zumakt").is_none(),
        "aktuelles Foto ist im Blick, kein Knopf"
    );

    let aktuell = p.aktuell();
    let akt_nr =
        p.z.fotos(p.auswahl())
            .iter()
            .position(|f| f.id == aktuell)
            .unwrap();
    let akt_teil = format!("foto:{akt_nr}");
    let ort_vorher = p.lage(&akt_teil).unwrap().left();
    let band_mitte = pos2(640.0, p.lage(&akt_teil).unwrap().center().y);

    // Mit dem Mausrad weit nach rechts rollen, bis das aktuelle Foto aus dem Blick ist
    p.bild(16.0, vec![Event::PointerMoved(band_mitte)]);
    for _ in 0..12 {
        p.bild(16.0, vec![rad(vec2(0.0, -120.0))]);
    }
    p.bild(16.0, vec![]);
    assert_eq!(p.aktuell(), aktuell, "Rollen ändert das Foto nicht");
    if let Some(akt) = p.lage(&akt_teil) {
        assert!(akt.left() < ort_vorher - 200.0, "hat gerollt");
    }
    let zum = p
        .lage("zumakt")
        .expect("„Zum aktuellen Foto“ muss sichtbar sein");

    // Klick auf „Zum aktuellen Foto“ bringt es zurück in die Mitte
    klicken(&mut p, zum.center());
    p.ruhen();
    assert!(
        p.lage("zumakt").is_none(),
        "nach Rücksprung wieder verborgen"
    );
    let ort_nachher = p.lage(&akt_teil).unwrap().left();
    assert!((ort_nachher - ort_vorher).abs() < 4.0);

    // Ziehen in der Vorschauleiste rollt, ohne ein Foto zu öffnen
    let start = p.lage(&akt_teil).unwrap().center();
    ziehen(&mut p, start, start - vec2(200.0, 0.0), 8);
    p.bild(16.0, vec![]);
    assert_eq!(p.aktuell(), aktuell, "Ziehen klickt nicht");
    let nach_zug = p.lage(&akt_teil).unwrap().left();
    assert!(
        (nach_zug - (ort_vorher - 200.0)).abs() < 12.0,
        "nach Zug {nach_zug} statt {}",
        ort_vorher - 200.0
    );
}

/// Abnahme: Rollen löst nie eine Entscheidung aus, auch wenn die Geste auf dem Foto endet.
#[test]
fn rollen_loest_nie_eine_entscheidung_aus_auch_wenn_die_geste_auf_dem_foto_endet() {
    let mut p = Programm::mit_vielen();
    p.ruhen();
    let vorher_entschieden = p.entschieden();
    let aktuell = p.aktuell();
    let akt_nr =
        p.z.fotos(p.auswahl())
            .iter()
            .position(|f| f.id == aktuell)
            .unwrap();
    let akt_teil = format!("foto:{akt_nr}");
    let band_ort = pos2(640.0, p.lage(&akt_teil).unwrap().center().y);
    let x_vorher = p.lage(&akt_teil).unwrap().left();

    // 1. Touchpad-/Rad-Geste beginnt über der Vorschauleiste und wandert weit aufs Foto hinauf
    p.bild(16.0, vec![Event::PointerMoved(band_ort)]);
    p.bild(16.0, vec![rad(vec2(-80.0, 0.0))]);
    // Jetzt Zeiger aufs Foto ziehen, während derselbe Schwung weiterläuft (> 400 Punkte seitlich!)
    p.bild(16.0, vec![Event::PointerMoved(MITTE)]);
    for _ in 0..8 {
        p.bild(16.0, vec![rad(vec2(-80.0, 0.0))]);
    }
    p.ruhen();
    assert_eq!(p.entschieden(), vorher_entschieden, "keine Entscheidung");
    assert_eq!(p.aktuell(), aktuell);
    assert_eq!(karte::gewischt(&p.ctx), 0.0);
    if let Some(akt) = p.lage(&akt_teil) {
        assert!(akt.left() < x_vorher - 100.0, "Leiste wurde gerollt");
    }

    // 2. Maus-Ziehen beginnt auf der Vorschauleiste, zieht 250 px seitlich und endet auf dem Foto
    let start = band_ort;
    let ende = pos2(MITTE.x + 250.0, MITTE.y);
    ziehen(&mut p, start, ende, 10);
    p.ruhen();
    assert_eq!(
        p.entschieden(),
        vorher_entschieden,
        "auch Ziehen entscheidet nicht"
    );
    assert_eq!(p.aktuell(), aktuell);
    assert_eq!(karte::gewischt(&p.ctx), 0.0);
}

/// S20: Rechte Maustaste auf der Vorschauleiste halten zeigt groß, Mausrad blättert, Loslassen
/// schließt, aktuelles Foto und Entscheidungen bleiben unberührt.
#[test]
fn rechte_maustaste_halten_zeigt_gross_und_blaettert_mit_dem_rad() {
    let mut p = Programm::neu("aussuchen");
    p.ruhen();
    let aktuell = p.aktuell();
    let vorher_entschieden = p.entschieden();
    let ort = foto_ort(&p, 1);

    // Rechte Maustaste drücken und halten
    p.bild(16.0, vec![Event::PointerMoved(ort), rechts(ort, true)]);
    p.bild(16.0, vec![]);
    assert!(
        p.lage("vorschau-gross").is_some(),
        "große Vorschau muss offen sein"
    );
    let texte = |p: &Programm| -> Vec<String> {
        teile(p)
            .into_iter()
            .filter_map(|m| Some(m.text?.text))
            .collect()
    };
    assert!(
        texte(&p).iter().any(|t| t.contains("IMG_2038")),
        "zeigt foto:1 (IMG_2038), gefunden: {:?}",
        texte(&p)
    );
    assert_eq!(p.aktuell(), aktuell);

    // Mausrad blättert zum nächsten Foto, ohne eine Entscheidung auszulösen
    p.bild(16.0, vec![rad(vec2(0.0, -100.0))]);
    p.bild(16.0, vec![]);
    assert!(
        texte(&p).iter().any(|t| t.contains("IMG_2047")),
        "Mausrad blättert auf foto:2 (IMG_2047), gefunden: {:?}",
        texte(&p)
    );
    assert_eq!(p.aktuell(), aktuell);
    assert_eq!(p.entschieden(), vorher_entschieden);

    // Mausrad zurück blättert wieder auf foto:1
    p.bild(16.0, vec![rad(vec2(0.0, 100.0))]);
    p.bild(16.0, vec![]);
    assert!(texte(&p).iter().any(|t| t.contains("IMG_2038")));

    // Loslassen schließt sofort
    p.bild(16.0, vec![rechts(ort, false)]);
    p.bild(16.0, vec![]);
    assert!(
        p.lage("vorschau-gross").is_none(),
        "Loslassen schließt die große Vorschau"
    );
    assert_eq!(p.aktuell(), aktuell);
    assert_eq!(p.entschieden(), vorher_entschieden);
}

/// Abnahme: 5000 Fotos rollen flüssig und zeichnen nur sichtbare Bilder.
#[test]
fn fuenftausend_fotos_rollen_fluessig_und_zeichnen_nur_sichtbare() {
    let mut p = Programm::neu("aussuchen");
    // 5000 Fotos in 10 Ordnern anlegen, ohne alle 5000 Texturen hochzuladen
    let vorlage = p.z.bestand.values().next().unwrap()[0].clone();
    p.z.bestand.clear();
    let mut ordner_liste = Vec::new();
    let mut erstes = None;
    for o in 0..10 {
        let pfad = format!("D:\\Fotos\\Gross\\Ordner_{o:02}");
        ordner_liste.push(OrdnerWahl::neu(&pfad));
        let mut liste = Vec::with_capacity(500);
        for i in 0..500 {
            let nr = o * 500 + i;
            let datei = format!("{pfad}\\IMG_{nr:04}.jpg");
            let id = FotoId::neu(&datei, nr as u64 + 1, 0);
            if nr == 2500 {
                erstes = Some(id.clone());
            }
            let mut info: FotoInfo = vorlage.clone();
            info.id = id;
            info.pfad = datei.into();
            info.name = format!("IMG_{nr:04}");
            liste.push(info);
        }
        p.z.bestand.insert(pfad, liste);
    }
    let a = p.z.auswahlen.first_mut().unwrap();
    a.ordner = ordner_liste;
    a.fotos.clear();
    a.aktuell = erstes.clone();
    // Nur das aktuelle Foto bekommt eine Textur für die Bühne
    let bild = ColorImage::filled([36, 24], Color32::GRAY);
    p.bilder
        .setzen(&p.ctx, erstes.as_ref().unwrap(), Fassung::Klein, bild);

    p.ruhen();
    let _ = p.bilder.gebraucht();
    p.bild(16.0, vec![]);

    // Nur sichtbare Vorschaubilder dürfen gezeichnet und angefordert werden
    let gezeichnet = teile(&p)
        .into_iter()
        .filter(|m| m.teil.starts_with("foto:"))
        .count();
    assert!(
        (10..25).contains(&gezeichnet),
        "nur sichtbare zeichnen, stattdessen {gezeichnet}"
    );
    let angefordert = p.bilder.gebraucht().len();
    assert!(
        angefordert < 25,
        "nur sichtbare anfordern, stattdessen {angefordert}"
    );

    // Flüssig über die 5000 Fotos rollen: zuerst die Vorschauleiste selbst messen allein messen
    let flaeche = oberflaeche::ansicht::aussuchen::Flaechen::neu(&p.z, programm::GROESSE).vorschau;
    let band_mitte = pos2(640.0, p.lage("foto:2500").unwrap().center().y);
    let mut leiste_dauern = Vec::new();
    for _ in 0..30 {
        p.ms += 16.0;
        let beginn = std::time::Instant::now();
        let eingabe = egui::RawInput {
            screen_rect: Some(programm::GROESSE),
            time: Some(p.ms / 1000.0),
            events: vec![Event::PointerMoved(band_mitte)],
            ..Default::default()
        };
        let mut aus = p.ctx.run_ui(eingabe, |ui| {
            let mut blatt =
                oberflaeche::ansicht::Blatt::neu(&p.z, &p.bilder, &mut p.fenster.fluege);
            oberflaeche::ansicht::an(
                ui,
                flaeche,
                &mut blatt,
                oberflaeche::ansicht::aussuchen::vorschau::zeichnen,
            );
        });
        aus.textures_delta.clear();
        leiste_dauern.push(beginn.elapsed().as_secs_f64() * 1000.0);
        let _ = p.bilder.gebraucht();
    }
    leiste_dauern.sort_by(f64::total_cmp);
    let leiste_mitte = leiste_dauern[leiste_dauern.len() / 2];
    println!(
        "5000 Fotos Vorschauleiste: Mitte {leiste_mitte:.2} ms, längstes {:.2} ms",
        leiste_dauern[leiste_dauern.len() - 1]
    );
    // Und im ganzen Fenster über die 5000 Fotos rollen + Rücksprung prüfen
    p.bild(16.0, vec![Event::PointerMoved(band_mitte)]);
    let mut dauern = Vec::new();
    for _ in 0..30 {
        dauern.push(p.bild(16.0, vec![rad(vec2(0.0, -300.0))]));
        let _ = p.bilder.gebraucht();
    }
    dauern.sort_by(f64::total_cmp);
    let mitte = dauern[dauern.len() / 2];
    println!(
        "5000 Fotos ganzes Fenster: Mitte {mitte:.2} ms, längstes {:.2} ms",
        dauern[dauern.len() - 1]
    );
    // Ohne Optimierung und neben anderen Prüfungen dauert es ein Vielfaches
    let hoechstens = if cfg!(debug_assertions) { 60.0 } else { 8.0 };
    assert!(mitte < hoechstens, "{mitte:.2} ms");
    assert!(
        p.lage("zumakt").is_some(),
        "nach weitem Rollen erscheint „Zum aktuellen Foto“"
    );

    // Rücksprung bringt Foto 2500 wieder in den Blick
    let zum = p.lage("zumakt").unwrap().center();
    klicken(&mut p, zum);
    p.ruhen();
    assert!(p.lage("foto:2500").is_some());
    assert!(p.lage("zumakt").is_none());
}

/// Tastatur und Vorleseprogramme: Namen, Rollen, Pfeiltasten am Griff, Umschalt+F10 auf Bild.
#[test]
fn tastatur_und_vorleseprogramme() {
    let mut p = Programm::neu("aussuchen");
    p.ruhen();

    // AccessKit-Knoten prüfen (Griff und Vorschaubilder haben deutsche Namen und Rollen)
    p.ctx.enable_accesskit();
    p.ms += 16.0;
    let aus = p.ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(programm::GROESSE),
            time: Some(p.ms / 1000.0),
            ..Default::default()
        },
        |ui| {
            let _ = p.fenster.zeichnen(ui, &p.z, &p.bilder);
        },
    );
    let baum = aus
        .platform_output
        .accesskit_update
        .expect("AccessKit-Baum fehlt");
    let knoten = |id: &str| {
        baum.nodes
            .iter()
            .find(|(_, k)| k.author_id() == Some(id))
            .map(|(_, k)| k)
    };
    let griff = knoten("griff").expect("Griff fehlt für Vorleseprogramme");
    assert_eq!(griff.role(), egui::accesskit::Role::Button);
    assert!(
        griff
            .label()
            .is_some_and(|l| l.contains("Vorschauleiste") && l.contains("(B)")),
        "Griff-Name: {:?}",
        griff.label()
    );
    let foto1 = knoten("foto:1").expect("foto:1 fehlt für Vorleseprogramme");
    assert_eq!(foto1.role(), egui::accesskit::Role::Button);
    assert!(
        foto1
            .label()
            .is_some_and(|l| l.contains("IMG_2038") && l.contains("behalten")),
        "foto:1-Name: {:?}",
        foto1.label()
    );
    let foto7 = knoten("foto:7").expect("foto:7 fehlt für Vorleseprogramme");
    assert!(
        foto7
            .label()
            .is_some_and(|l| l.contains("IMG_2214") && l.contains("aktuelles Foto")),
        "foto:7-Name: {:?}",
        foto7.label()
    );

    // Fokus auf den Griff legen: Pfeil hoch/runter ändert die Höhe, Enter klappt um
    let griff_id = egui::Id::unique("vorschau::griff");
    p.ctx.memory_mut(|m| m.request_focus(griff_id));
    p.bild(16.0, vec![]);
    p.bild(16.0, taste(Key::ArrowUp, Modifiers::NONE));
    p.ruhen();
    assert_eq!(p.z.einstellungen.aussehen.vorschau_hoehe, 54.0);
    p.bild(16.0, taste(Key::ArrowDown, Modifiers::NONE));
    p.ruhen();
    assert_eq!(p.z.einstellungen.aussehen.vorschau_hoehe, 44.0);
    p.bild(16.0, taste(Key::Enter, Modifiers::NONE));
    p.ruhen();
    assert!(!p.z.einstellungen.aussehen.vorschauleiste);
    p.bild(16.0, taste(Key::Enter, Modifiers::NONE));
    p.ruhen();
    assert!(p.z.einstellungen.aussehen.vorschauleiste);

    // Fokus auf ein Vorschaubild: Umschalt+F10 öffnet große Vorschau, Pfeil blättert, Esc schließt
    let fotos: Vec<_> =
        p.z.fotos(p.auswahl())
            .into_iter()
            .map(|f| f.id.clone())
            .collect();
    let foto1_id = egui::Id::unique(("vorschau::foto", &fotos[1]));
    p.ctx.memory_mut(|m| m.request_focus(foto1_id));
    p.bild(16.0, vec![]);
    p.bild(16.0, taste(Key::F10, Modifiers::SHIFT));
    p.bild(16.0, vec![]);
    assert!(
        p.lage("vorschau-gross").is_some(),
        "Umschalt+F10 öffnet große Vorschau"
    );
    p.bild(16.0, taste(Key::ArrowRight, Modifiers::NONE));
    p.bild(16.0, vec![]);
    assert!(
        teile(&p)
            .into_iter()
            .filter_map(|m| Some(m.text?.text))
            .any(|t| t.contains("IMG_2047")),
        "Pfeil rechts blättert in der großen Vorschau"
    );
    p.bild(16.0, taste(Key::Escape, Modifiers::NONE));
    p.bild(16.0, vec![]);
    assert!(
        p.lage("vorschau-gross").is_none(),
        "Esc schließt die große Vorschau"
    );
}

/// S20: Solange das große Bild offen ist, gelten Tasten und Gesten nicht dem Foto dahinter.
#[test]
fn hinter_dem_grossen_bild_wird_nichts_entschieden() {
    let mut p = Programm::neu("aussuchen");
    p.ruhen();
    let aktuell = p.aktuell();
    let fotos = p.auswahl().fotos.clone();
    let ort = foto_ort(&p, 1);
    p.bild(16.0, vec![Event::PointerMoved(ort), rechts(ort, true)]);
    p.bild(16.0, vec![]);
    for (key, modifiers) in [
        (Key::D, Modifiers::NONE),
        (Key::A, Modifiers::NONE),
        (Key::ArrowRight, Modifiers::NONE),
        (Key::ArrowLeft, Modifiers::NONE),
        (Key::Z, Modifiers::COMMAND),
        (Key::V, Modifiers::NONE),
        (Key::B, Modifiers::NONE),
        (Key::Enter, Modifiers::NONE),
        (Key::Space, Modifiers::NONE),
    ] {
        p.bild(16.0, taste(key, modifiers));
        p.bild(16.0, vec![]);
        assert!(p.lage("vorschau-gross").is_some(), "{key:?} schließt nicht");
    }
    // Mit dem Touchpad weit zur Seite, auch über der Mitte des Fotos
    p.bild(16.0, vec![Event::PointerMoved(MITTE)]);
    for _ in 0..10 {
        p.bild(16.0, vec![rad(vec2(-80.0, 0.0))]);
    }
    p.bild(16.0, vec![rechts(MITTE, false)]);
    p.ruhen();
    assert!(p.lage("vorschau-gross").is_none());
    assert_eq!(p.aktuell(), aktuell);
    assert_eq!(p.auswahl().fotos, fotos);
    assert_eq!(p.z.werkzeug, None);
    assert!(!p.z.vollansicht);
    assert!(p.z.einstellungen.aussehen.vorschauleiste);

    // Danach wirken die Tasten wieder
    p.bild(16.0, taste(Key::D, Modifiers::NONE));
    assert_eq!(p.auswahl().entscheidung(&aktuell), Some(Entscheidung::Ja));
}

/// Mit Tab kommt man an jedem Bild vorbei, auch über Ordnergrenzen, und die Sprungtasten nehmen
/// die Wahl mit.
#[test]
fn tastatur_geht_durch_die_ganze_leiste() {
    let mut p = Programm::mit_vielen();
    p.ruhen();
    let ids: Vec<_> =
        p.z.fotos(p.auswahl())
            .into_iter()
            .map(|f| egui::Id::unique(("vorschau::foto", &f.id)))
            .collect();
    let gewaehlt = |p: &Programm| p.ctx.memory(|m| m.focused());
    let druecken = |p: &mut Programm, key, m| {
        p.bild(16.0, taste(key, m));
        p.bild(16.0, vec![]);
        p.bild(16.0, vec![]);
    };

    let aktuell = p.aktuell();
    let hier = p.z.fotos(p.auswahl());
    let hier = hier.iter().position(|f| f.id == aktuell).unwrap();
    p.ctx.memory_mut(|m| m.request_focus(ids[hier]));
    p.bild(16.0, vec![]);
    druecken(&mut p, Key::Home, Modifiers::NONE);
    assert_eq!(gewaehlt(&p), Some(ids[0]));

    for (nr, id) in ids.iter().enumerate().skip(1) {
        druecken(&mut p, Key::Tab, Modifiers::NONE);
        assert_eq!(gewaehlt(&p), Some(*id), "Tab zu Foto {nr}");
        let lage = p.lage(&format!("foto:{nr}")).unwrap();
        assert!(
            lage.left() > 194.0 && lage.right() < 1086.0,
            "{nr}: {lage:?}"
        );
    }
    druecken(&mut p, Key::Home, Modifiers::NONE);
    assert_eq!(gewaehlt(&p), Some(ids[0]));
    druecken(&mut p, Key::End, Modifiers::NONE);
    assert_eq!(gewaehlt(&p), ids.last().copied());
    druecken(&mut p, Key::PageUp, Modifiers::NONE);
    let davor = gewaehlt(&p).unwrap();
    let davor = ids.iter().position(|id| *id == davor).unwrap();
    assert!((ids.len() - 15..ids.len() - 5).contains(&davor), "{davor}");
    druecken(&mut p, Key::PageDown, Modifiers::NONE);
    assert_eq!(gewaehlt(&p), ids.last().copied());
    assert_eq!(p.aktuell(), aktuell, "Wählen öffnet noch nichts");

    // Groß ansehen und zurück: Die Wahl bleibt, Enter springt hin
    druecken(&mut p, Key::Menu, Modifiers::NONE);
    assert!(p.lage("vorschau-gross").is_some());
    druecken(&mut p, Key::Escape, Modifiers::NONE);
    assert!(p.lage("vorschau-gross").is_none());
    assert_eq!(gewaehlt(&p), ids.last().copied());
    druecken(&mut p, Key::Enter, Modifiers::NONE);
    let letztes = p.z.fotos(p.auswahl()).last().unwrap().id.clone();
    assert_eq!(p.aktuell(), letztes);
}

/// Beim Springen zu einem weit entfernten Foto rollt die Leiste mit, ohne dass „Zum aktuellen
/// Foto“ dazwischen aufblitzt.
#[test]
fn springen_laesst_den_knopf_nicht_aufblitzen() {
    let mut p = Programm::mit_vielen();
    p.ruhen();
    let erstes = p.z.fotos(p.auswahl())[0].id.clone();
    p.tun(kern::befehl::Befehl::FotoZeigen(erstes));
    for _ in 0..40 {
        p.bild(16.0, vec![]);
        assert!(p.lage("zumakt").is_none());
    }
    assert!(p.lage("foto:0").unwrap().left() > 190.0);
}

/// S20: Das große Bild lädt sich und seine Nachbarn, ohne am Stand etwas zu ändern. Neins sind
/// in der Leiste grau.
#[test]
fn grosses_bild_laedt_nach_und_neins_sind_grau() {
    use kern::befehl::{Auftrag, Befehl};

    let mut p = Programm::neu("aussuchen");
    p.ruhen();
    let fotos: Vec<_> = p.z.fotos(p.auswahl());
    let fotos: Vec<_> = fotos.into_iter().map(|f| f.id.clone()).collect();
    let _ = p.bilder.gebraucht();
    p.bild(16.0, vec![]);
    let gebraucht = p.bilder.gebraucht();
    let grau: Vec<_> = gebraucht
        .iter()
        .filter(|(_, art)| *art == Fassung::KleinGrau)
        .map(|(f, _)| f.clone())
        .collect();
    assert_eq!(grau, [fotos[6].clone()]);

    let vorher = (p.z.auswahlen.clone(), p.z.einstellungen.clone());
    let (aktuell, zeit) = (p.aktuell(), p.z.jetzt);
    let letztes = fotos.len() - 1;
    let auftraege = kern::anwenden(
        &mut p.z,
        Befehl::VorschauFotoZeigen(Some(fotos[letztes].clone())),
        zeit,
    );
    let geladen = [&fotos[letztes], &fotos[0], &fotos[letztes - 1], &aktuell];
    assert_eq!(auftraege, geladen.map(|f| Auftrag::Laden(f.clone())));
    let auftraege = kern::anwenden(&mut p.z, Befehl::VorschauFotoZeigen(None), zeit);
    assert_eq!(auftraege, [Auftrag::Laden(aktuell)]);
    assert_eq!((p.z.auswahlen.clone(), p.z.einstellungen.clone()), vorher);
}
