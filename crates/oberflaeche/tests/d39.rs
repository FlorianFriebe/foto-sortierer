//! Groß ansehen und Diashow (D39): alles mit Maus und Tastatur, auch im kleinsten Fenster.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod programm;

use std::collections::BTreeSet;

use egui::{
    Color32, ColorImage, CursorIcon, Event, Key, MouseWheelSource, MouseWheelUnit, PointerButton,
    Pos2, Rect, TouchPhase, accesskit, pos2, vec2,
};
use kern::{
    auswahl::{FotoId, Lage},
    befehl::{Auftrag, Befehl},
    einstellungen::{DiaUebergang, Diashow},
    zustand::{Ansicht, Bereich, Werkzeug},
};
use oberflaeche::{bilder::Fassung, kennung};
use programm::{
    GROESSE, MITTE,
    uebersicht::{FREI, KLEIN, OHNE, Test},
};

fn rad(y: f32) -> Event {
    Event::MouseWheel {
        unit: MouseWheelUnit::Line,
        delta: vec2(0.0, y),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Unknown,
        modifiers: OHNE,
    }
}

fn rechts(ort: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos: ort,
        button: PointerButton::Secondary,
        pressed,
        modifiers: OHNE,
    }
}

trait D39 {
    fn gross(&self) -> Option<&FotoId>;
    fn geladen(&mut self, foto: &FotoId);
    fn diashow(anzahl: usize, aendern: impl FnOnce(&mut Diashow)) -> Test;
    fn knoten(&self, name: &str) -> bool;
    fn mit_tab(&mut self) -> BTreeSet<String>;
}

impl D39 for Test {
    fn gross(&self) -> Option<&FotoId> {
        self.p.z.ansehen.gross.as_ref()
    }

    fn geladen(&mut self, foto: &FotoId) {
        let bild = ColorImage::filled([60, 40], Color32::BLUE);
        self.p
            .bilder
            .setzen(&self.p.ctx, foto, Fassung::Original, bild);
    }

    /// Läuft gerade an, alle Bilder sind geladen.
    fn diashow(anzahl: usize, aendern: impl FnOnce(&mut Diashow)) -> Test {
        let mut t = Test::viele(anzahl, 50);
        for foto in t.gezeigte() {
            t.geladen(&foto);
        }
        aendern(&mut t.p.z.einstellungen.bedienung.diashow);
        t.klick_mit("dia", OHNE);
        assert!(t.p.z.ansehen.diashow);
        t
    }

    fn knoten(&self, name: &str) -> bool {
        let baum = self.vorgelesen.as_ref().unwrap();
        baum.nodes.iter().any(|(_, k)| k.label() == Some(name))
    }

    /// Alles, wohin Tab führt.
    fn mit_tab(&mut self) -> BTreeSet<String> {
        let mut alle = BTreeSet::new();
        for _ in 0..30 {
            self.taste(Key::Tab, OHNE);
            alle.insert(self.gewaehlt().0);
        }
        alle
    }
}

#[test]
fn gross_mit_der_maus_oeffnen_blaettern_und_schliessen() {
    let mut t = Test::viele(12, 6);
    let fotos = t.gezeigte();
    t.klick("gross:2");
    assert_eq!(t.gross(), Some(&fotos[2]));
    assert!(t.knoten("IMG_0002, Bild 3 von 12"));
    t.klick("gblatt:1");
    assert_eq!(t.gross(), Some(&fotos[3]));
    t.klick("gblatt:-1");
    t.klick("gblatt:-1");
    t.klick("gblatt:-1");
    t.klick("gblatt:-1");
    assert_eq!(t.gross(), Some(&fotos[11]), "es geht im Kreis");
    // Klick und Rad daneben erreichen die Übersicht nicht.
    let rollt = t.lage("gross:0");
    t.druecken(MITTE, PointerButton::Primary, OHNE);
    t.druecken(MITTE, PointerButton::Secondary, OHNE);
    t.bild(OHNE, vec![Event::PointerMoved(MITTE), rad(-5.0)]);
    t.ruhen();
    assert_eq!(t.gross(), Some(&fotos[11]));
    assert_eq!(t.lage("gross:0"), rollt);
    t.klick("zu");
    assert_eq!(t.gross(), None);
}

