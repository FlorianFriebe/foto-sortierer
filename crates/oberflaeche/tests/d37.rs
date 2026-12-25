//! Schlussseite, letzte Kontrolle und zwei Durchgänge (D37), mit Maus und Tastatur, auch im
//! kleinsten Fenster.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod programm;

use std::collections::BTreeMap;

use egui::{
    Color32, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, accesskit, pos2,
};
use kern::{
    anwenden,
    auswahl::{Ablauf, Entscheidung, FotoId, Phase},
    befehl::{Befehl, Meldung},
    kontrolle::Grund,
    zustand::{Ansicht, Filter, Werkzeug, Zeit},
};
use oberflaeche::{
    kennung::{Merkmal, aufgezeichnet},
    schrift::schrift,
};
use programm::{GROESSE, Programm};

/// Das kleinste Fenster ohne Titelleiste
const KLEIN: Rect = Rect {
    min: Pos2::ZERO,
    max: pos2(980.0, 588.0),
};
/// Neben allem
const FREI: Pos2 = pos2(4.0, 300.0);
const ZUSCHNITT: Option<Werkzeug> = Some(Werkzeug::Zuschnitt);

struct Test {
    p: Programm,
    fenster: Rect,
    vorgelesen: Option<accesskit::TreeUpdate>,
    /// Texte, wie sie gezeichnet sind, mit ihrer Höhe und Deckkraft
    gezeichnet: Vec<(String, f32, f32)>,
}

fn geschrieben(form: &Shape, texte: &mut Vec<(String, f32, f32)>) {
    match form {
        Shape::Vec(formen) => formen.iter().for_each(|f| geschrieben(f, texte)),
        Shape::Text(t) => {
            texte.push((t.galley.text().to_owned(), t.pos.y, t.opacity_factor));
        }
        _ => {}
    }
}

impl Test {
    fn neu(zustand: &str) -> Self {
        let mut t = Self {
            p: Programm::neu(zustand),
            fenster: GROESSE,
            vorgelesen: None,
            gezeichnet: vec![],
        };
        t.p.ctx.enable_accesskit();
        t.bild(vec![Event::PointerMoved(FREI)]);
        t.ruhen();
        t
    }

    /// Bei „Nacheinander“ sind drei von vierzehn behalten, alles ist entschieden.
    fn nacheinander() -> Self {
        let mut t = Self::neu("aussuchen");
        t.tun(Befehl::AblaufSetzen(Ablauf::Nacheinander));
        t.ruhen();
        assert_eq!(t.p.z.werkzeug, None);
        t.taste(Key::ArrowRight);
        assert_eq!(t.p.z.werkzeug, None, "geht nicht von allein auf");
        while t.p.z.aktuell().is_some() {
            t.taste(Key::ArrowLeft);
        }
        t.ruhen();
        t
    }

    fn bild(&mut self, events: Vec<Event>) {
        let p = &mut self.p;
        p.ms += 16.0;
        let eingabe = RawInput {
            screen_rect: Some(self.fenster),
            time: Some(p.ms / 1000.0),
            events,
            ..Default::default()
        };
        let (fenster, z, bilder) = (&mut p.fenster, &p.z, &p.bilder);
        let mut befehle = Vec::new();
        let mut aus = p.ctx.run_ui(eingabe, |ui| {
            befehle.extend(fenster.zeichnen(ui, z, bilder));
        });
        aus.textures_delta.clear();
        self.gezeichnet.clear();
        for form in &aus.shapes {
            geschrieben(&form.shape, &mut self.gezeichnet);
        }
        self.vorgelesen = aus.platform_output.accesskit_update;
        for befehl in befehle {
            self.tun(befehl);
        }
    }

    fn tun(&mut self, befehl: Befehl) {
        let zeit = Zeit {
            ms: self.p.ms as u64,
            ..self.p.z.jetzt
        };
        drop(anwenden(&mut self.p.z, befehl, zeit));
    }

    fn ruhen(&mut self) {
        for _ in 0..90 {
            self.bild(vec![]);
        }
    }

    fn teile(&self) -> Vec<Merkmal> {
        aufgezeichnet(&self.p.ctx)
    }

