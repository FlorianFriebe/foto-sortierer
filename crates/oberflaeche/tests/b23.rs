//! Karte mit den Reitern „Ablage“ und „Qualität“, mit echten Tasten und Klicks.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod programm;

use egui::{Event, Key, Modifiers, Pos2, Rect};
use kern::{
    auswahl::{Baustein, Sammeln, Trenner},
    befehl::{Befehl, Hinweis},
    einstellungen::Uebergaenge,
    zustand::Ansicht,
};
use oberflaeche::{kennung::aufgezeichnet, schliessen::Anlass};
use programm::{MITTE, Programm, knopf, taste};

use Baustein::{Datum, EigenerName, Nummer, Ordner, Originalname, Ort, Uhrzeit};

/// Die Karte ohne Übergänge, der Reiter ist offen.
fn karte(reiter: &str) -> Programm {
    let mut p = Programm::neu("ordner-auswahl");
    p.z.einstellungen.aussehen.uebergaenge = Uebergaenge::Aus;
    warten(&mut p);
    klick(&mut p, reiter);
    p
}

fn warten(p: &mut Programm) {
    for _ in 0..4 {
        p.bild(16.0, vec![]);
    }
}

/// Der Teil der Karte, in dem ihr Inhalt zu sehen ist.
fn platz(p: &Programm) -> Rect {
    let karte = p.lage("karteR").unwrap();
    Rect::from_min_max(
        p.lage("tabs2").unwrap().left_bottom(),
        karte.max - egui::vec2(4.0, 16.0),
    )
}

/// Wo ein Bauteil gerade ist. Knöpfe ohne eigene Kennung heißen wie ihr Text.
fn lage(p: &Programm, teil: &str) -> Option<Rect> {
    let antwort = p.ctx.read_response(feld(teil)).map(|a| a.rect);
    antwort.or_else(|| p.lage(teil)).or_else(|| {
        let teile = aufgezeichnet(&p.ctx);
        let mit_text =
            |m: &&oberflaeche::kennung::Merkmal| m.text.as_ref().is_some_and(|t| t.text == teil);
        teile.iter().find(mit_text).map(|m| m.lage)
    })
}

/// Was nicht mitrollt
fn fest(teil: &str) -> bool {
    teil.starts_with("gtab:") || ["los", "Noch einmal"].contains(&teil)
}

/// Wo das Teil ist. Liegt es weiter unten oder oben in der Karte, rollt sie dorthin.
#[track_caller]
fn finden(p: &mut Programm, teil: &str) -> Pos2 {
    let da = |p: &Programm| lage(p, teil).map(|l| l.center());
    if let Some(ort) = da(p).filter(|ort| fest(teil) || platz(p).shrink(6.0).contains(*ort)) {
        return ort;
    }
    for weit in [2000.0].into_iter().chain([-60.0; 30]) {
        let mitte = platz(p).center();
        let rad = Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, weit),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        };
        p.bild(16.0, vec![Event::PointerMoved(mitte), rad]);
        for _ in 0..30 {
            p.bild(16.0, vec![]);
        }
        if let Some(ort) = da(p).filter(|ort| platz(p).shrink(6.0).contains(*ort)) {
            return ort;
        }
    }
    panic!("{teil} fehlt");
}

#[track_caller]
fn klick(p: &mut Programm, teil: &str) {
    let ort = finden(p, teil);
    p.bild(16.0, vec![Event::PointerMoved(ort)]);
    p.bild(16.0, vec![knopf(ort, true)]);
    p.bild(16.0, vec![knopf(ort, false)]);
    warten(p);
}

fn druecken(p: &mut Programm, key: Key) {
    p.bild(16.0, taste(key, Modifiers::NONE));
    warten(p);
}

fn feld(teil: &str) -> egui::Id {
    egui::Id::unique(("teil", teil))
}

fn gewaehlt(p: &Programm, teil: &str) -> bool {
    p.ctx.memory(|m| m.has_focus(feld(teil)))
}

/// Ersetzt, was im Feld steht. Die Karte muss es gerade zeigen.
fn tippen(p: &mut Programm, teil: &str, text: &str) {
    p.ctx.memory_mut(|m| m.request_focus(feld(teil)));
    warten(p);
    p.bild(16.0, taste(Key::A, Modifiers::COMMAND));
    p.bild(16.0, vec![Event::Text(text.into())]);
    warten(p);
}

fn sichtbar(p: &Programm, text: &str) -> bool {
    let teile = aufgezeichnet(&p.ctx);
    teile
        .iter()
        .any(|m| m.text.as_ref().is_some_and(|t| t.text.contains(text)))
}