#[test]
fn gross_mit_der_tastatur() {
    let mut t = Test::viele(12, 6);
    let fotos = t.gezeigte();
    t.tab_bis("gross:4");
    t.taste(Key::Enter, OHNE);
    assert_eq!(t.gross(), Some(&fotos[4]));
    t.taste(Key::ArrowRight, OHNE);
    t.taste(Key::ArrowRight, OHNE);
    t.taste(Key::ArrowLeft, OHNE);
    assert_eq!(t.gross(), Some(&fotos[5]));
    t.ruhen();
    let nur_hier: BTreeSet<_> = [
        "zu",
        "gblatt:-1",
        "gblatt:1",
        "gw:rot",
        "gw:format",
        "nach:5/crop",
        "nach:5/licht",
        "nach:5/text",
    ]
    .map(String::from)
    .into();
    assert_eq!(t.mit_tab(), nur_hier, "nichts von der Übersicht dahinter");
    t.taste(Key::Escape, OHNE);
    t.ruhen();
    assert_eq!(t.gross(), None);
    assert_eq!(t.gewaehlt().0, "gross:5", "dort geht es weiter");
}

/// Wer weit geblättert hat, sieht danach das Bild, bei dem es aufhörte.
#[test]
fn schliessen_rollt_zum_letzten_bild() {
    let mut t = Test::viele(200, 50);
    t.klick("gross:0");
    for _ in 0..150 {
        t.taste(Key::ArrowRight, OHNE);
    }
    t.taste(Key::Escape, OHNE);
    t.ruhen();
    let lage = t.lage("gross:150");
    assert!(
        GROESSE.shrink2(vec2(0.0, 60.0)).contains_rect(lage),
        "{lage}"
    );
}

#[test]
fn drehen_und_lage_gelten_dem_grossen_bild() {
    let mut t = Test::viele(6, 6);
    let foto = t.gezeigte()[1].clone();
    let bearbeitung = |t: &Test| t.p.z.bearbeitung(t.p.auswahl(), &foto);
    t.klick("gross:1");
    t.klick("gw:rot");
    assert_eq!(bearbeitung(&t).drehung, 1);
    t.taste(Key::R, OHNE);
    assert_eq!(bearbeitung(&t).drehung, 2);
    let quer = t.lage("mini");
    t.klick("gw:format");
    assert_eq!(bearbeitung(&t).lage, Lage::Hochkant);
    assert!(t.steht_da("Hochkant"));
    let hoch = t.lage("mini");
    assert!(quer.width() > quer.height() && hoch.width() < hoch.height());
    t.taste(Key::H, OHNE);
    t.taste(Key::F, OHNE);
    t.ruhen();
    assert_eq!(bearbeitung(&t).lage, Lage::Ganz);
    assert!(t.steht_da("Ganz"));
    assert_eq!(t.gross(), Some(&foto));
}

/// Abnahme: Bearbeiten aus der großen Ansicht führt zum selben Bild zurück.
#[test]
fn bearbeiten_fuehrt_zum_selben_grossen_bild_zurueck() {
    let wege = [
        ("crop", Key::Z, Werkzeug::Zuschnitt),
        ("licht", Key::L, Werkzeug::Anpassen),
        ("text", Key::T, Werkzeug::Text),
    ];
    for (teil, taste, werkzeug) in wege {
        for mit_maus in [true, false] {
            let mut t = Test::viele(8, 8);
            let foto = t.gezeigte()[2].clone();
            t.klick("gross:2");
            if mit_maus {
                t.klick_mit(&format!("nach:2/{teil}"), OHNE);
            } else {
                t.taste(taste, OHNE);
            }
            assert_eq!(t.p.z.ansicht, Ansicht::Aussuchen);
            assert_eq!(t.p.z.werkzeug, Some(werkzeug));
            assert_eq!(t.p.aktuell(), foto);
            assert!(t.p.fenster.fluege.laeuft(), "es fliegt auf die Karte");
            t.ruhen();
            t.taste(Key::Escape, OHNE);
            assert_eq!(t.p.z.ansicht, Ansicht::Ansehen);
            assert_eq!(t.gross(), Some(&foto));
            t.ruhen();
            t.taste(Key::ArrowRight, OHNE);
            t.taste(Key::Escape, OHNE);
            t.ruhen();
            assert_eq!(t.p.z.ansicht, Ansicht::Ansehen);
            assert_eq!(t.gewaehlt().0, "gross:3");
        }
    }
}