    fn texte(&self) -> Vec<String> {
        let teile = self.teile().into_iter();
        teile.filter_map(|m| Some(m.text?.text)).collect()
    }

    #[track_caller]
    fn steht_da(&self, text: &str) {
        let texte = self.texte();
        assert!(texte.iter().any(|t| t == text), "{text} fehlt in {texte:?}");
    }

    /// Kennung unter der Kopfzeile, oben heißen Schritt und Zähler zum Teil genauso.
    fn ort(&self, teil: &str) -> Option<Rect> {
        let teile = self.teile();
        let hier = |m: &&Merkmal| m.teil == teil && m.lage.top() > 60.0;
        teile.iter().find(hier).map(|m| m.lage)
    }

    #[track_caller]
    fn klick(&mut self, teil: &str) {
        let Some(lage) = self.ort(teil) else {
            panic!("{teil} fehlt: {:?}", self.texte());
        };
        self.klick_auf(lage.center());
    }

    fn klick_auf(&mut self, pos: Pos2) {
        self.bild(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.bild(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.bild(vec![Event::PointerMoved(FREI)]);
        self.ruhen();
    }

    fn taste(&mut self, key: Key) {
        self.bild(programm::taste(key, Modifiers::NONE));
        self.bild(vec![]);
        self.bild(vec![]);
    }

    /// Mit Tab zu diesem Knopf und Enter. `name`: So liest ihn ein Vorleseprogramm vor.
    #[track_caller]
    fn tab(&mut self, name: &str) {
        let mut weg = Vec::new();
        for _ in 0..40 {
            self.taste(Key::Tab);
            let baum = self.vorgelesen.as_ref().unwrap();
            let knoten = baum.nodes.iter().find(|(id, _)| *id == baum.focus);
            let hier = knoten.unwrap().1.label().unwrap_or_default().to_owned();
            if hier == name {
                self.taste(Key::Enter);
                return self.ruhen();
            }
            weg.push(hier);
        }
        panic!("{name} ist mit Tab nicht zu erreichen: {weg:?}");
    }

    fn behaltene(&self) -> Vec<FotoId> {
        let a = self.p.auswahl();
        let fotos = self.p.z.fotos(a).into_iter().map(|f| f.id.clone());
        let ja = |f: &FotoId| a.entscheidung(f) == Some(Entscheidung::Ja);
        fotos.filter(ja).collect()
    }

    fn hinweise(&mut self, gruende: Vec<Vec<Grund>>) {
        let alle = self.behaltene().into_iter().zip(gruende).collect();
        self.tun(Befehl::Gemeldet(Meldung::BilderMitHinweis(alle)));
        self.ruhen();
    }

    fn hier(&self) -> (Phase, bool, Option<Werkzeug>) {
        let z = &self.p.z;
        (self.p.auswahl().phase, z.aktuell().is_some(), z.werkzeug)
    }
}

#[test]
fn schlussseite_mit_maus_und_tastatur() {
    let mut t = Test::neu("aussuchen-fertig");
    t.steht_da("Alles entschieden");
    t.steht_da("2 Ja, 12 Nein. Deine Originale sind unverändert.");
    // Ohne Anlass steht nichts Weiteres da
    for teil in ["phase2", "kontrolle", "naechster"] {
        assert!(t.ort(teil).is_none(), "{teil}");
    }
    t.klick("go:ansehen");
    assert_eq!(t.p.z.ansicht, Ansicht::Ansehen);
    assert_eq!(t.p.z.ansehen.filter, Filter::Alle);
    t.klick("go:aussuchen");
    t.steht_da("Alles entschieden");
    t.tab("Bilder ansehen");
    assert_eq!(t.p.z.ansicht, Ansicht::Ansehen);
    t.klick("go:aussuchen");

    // Zurück geht es mit Klick, Tab und Rücktaste
    t.klick("undo");
    assert_eq!(t.p.z.zahlen(t.p.auswahl()).offen, 1);
    t.taste(Key::ArrowLeft);
    t.ruhen();
    t.tab("Rückgängig");
    assert!(t.p.z.aktuell().is_some());
    t.taste(Key::ArrowLeft);
    t.taste(Key::Backspace);
    assert!(t.p.z.aktuell().is_some());
}

#[test]
fn schlussseite_erscheint_nacheinander() {
    let mut t = Test::neu("aussuchen-fertig");
    t.klick("undo");
    t.taste(Key::ArrowLeft);
    let hier = |t: &Test, text: &str| {
        let mut alle = t.gezeichnet.iter();
        alle.find(|(da, ..)| da == text).cloned()
    };
    let titel = "Alles entschieden";
    let satz = "2 Ja, 12 Nein. Deine Originale sind unverändert.";
    let ende: Vec<_> = {
        let mut fertig = Test::neu("aussuchen-fertig");
        fertig.ruhen();
        [titel, satz]
            .map(|text| hier(&fertig, text).unwrap().1)
            .into()
    };
    // Mittendrin sind beide noch unterwegs, der Satz etwas weiter zurück
    let mitten = (0..30).any(|_| {
        t.bild(vec![]);
        let da = [titel, satz].map(|text| hier(&t, text));
        let [Some(titel), Some(satz)] = da else {
            return false;
        };
        let rest = [titel.1 - ende[0], satz.1 - ende[1]];
        rest[0] > 0.5 && rest[1] > rest[0] + 0.5
    });
    assert!(mitten);
    t.ruhen();
    for (text, ende) in [titel, satz].into_iter().zip(ende) {
        assert!((hier(&t, text).unwrap().1 - ende).abs() < 0.1, "{text}");
    }
}

#[test]
fn nacheinander_erst_aussuchen_dann_zuschneiden() {
    let mut t = Test::nacheinander();
    t.steht_da("Aussuchen geschafft");
    t.steht_da("3 Ja, 11 Nein. Deine Originale sind unverändert.");
    t.steht_da("Jetzt 3 Bilder zuschneiden");
    // Auch hier geht es zuerst zu den Bildern, wer will
    t.klick("go:ansehen");
    assert_eq!(t.p.z.ansicht, Ansicht::Ansehen);
    t.klick("go:aussuchen");
    t.klick("phase2");
    assert_eq!(t.hier(), (Phase::Zuschneiden, true, ZUSCHNITT));

    // Oben rechts und in der Ordnerliste steht, wie weit es ist
    t.steht_da("von 3");
    t.taste(Key::ArrowRight);
    t.ruhen();
    assert_eq!(t.hier(), (Phase::Zuschneiden, true, ZUSCHNITT));
    let baum = t.vorgelesen.as_ref().unwrap();
    let name = "1 von 3 zugeschnitten, ansehen";
    assert!(baum.nodes.iter().any(|(_, k)| k.label() == Some(name)));
    let teile = t.teile();
    let liste = teile.iter().find(|m| m.teil == "pop:ordner").unwrap();
    t.klick_auf(liste.lage.center());
    let zeilen = t.texte();
    let zeilen = zeilen.iter().filter(|t| t.ends_with(" zugeschnitten"));
    assert!(zeilen.count() >= 1, "{:?}", t.texte());
    t.taste(Key::Escape);
    t.ruhen();

    // Esc beendet, danach fehlen noch zwei
    t.taste(Key::Escape);
    t.ruhen();
    assert_eq!(t.hier(), (Phase::Aussuchen, false, None));
    t.steht_da("Aussuchen geschafft");
    t.steht_da("Jetzt 2 Bilder zuschneiden");
    t.tab("Jetzt 2 Bilder zuschneiden");
    assert_eq!(t.hier(), (Phase::Zuschneiden, true, ZUSCHNITT));

    // Nein nimmt heraus, Rückgängig holt zurück
    t.taste(Key::ArrowLeft);
    assert_eq!(t.behaltene().len(), 2);
    t.taste(Key::Backspace);
    assert_eq!(t.behaltene().len(), 3);
    assert_eq!(t.hier(), (Phase::Zuschneiden, true, ZUSCHNITT));
    t.taste(Key::ArrowLeft);
    t.taste(Key::ArrowRight);
    t.ruhen();
    t.steht_da("Alles zugeschnitten");
    t.steht_da("2 Ja, 12 Nein. Deine Originale sind unverändert.");
    assert!(t.ort("phase2").is_none());
    t.klick("go:ansehen");
    assert_eq!(t.p.z.ansicht, Ansicht::Ansehen);
}

#[test]
fn ein_einzelnes_bild_heisst_auch_so() {
    let mut t = Test::nacheinander();
    let fotos = t.behaltene();
    for foto in &fotos[1..] {
        t.tun(Befehl::BildEntfernen(foto.clone()));
    }
    t.hinweise(vec![vec![Grund::KeinDatum]]);
    t.steht_da("Jetzt 1 Bild zuschneiden");
    assert!(
        t.ort("kontrolle").is_none(),
        "kommt erst nach dem Zuschneiden"
    );
    t.klick("phase2");
    t.taste(Key::ArrowRight);
    t.ruhen();
    t.steht_da("1 Bild kurz ansehen");
}

#[test]
fn startseite_zeigt_den_zweiten_durchgang() {
    let mut t = Test::nacheinander();
    t.klick("phase2");
    t.taste(Key::ArrowRight);
    t.tun(Befehl::Startseite);
    t.ruhen();
    t.steht_da("1 von 3 zugeschnitten");
}

#[test]
fn kontrolle_sammelt_bilder_mit_hinweis_und_nennt_den_grund() {
    for tastatur in [false, true] {
        let mut t = Test::neu("aussuchen-fertig");
        t.taste(Key::Backspace);
        t.taste(Key::ArrowRight);
        t.ruhen();
        assert_eq!(t.behaltene().len(), 3);
        t.hinweise(vec![
            vec![Grund::GesichtAngeschnitten, Grund::ZuKlein],
            vec![],
            vec![Grund::TextZuLang],
        ]);
        let ohne = t.behaltene()[1].clone();
        let mut nur = t.p.z.ansehen.mit_hinweis.clone();
        nur.remove(&ohne);
        t.tun(Befehl::Gemeldet(Meldung::BilderMitHinweis(nur)));
        t.ruhen();
        t.steht_da("2 Bilder kurz ansehen");
        if tastatur {
            t.tab("2 Bilder kurz ansehen");
        } else {
            t.klick("kontrolle");
        }
        assert_eq!(t.p.z.ansicht, Ansicht::Ansehen);
        assert_eq!(t.p.z.ansehen.filter, Filter::MitHinweis);
        t.steht_da("2 Bilder mit Hinweis");
        t.steht_da("Gesicht angeschnitten, Zu klein");
        t.steht_da("Text zu lang");
        // Der Grund liegt im Bild und wird vorgelesen
        for nr in 0..2 {
            let bild = t.ort(&format!("gross:{nr}")).unwrap();
            let grund = t.ort(&format!("hinweis:{nr}")).unwrap();
            assert!(bild.contains_rect(grund), "{bild} {grund}");
        }
        assert!(t.ort("gross:2").is_none());
        let baum = t.vorgelesen.as_ref().unwrap();
        let namen: Vec<_> = baum.nodes.iter().filter_map(|(_, k)| k.label()).collect();
        let gelesen = |ende: &str| namen.iter().any(|n| n.ends_with(ende));
        assert!(gelesen("groß ansehen, Hinweis: Text zu lang"), "{namen:?}");

        // Sind die Hinweise weg, sagt die Seite das. „Alle“ zeigt wieder alles, ohne Gründe
        t.hinweise(vec![]);
        t.steht_da("Alles in Ordnung");
        t.klick("filter:Alle");
        t.hinweise(vec![vec![Grund::Unscharf]]);
        assert!(t.ort("gross:2").is_some() && t.ort("hinweis:0").is_none());
    }
}

#[test]
fn naechster_ordner_geht_von_hier_aus_weiter() {
    for tastatur in [false, true] {
        let mut t = Test::neu("aussuchen");
        let a = t.p.auswahl();
        let letzter = a.ordner.last().unwrap().clone();
        let fotos = t.p.z.bestand[&letzter.pfad].clone();
        for ordner in a.ordner.clone() {
            // Er war noch nie dabei
            if ordner.pfad == letzter.pfad {
                t.tun(Befehl::OrdnerUmschalten(ordner.pfad));
            }
        }
        while t.p.z.aktuell().is_some() {
            t.taste(Key::ArrowLeft);
        }
        t.ruhen();
        let offen = fotos.len();
        let text = format!("Weiter mit „{}“, {offen} offen", letzter.name());
        t.steht_da(&text);
        if tastatur {
            t.tab(&text);
        } else {
            t.klick("naechster");
        }
        let hier = t.p.z.aktuell().unwrap();
        assert!(fotos.iter().any(|f| f.id == *hier));
        assert_eq!(t.p.z.zahlen(t.p.auswahl()).offen, offen);
    }
}

/// Alles, was auf der Schlussseite stehen kann, passt auch ins kleinste Fenster.
#[test]
fn im_kleinsten_fenster_ist_alles_zu_lesen_und_hat_einen_namen() {
    let mut t = Test::neu("aussuchen");
    t.fenster = KLEIN;
    let letzter = t.p.auswahl().ordner.last().unwrap().pfad.clone();
    t.tun(Befehl::OrdnerUmschalten(letzter));
    t.tun(Befehl::AblaufSetzen(Ablauf::Nacheinander));
    while t.p.z.aktuell().is_some() {
        t.taste(Key::ArrowRight);
    }
    t.p.z.auswahlen[0].dauer_ms = 4_000_000;
    t.ruhen();
    pruefen(&t, "Aussuchen geschafft");
    t.steht_da("Geschafft in einer Stunde und 7 Minuten.");

    t.klick("phase2");
    while t.p.z.aktuell().is_some() {
        t.taste(Key::ArrowRight);
    }
    let alle = [
        Grund::GesichtAngeschnitten,
        Grund::Unscharf,
        Grund::ZuKlein,
        Grund::TextZuLang,
        Grund::KeinDatum,
    ];
    let anzahl = t.behaltene().len();
    t.hinweise(vec![alle.to_vec(); anzahl]);
    pruefen(&t, "Alles zugeschnitten");
    let (oben, unten) = (t.ort("kontrolle").unwrap(), t.ort("bar unten").unwrap());
    assert!(oben.bottom() < unten.top(), "{oben} {unten}");
    assert!(t.ort("naechster").is_some());

    t.klick("kontrolle");
    let bilder = t.teile();
    let bilder = bilder.iter().filter(|m| m.teil.starts_with("gross:"));
    for bild in bilder {
        let hinweis = bild.teil.replace("gross", "hinweis");
        let lage = t.ort(&hinweis).unwrap();
        assert!(bild.lage.contains_rect(lage), "{bild:?} {lage}");
    }
}

fn pruefen(t: &Test, titel: &str) {
    t.steht_da(titel);
    for m in t.teile() {
        assert!(KLEIN.contains_rect(m.lage), "{titel}: {m:?}");
        let Some(text) = &m.text else { continue };
        assert!(!text.text.contains('…'), "{titel}: {m:?}");
        let art = schrift(text.groesse, text.schnitt);
        let ganz = t.p.ctx.fonts_mut(|f| {
            let zeile = f.layout_no_wrap(text.text.clone(), art, Color32::BLACK);
            zeile.size().x
        });
        assert!(m.lage.width() > ganz * 0.94 - 1.0, "{titel}: {m:?} {ganz}");
    }
    let baum = t.vorgelesen.as_ref().unwrap();
    for (_, k) in &baum.nodes {
        if k.role() == accesskit::Role::Button {
            assert!(k.label().is_some_and(|l| !l.is_empty()), "{k:?}");
        }
    }
    let ueberschrift =
        |k: &accesskit::Node| k.role() == accesskit::Role::Heading && k.label() == Some(titel);
    assert!(baum.nodes.iter().any(|(_, k)| ueberschrift(k)));
}

/// Ein Bild ohne Gründe kommt in der Meldung nicht vor, sonst zählte es mit.
#[test]
fn ohne_hinweise_gibt_es_keine_kontrolle() {
    let mut t = Test::neu("aussuchen-fertig");
    t.tun(Befehl::Gemeldet(Meldung::BilderMitHinweis(BTreeMap::new())));
    t.ruhen();
    assert!(t.ort("kontrolle").is_none());
}