fn teile(p: &Programm) -> &[Baustein] {
    &p.auswahl().ablage.name.teile
}

/// Die Bausteine, wie sie gerade zu sehen sind, von links nach rechts.
fn gezeigt(p: &Programm) -> Vec<String> {
    let teile = aufgezeichnet(&p.ctx);
    let mut steine: Vec<_> = teile.iter().filter(|m| m.teil == "teil").collect();
    steine.sort_by(|a, b| {
        // Der gezogene ist etwas größer, seine Mitte liegt trotzdem in der Reihe.
        let (a, b) = (a.lage.center(), b.lage.center());
        let reihe = |y: f32| (y / 4.0).round();
        reihe(a.y).total_cmp(&reihe(b.y)).then(a.x.total_cmp(&b.x))
    });
    let texte = steine.iter().map(|m| m.text.clone().unwrap().text);
    texte.collect()
}

#[test]
fn bausteine_einfuegen_entfernen_und_mit_pfeilen_ordnen() {
    let mut p = karte("gtab:ablage");
    assert_eq!(teile(&p), [Datum, Originalname]);
    klick(&mut p, "nrein:ordner");
    assert_eq!(teile(&p), [Datum, Originalname, Ordner]);
    // Der neue ist ausgewählt, die Pfeile schieben ihn gleich weiter.
    assert!(gewaehlt(&p, "teil:ordner"));
    druecken(&mut p, Key::ArrowLeft);
    druecken(&mut p, Key::ArrowLeft);
    assert_eq!(teile(&p), [Ordner, Datum, Originalname]);
    druecken(&mut p, Key::ArrowLeft);
    druecken(&mut p, Key::ArrowRight);
    assert_eq!(teile(&p), [Datum, Ordner, Originalname]);
    assert_eq!(gezeigt(&p), ["Datum", "Ordner", "Originalname"]);

    klick(&mut p, "nraus:datum");
    assert_eq!(teile(&p), [Ordner, Originalname]);
    assert!(gewaehlt(&p, "teil:ordner"), "der nächste ist ausgewählt");
    klick(&mut p, "nraus:ordner");
    klick(&mut p, "nraus:original");
    assert!(teile(&p).is_empty());
    assert!(sichtbar(&p, "Füg unten einen Baustein ein."));
    // Auch ohne Baustein bekommt jedes Bild einen Namen.
    assert!(
        !kern::vorschau::vorschau(&p.z, p.auswahl())
            .beispiel
            .starts_with('.')
    );
    klick(&mut p, "nrein:zeit");
    assert_eq!(teile(&p), [Uhrzeit]);
}

#[test]
fn ziehen_ordnet_um_und_gilt_erst_beim_loslassen() {
    let mut p = karte("gtab:ablage");
    let (von, nach) = (
        finden(&mut p, "teil:datum"),
        finden(&mut p, "teil:original"),
    );
    p.bild(16.0, vec![Event::PointerMoved(von)]);
    p.bild(16.0, vec![knopf(von, true)]);
    for schritt in 1..=10 {
        let ort = von.lerp(nach + egui::vec2(50.0, 0.0), schritt as f32 / 10.0);
        p.bild(16.0, vec![Event::PointerMoved(ort)]);
    }
    assert_eq!(gezeigt(&p), ["Originalname", "Datum"]);
    assert_eq!(teile(&p), [Datum, Originalname], "noch gilt die alte");
    p.bild(16.0, vec![knopf(nach + egui::vec2(50.0, 0.0), false)]);
    warten(&mut p);
    assert_eq!(teile(&p), [Originalname, Datum]);

    // Ein Klick ohne Ziehen ändert nichts.
    klick(&mut p, "teil:datum");
    assert_eq!(teile(&p), [Originalname, Datum]);
}