#[test]
fn das_bild_fliegt_auf_und_zu() {
    let mut t = Test::viele(6, 6);
    let klein = t.lage("gross:1");
    t.klick_mit("gross:1", OHNE);
    assert!(t.p.fenster.fluege.laeuft());
    t.ruhen();
    assert!(!t.p.fenster.fluege.laeuft());
    let gross = t.lage("mini");
    assert!(gross.width() > 3.0 * klein.width());
    t.taste(Key::Escape, OHNE);
    assert!(t.p.fenster.fluege.laeuft());
    assert!(t.p.lage("mini").is_none());
    t.ruhen();
    assert_eq!(t.lage("gross:1"), klein);
}

#[test]
fn rechts_halten_zeigt_kurz_und_das_rad_blaettert() {
    let mut t = Test::viele(12, 12);
    let fotos = t.gezeigte();
    let ort = t.lage("gross:3").center();
    let platz = t.lage("gross:3");
    t.auftraege.clear();
    t.bild(OHNE, vec![Event::PointerMoved(ort)]);
    t.bild(OHNE, vec![rechts(ort, true)]);
    t.bild(OHNE, vec![]);
    assert!(t.p.lage("kurz-gross").is_none(), "noch nicht lang genug");
    t.vergehen(0.3);
    t.vergehen(0.1);
    assert!(t.p.lage("kurz-gross").is_some());
    assert!(t.auftraege.contains(&Auftrag::Laden(fotos[3].clone())));
    t.bild(OHNE, vec![rad(-1.0)]);
    t.vergehen(0.1);
    t.vergehen(0.1);
    assert!(t.steht_da("IMG_0004"));
    assert!(t.auftraege.contains(&Auftrag::Laden(fotos[4].clone())));
    t.bild(OHNE, vec![rechts(ort, false)]);
    t.bild(OHNE, vec![]);
    t.maus(FREI);
    t.ruhen();
    assert!(t.p.lage("kurz-gross").is_none());
    assert_eq!(t.lage("gross:3"), platz, "die Seite rollt nicht mit");
    assert!(t.p.lage("alle-markieren").is_none(), "kein Menü danach");
    assert_eq!(t.gross(), None);
    assert_eq!(t.markiert(), 0);
    // Ein kurzer Klick öffnet weiter das Menü.
    t.druecken(ort, PointerButton::Secondary, OHNE);
    t.ruhen();
    assert!(t.p.lage("alle-markieren").is_some());
}

/// Alles liegt im Fenster und überlappt sich nicht, auch bei 980 × 588.
#[test]
fn kleinstes_fenster_zeigt_beide_leisten_ganz() {
    for diashow in [false, true] {
        let mut t = Test::diashow(200, |_| {});
        t.fenster = KLEIN;
        let mut teile = vec!["zu", "gblatt:-1", "gblatt:1"];
        if diashow {
            teile.extend(["dia:halt", "dia:stelle", "mini"]);
        } else {
            t.tun(Befehl::Diashow(false));
            t.tun(Befehl::GrossZeigen(t.gezeigte()[0].clone()));
            teile.extend(["gw:rot", "gw:format", "nach:0/crop", "nach:0/text", "mini"]);
        }
        for _ in 0..60 {
            t.bild(OHNE, vec![]);
        }
        let lagen: Vec<_> = teile.iter().map(|teil| t.lage(teil)).collect();
        for (nr, lage) in lagen.iter().enumerate() {
            assert!(KLEIN.contains_rect(*lage), "{} {lage}", teile[nr]);
            for andere in &lagen[..nr] {
                assert!(!lage.shrink(0.5).intersects(*andere), "{}", teile[nr]);
            }
        }
        let leiste = t.lage("bar unten");
        assert!((leiste.center().x - 490.0).abs() < 1.0, "{leiste}");
    }
}