#[test]
fn vorlage_eigener_name_nummer_und_trennzeichen() {
    let mut p = karte("gtab:ablage");
    klick(&mut p, "nrein:name");
    klick(&mut p, "nrein:nr");
    klick(&mut p, "nraus:datum");
    klick(&mut p, "nraus:original");
    assert_eq!(teile(&p), [EigenerName, Nummer]);
    tippen(&mut p, "ntext", "Sommer: 2025");
    tippen(&mut p, "nstart", "7");
    let name = &p.auswahl().ablage.name;
    assert_eq!((name.text.as_str(), name.start), ("Sommer: 2025", 7));
    klick(&mut p, "nst:01");
    klick(&mut p, "ntr:Leerzeichen");
    let name = &p.auswahl().ablage.name;
    assert_eq!((name.stellen, name.trenner), (2, Trenner::Leerzeichen));
    let beispiel = kern::vorschau::vorschau(&p.z, p.auswahl()).beispiel;
    assert!(
        beispiel.ends_with(".jpg") && !beispiel.contains(':'),
        "{beispiel}"
    );
    finden(&mut p, "nraus:nr");
    assert!(sichtbar(&p, &beispiel));

    // Eine Vorlage ersetzt die Bausteine, der eigene Name bleibt für später.
    let vorher = teile(&p).to_vec();
    klick(&mut p, "nvor");
    druecken(&mut p, Key::Home);
    druecken(&mut p, Key::Enter);
    assert_ne!(teile(&p), vorher);
    assert_eq!(p.auswahl().ablage.name.text, "Sommer: 2025");
}

#[test]
fn getrennte_ordner_nur_wenn_beides_gesammelt_wird() {
    let mut p = karte("gtab:ablage");
    klick(&mut p, "steil:Alles zusammen");
    assert!(!p.auswahl().ablage.getrennt);
    klick(&mut p, "steil:Getrennte Ordner");
    assert!(p.auswahl().ablage.getrennt);
    p.tun(Befehl::SammelnSetzen(Sammeln::Quer));
    warten(&mut p);
    assert!(p.lage("steil:Getrennte Ordner").is_none());
}

#[test]
fn qualitaet_und_grenze_aendern_die_schaetzung() {
    let mut p = karte("gtab:quali");
    assert!(sichtbar(&p, "Kein sichtbarer Unterschied zum Original"));
    assert!(!sichtbar(&p, "Höchstens je Bild"));
    p.ctx.memory_mut(|m| m.request_focus(feld("quali")));
    warten(&mut p);
    for _ in 0..20 {
        p.bild(16.0, taste(Key::ArrowLeft, Modifiers::NONE));
    }
    warten(&mut p);
    let qualitaet = p.auswahl().ablage.qualitaet;
    assert!(qualitaet < 92, "{qualitaet}");
    assert!(!sichtbar(&p, "Kein sichtbarer Unterschied zum Original"));
    assert!(sichtbar(&p, "etwa"));

    klick(&mut p, "sgrenz");
    assert!(p.auswahl().ablage.hoechstgroesse_an);
    assert!(sichtbar(&p, "Höchstens je Bild"));
}

/// Niemand sucht aus, ohne zu merken, dass die Bilder nirgends hinkommen.
#[test]
fn ohne_zielordner_fuehrt_starten_zum_zielordner() {
    let mut p = karte("gtab:quali");
    p.tun(Befehl::ZielordnerSetzen(String::new()));
    warten(&mut p);
    assert!(sichtbar(&p, "Wähl noch einen Zielordner"));
    for mit_taste in [false, true] {
        klick(&mut p, "gtab:quali");
        assert!(p.lage("pfadz").is_none());
        if mit_taste {
            p.ctx.memory_mut(|m| m.request_focus(feld("los")));
            warten(&mut p);
            p.bild(16.0, taste(Key::Enter, Modifiers::NONE));
        } else {
            let ort = finden(&mut p, "los");
            p.bild(16.0, vec![Event::PointerMoved(ort)]);
            p.bild(16.0, vec![knopf(ort, true)]);
            p.bild(16.0, vec![knopf(ort, false)]);
        }
        // Was `app` mit dem Hinweis macht
        p.fenster.melden(vec![Hinweis::ZielordnerFehlt]);
        warten(&mut p);
        assert_eq!(p.z.ansicht, Ansicht::Ordner);
        assert!(p.lage("pfadz").is_some(), "der Reiter Ablage ist offen");
        assert!(gewaehlt(&p, "zort"));
        assert!(sichtbar(
            &p,
            "Wähl zuerst, wohin die fertigen Bilder sollen."
        ));
    }
}

#[test]
fn quelle_als_ziel_wird_gewarnt() {
    let mut p = karte("gtab:ablage");
    assert!(!sichtbar(&p, "Hier liegen auch Fotos"));
    let quelle = p.auswahl().ordner[0].pfad.clone();
    p.tun(Befehl::ZielordnerSetzen(quelle));
    warten(&mut p);
    assert!(sichtbar(&p, "Hier liegen auch Fotos"));
}

/// Die Meldung bleibt stehen, in jeder Ansicht, bis es behoben ist.
#[test]
fn stoerung_bleibt_stehen_und_noch_einmal_versucht_es_wieder() {
    let grund = "Auf D: ist kein Platz mehr. Mach Platz oder nimm einen anderen Zielordner.";
    let mut p = karte("gtab:quali");
    let id = p.auswahl().id.clone();
    p.z.ziel_gestoert.insert(id.clone(), grund.into());
    for _ in 0..400 {
        p.bild(16.0, vec![]);
    }
    assert!(sichtbar(&p, grund), "auch nach sechs Sekunden");
    // Sie liegt neben der Karte, nicht darauf.
    let meldung = p.lage("toast bar").unwrap();
    assert!(meldung.right() < p.lage("karteR").unwrap().left());

    klick(&mut p, "gtab:ablage");
    assert!(
        p.lage("toast bar").is_none(),
        "hier steht es beim Zielordner"
    );
    assert!(sichtbar(&p, "Auf D:"));
    klick(&mut p, "znoch");
    assert!(p.z.ziel_gestoert.is_empty());
    assert!(!sichtbar(&p, "Auf D:"));

    p.tun(Befehl::Starten);
    p.z.ziel_gestoert.insert(id, grund.into());
    warten(&mut p);
    assert_eq!(p.z.ansicht, Ansicht::Aussuchen);
    assert!(sichtbar(&p, grund));
    klick(&mut p, "Noch einmal");
    assert!(p.z.ziel_gestoert.is_empty() && !sichtbar(&p, grund));
}

/// Lässt sich beim Schließen der Stand nicht sichern, gilt nur diese Nachfrage. Ihr „Noch einmal“
/// sichert den Stand, das der Meldung dahinter holt Bilder nach.
#[test]
fn nachfrage_beim_schliessen_geht_vor_die_meldung() {
    let mut p = karte("gtab:quali");
    let id = p.auswahl().id.clone();
    p.z.ziel_gestoert.insert(id, "Kein Platz mehr.".into());
    warten(&mut p);
    let meldung = p.lage("toast bar").unwrap();
    let dahinter = meldung.right_center() - egui::vec2(30.0, 0.0);
    p.fenster
        .schliessen_nachfragen(Anlass::Stand("Der Datenträger antwortet nicht.".into()));
    warten(&mut p);
    p.bild(16.0, vec![Event::PointerMoved(dahinter)]);
    p.bild(16.0, vec![knopf(dahinter, true)]);
    p.bild(16.0, vec![knopf(dahinter, false)]);
    assert!(!p.z.ziel_gestoert.is_empty(), "dahinter geschieht nichts");
    warten(&mut p);
    // Daneben getippt schließt nur die Nachfrage, die Meldung steht noch und geht wieder.
    assert_eq!(p.fenster.schliessen_antwort(), None);
    klick(&mut p, "Noch einmal");
    assert!(p.z.ziel_gestoert.is_empty());
}

/// Alle Bausteine auf einmal passen in die Karte, auch im kleinsten Fenster.
#[test]
fn im_kleinen_fenster_ist_alles_zu_erreichen_und_nichts_abgeschnitten() {
    struct Klein;
    impl egui::Plugin for Klein {
        fn debug_name(&self) -> &'static str {
            "Kleines Fenster"
        }
        fn input_hook(&mut self, _: &egui::Context, eingabe: &mut egui::RawInput) {
            eingabe.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(980.0, 588.0)));
        }
    }
    let mut p = karte("gtab:ablage");
    p.ctx.add_plugin(Klein);
    let mut ablage = p.auswahl().ablage.clone();
    ablage.name.teile = vec![
        EigenerName,
        Nummer,
        Datum,
        Uhrzeit,
        Originalname,
        Ordner,
        Ort,
    ];
    ablage.ort = format!("D:\\{}", "Sehr langer Ordnername\\".repeat(8));
    p.tun(Befehl::AblageSetzen(ablage));
    warten(&mut p);
    let karte = p.lage("karteR").unwrap();
    assert!(karte.bottom() <= 588.0 - 112.0);
    let wege = [
        "zort",
        "steil:Getrennte Ordner",
        "nvor",
        "teil:name",
        "nraus:ort",
        "ntext",
        "nstart",
        "nst:0001",
        "ntr:Leerzeichen",
    ];
    for teil in wege {
        finden(&mut p, teil);
        for m in aufgezeichnet(&p.ctx) {
            let in_karte = m.lage.left() >= karte.left() && m.lage.top() >= karte.top();
            assert!(
                !in_karte || m.lage.right() <= karte.right() + 0.5,
                "{} ragt hinaus: {:?}",
                m.teil,
                m.lage
            );
        }
    }
    p.bild(16.0, vec![Event::PointerMoved(MITTE)]);
}