/// Wie im Prototyp: Die Diashow zeigt ein Bild auf demselben Grund und mit demselben Rand wie die
/// große Ansicht. Umzustellen mit `AUF_SCHWARZ` in `ansehen/diashow.rs`.
#[test]
fn diashow_sieht_aus_wie_ein_grosses_bild() {
    let aussehen = |t: &Test, flaeche: &str| {
        let teile = kennung::aufgezeichnet(&t.p.ctx);
        let teil = |name| teile.iter().find(|m| m.teil == name).unwrap();
        let (flaeche, bild) = (teil(flaeche), teil("mini"));
        (flaeche.lage, flaeche.grund, bild.lage, bild.ecken)
    };
    let mut t = Test::diashow(4, |_| {});
    t.vergehen(1.0);
    let diashow = aussehen(&t, "diashow");
    assert!(diashow.1.is_some_and(|grund| grund != Color32::BLACK));
    assert_eq!(diashow.0, GROESSE);
    assert!(diashow.0.shrink(20.0).contains_rect(diashow.2));
    t.tun(Befehl::Diashow(false));
    t.tun(Befehl::GrossZeigen(t.gezeigte()[0].clone()));
    t.vergehen(1.0);
    assert_eq!(aussehen(&t, "gross"), diashow);
}

#[test]
fn diashow_wechselt_nach_der_eingestellten_zeit() {
    for (dauer, genau) in [(8.0, 8.0), (2.0, 2.0), (60.0, 60.0)] {
        let mut t = Test::diashow(5, |d| d.dauer = dauer);
        let fotos = t.gezeigte();
        assert_eq!(t.gross(), Some(&fotos[0]));
        for foto in fotos.iter().cycle().skip(1).take(7) {
            t.vergehen(genau - 0.3);
            assert_ne!(t.gross(), Some(foto), "zu früh");
            t.vergehen(0.4);
            assert_eq!(t.gross(), Some(foto));
        }
    }
}

/// Ist das nächste noch nicht geladen, bleibt das alte stehen und bekommt danach seine ganze Zeit.
#[test]
fn diashow_wartet_auf_das_naechste_bild() {
    let mut t = Test::viele(4, 4);
    let fotos = t.gezeigte();
    t.geladen(&fotos[0]);
    t.klick_mit("dia", OHNE);
    t.vergehen(8.1);
    assert_eq!(t.gross(), Some(&fotos[1]));
    assert!(t.auftraege.contains(&Auftrag::Laden(fotos[1].clone())));
    t.vergehen(20.0);
    assert_eq!(t.gross(), Some(&fotos[1]), "es läuft nicht davon");
    assert!(t.knoten("IMG_0000, Bild 1 von 4"), "noch das alte");
    t.geladen(&fotos[1]);
    t.vergehen(0.1);
    assert!(t.knoten("IMG_0001, Bild 2 von 4"));
    t.vergehen(7.0);
    assert_eq!(t.gross(), Some(&fotos[1]));
    // Ein unlesbares hält den Rest nicht auf.
    let grund = "Datei beschädigt".to_owned();
    t.p.bilder.fehler_setzen(&fotos[2], grund);
    t.geladen(&fotos[3]);
    t.vergehen(1.0);
    assert_eq!(t.gross(), Some(&fotos[2]));
    t.vergehen(8.1);
    assert_eq!(t.gross(), Some(&fotos[3]));
}

#[test]
fn leertaste_haelt_an_und_startet_aus_der_grossen_ansicht() {
    let mut t = Test::diashow(5, |_| {});
    let fotos = t.gezeigte();
    t.taste(Key::Space, OHNE);
    assert!(t.p.z.ansehen.angehalten);
    t.vergehen(30.0);
    assert_eq!(t.gross(), Some(&fotos[0]));
    t.taste(Key::ArrowRight, OHNE);
    assert_eq!(t.gross(), Some(&fotos[1]), "blättern geht trotzdem");
    t.taste(Key::Space, OHNE);
    t.vergehen(7.5);
    assert_eq!(t.gross(), Some(&fotos[1]));
    t.vergehen(0.6);
    assert_eq!(t.gross(), Some(&fotos[2]));
    t.taste(Key::Escape, OHNE);
    assert!(t.gross().is_none() && !t.p.z.ansehen.diashow);
    t.ruhen();

    t.klick("gross:3");
    t.taste(Key::Space, OHNE);
    assert!(t.p.z.ansehen.diashow);
    assert_eq!(t.gross(), Some(&fotos[3]));
}

#[test]
fn leiste_der_diashow_verschwindet_nach_zweieinhalb_sekunden() {
    let mut t = Test::diashow(3, |_| {});
    t.vergehen(2.2);
    assert!(t.p.lage("dia:halt").is_some());
    t.vergehen(0.4);
    t.vergehen(0.5);
    assert!(t.p.lage("dia:halt").is_none());
    assert_eq!(t.cursor, CursorIcon::None);
    // Danach zeichnet das Fenster erst wieder, wenn das nächste Bild dran ist.
    assert!(t.ruht.as_secs_f64() > 3.0, "{:?}", t.ruht);
    t.maus(pos2(300.0, 300.0));
    t.vergehen(0.3);
    t.klick_mit("dia:halt", OHNE);
    assert!(t.p.z.ansehen.angehalten);
    // Nach einem Klick auf einen Knopf hält die Leertaste weiter die Diashow an.
    t.vergehen(3.0);
    t.vergehen(0.5);
    t.taste(Key::Space, OHNE);
    assert!(!t.p.z.ansehen.angehalten);
}

#[test]
fn diashow_mit_maus_und_tastatur_bedienen() {
    let mut t = Test::diashow(5, |_| {});
    let fotos = t.gezeigte();
    t.klick_mit("gblatt:1", OHNE);
    t.klick_mit("gblatt:1", OHNE);
    t.klick_mit("gblatt:-1", OHNE);
    assert_eq!(t.gross(), Some(&fotos[1]));
    assert!(t.steht_da("2 / 5"));
    let nur_hier = ["zu", "gblatt:-1", "dia:halt", "gblatt:1"].map(String::from);
    assert_eq!(t.mit_tab(), nur_hier.into());
    t.tab_bis("dia:halt");
    t.taste(Key::Enter, OHNE);
    assert!(t.p.z.ansehen.angehalten);
    t.tab_bis("zu");
    t.taste(Key::Enter, OHNE);
    assert!(t.gross().is_none());
    assert!(t.auftraege.contains(&Auftrag::Vollbild(true)));
    assert_eq!(t.auftraege.last(), Some(&Auftrag::Vollbild(false)));
    let baum = t.vorgelesen.as_ref().unwrap();
    for (_, k) in &baum.nodes {
        if k.role() == accesskit::Role::Button {
            assert!(k.label().is_some_and(|l| !l.is_empty()), "{k:?}");
        }
    }
}

/// Wo ein Bild gerade wirklich gemalt ist, steht im Netz. Hier genügt, wann noch etwas läuft.
#[test]
fn uebergaenge_dauern_oder_wechseln_sofort() {
    for (uebergang, laeuft) in [
        (DiaUebergang::Ueberblenden, true),
        (DiaUebergang::Schieben, true),
        (DiaUebergang::Ohne, false),
    ] {
        let mut t = Test::diashow(4, |d| d.uebergang = uebergang);
        t.vergehen(4.0);
        t.vergehen(1.0);
        t.taste(Key::ArrowRight, OHNE);
        assert_eq!(t.ruht.is_zero(), laeuft, "{uebergang:?}");
        t.vergehen(0.8);
        assert!(!t.ruht.is_zero(), "{uebergang:?}");
    }
}

#[test]
fn datum_nur_wenn_gewuenscht_und_bekannt() {
    let t = Test::diashow(4, |_| {});
    assert!(t.p.lage("dia:datum").is_none());
    let mut t = Test::diashow(4, |d| d.datum = true);
    let foto = t.gross().unwrap().clone();
    let zeit = t.p.z.foto(&foto).unwrap().zeit;
    t.ruhen();
    assert!(t.steht_da(&zeit.format("%d.%m.%Y").to_string()));
    let ganz: Rect = GROESSE;
    assert!(ganz.contains_rect(t.lage("dia:datum")));
    for f in t.p.z.bestand.values_mut().flatten() {
        f.aufnahme_bekannt = false;
    }
    t.bild(OHNE, vec![]);
    assert!(t.p.lage("dia:datum").is_none());
}

/// Hinter Einstellungen und Einführung ruht die Diashow und nimmt ihnen weder Tastatur noch Zeiger.
#[test]
fn diashow_ruht_solange_etwas_darueber_liegt() {
    for bereich in [Bereich::Tasten, Bereich::SoGehts] {
        let mut t = Test::diashow(5, |_| {});
        let fotos = t.gezeigte();
        t.vergehen(4.0);
        if bereich == Bereich::Tasten {
            t.taste(Key::F1, OHNE);
        } else {
            t.tun(Befehl::EinstellungenOeffnen(bereich));
        }
        t.ruhen();
        assert_eq!(t.p.z.einstellungen_offen, Some(bereich));
        let knopf = if bereich == Bereich::Tasten {
            "tastenaendern"
        } else {
            "einfuehrung"
        };
        t.maus(t.lage("sh").center());
        t.tab_bis(knopf);
        for _ in 0..5 {
            t.vergehen(4.0);
            assert_eq!(t.gewaehlt().0, knopf);
            assert_ne!(t.cursor, CursorIcon::None);
        }
        if bereich == Bereich::SoGehts {
            t.taste(Key::Enter, OHNE);
            t.ruhen();
            t.taste(Key::Space, OHNE);
            assert!(t.steht_da("2 von 4") && !t.p.z.ansehen.angehalten);
            for _ in 0..5 {
                t.vergehen(4.0);
                assert_ne!(t.cursor, CursorIcon::None);
            }
            t.taste(Key::Enter, OHNE);
            assert!(t.steht_da("3 von 4"));
        }
        t.taste(Key::Escape, OHNE);
        assert_eq!(t.p.z.einstellungen_offen, None);
        assert!(t.p.z.ansehen.diashow, "Esc schließt nur, was vorn liegt");
        // Vier von acht Sekunden sind noch übrig
        t.vergehen(3.5);
        assert_eq!(t.gross(), Some(&fotos[0]), "{bereich:?}");
        t.vergehen(0.6);
        assert_eq!(t.gross(), Some(&fotos[1]), "{bereich:?}");
        t.vergehen(3.0);
        assert_eq!(t.cursor, CursorIcon::None, "danach wie immer");
    }
}

/// Ein Laufwerk fehlt plötzlich: Es geht an derselben Stelle weiter, vor wie zurück.
#[test]
fn fehlt_das_bild_geht_die_diashow_an_seiner_stelle_weiter() {
    for (taste, danach) in [
        (None, 5),
        (Some(Key::ArrowRight), 5),
        (Some(Key::ArrowLeft), 3),
    ] {
        let mut t = Test::diashow(8, |_| {});
        let reihe = t.p.z.ansehen.reihe.clone();
        for _ in 0..4 {
            t.taste(Key::ArrowRight, OHNE);
        }
        assert_eq!(t.gross(), Some(&reihe[4]));
        for fotos in t.p.z.bestand.values_mut() {
            fotos.retain(|f| f.id != reihe[4]);
        }
        match taste {
            Some(taste) => t.taste(taste, OHNE),
            None => t.vergehen(9.0),
        }
        assert_eq!(t.gross(), Some(&reihe[danach]));
    }
}

/// „Weiter aussuchen“ zeigt nach dem Nachbearbeiten kein fertiges Bild, das ein Nein wegnähme.
#[test]
fn weiter_aussuchen_nach_dem_bearbeiten_geht_beim_offenen_foto_weiter() {
    let mut t = Test::neu("ansehen");
    let ja = t.ja();
    t.klick("gross:1");
    t.taste(Key::Z, OHNE);
    assert_eq!(t.p.z.werkzeug, Some(Werkzeug::Zuschnitt));
    t.taste(Key::Escape, OHNE);
    t.taste(Key::Escape, OHNE);
    t.ruhen();
    assert_eq!(t.p.z.ansicht, Ansicht::Ansehen);
    t.klick("go:aussuchen");
    assert_eq!(t.p.z.ansicht, Ansicht::Aussuchen);
    assert_eq!(t.p.auswahl().entscheidung(&t.p.aktuell()), None);
    t.taste(Key::ArrowLeft, OHNE);
    assert_eq!(t.ja(), ja);
}
