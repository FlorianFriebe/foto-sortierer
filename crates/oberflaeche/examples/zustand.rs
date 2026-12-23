//! Öffnet einen der 39 Zustände aus `docs/design/zustaende` als echtes Fenster zum Ausprobieren.
//!
//! `cargo run -p oberflaeche --example zustand -- zuschnitt-quer`, dazu `dunkel` oder `klein`.
//! Ohne Namen stehen alle Zustände in der Ausgabe. Gelesen werden nur die Beispielfotos.

#[path = "../tests/referenz/beispiel.rs"]
mod beispiel;

use std::collections::VecDeque;
use std::time::Instant;

use beispiel::Handgriff;
use eframe::egui::{self, Context, Event, PointerButton, Pos2, Vec2, ViewportBuilder, pos2, vec2};
use kern::{
    anwenden,
    befehl::Auftrag,
    einstellungen::Thema,
    zustand::{Zeit, Zustand},
};
use oberflaeche::{
    bilder::Bilder,
    kennung::{aufgezeichnet, aufzeichnen},
    rahmen::Fenster,
};

/// So viele Bilder darf es dauern, bis ein Teil für einen Handgriff erscheint.
const GEDULD: u32 = 60;

struct Programm {
    fenster: Fenster,
    zustand: Zustand,
    bilder: Bilder,
    beginn: Instant,
    danach: VecDeque<Handgriff>,
    /// Mausereignisse, eines je Bild
    maus: VecDeque<Event>,
    gewartet: u32,
}

impl Programm {
    /// Bereitet den nächsten Handgriff vor, sobald sein Bauteil zu sehen ist.
    fn vorbereiten(&mut self, ctx: &Context) {
        let Some(handgriff) = self.danach.front().filter(|_| self.maus.is_empty()) else {
            return;
        };
        ctx.request_repaint();
        let (Handgriff::Klick(teil) | Handgriff::Zeigen(teil) | Handgriff::Ziehen(teil, _)) =
            handgriff;
        let Some(lage) = aufgezeichnet(ctx)
            .into_iter()
            .find(|m| m.teil == *teil)
            .map(|m| m.lage.center())
        else {
            self.gewartet += 1;
            if self.gewartet > GEDULD {
                println!("„{teil}“ ist noch nicht gebaut, weiter geht es von Hand.");
                self.danach.clear();
            }
            return;
        };
        let knopf = |pos: Pos2, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        self.maus.push_back(Event::PointerMoved(lage));
        match handgriff {
            Handgriff::Zeigen(_) => {}
            Handgriff::Klick(_) => self.maus.extend([knopf(lage, true), knopf(lage, false)]),
            Handgriff::Ziehen(_, weg) => {
                let ziel = lage + Vec2::from(*weg);
                self.maus
                    .extend([knopf(lage, true), Event::PointerMoved(ziel)]);
            }
        }
        self.danach.pop_front();
        self.gewartet = 0;
    }
}

impl eframe::App for Programm {
    fn raw_input_hook(&mut self, ctx: &Context, eingabe: &mut egui::RawInput) {
        if let Some(ereignis) = self.maus.pop_front() {
            eingabe.events.push(ereignis);
            ctx.request_repaint();
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let mut hinweise = Vec::new();
        for befehl in self.fenster.zeichnen(ui, &self.zustand, &self.bilder) {
            let zeit = Zeit {
                ms: self.beginn.elapsed().as_millis() as u64,
                ..self.zustand.jetzt
            };
            for auftrag in anwenden(&mut self.zustand, befehl, zeit) {
                match auftrag {
                    Auftrag::Hinweis(hinweis) => hinweise.push(hinweis),
                    auftrag => println!("{auftrag:?}"),
                }
            }
        }
        self.fenster.melden(hinweise);
        self.vorbereiten(&ctx);
    }
}

fn main() -> eframe::Result {
    let worte: Vec<String> = std::env::args().skip(1).collect();
    let gewaehlt = worte
        .iter()
        .find_map(|name| Some((name, beispiel::ausgang(name)?)));
    let Some((name, ausgang)) = gewaehlt else {
        println!("Welcher Zustand? Zum Beispiel: -- zuschnitt-quer dunkel\n");
        for name in beispiel::namen() {
            println!("  {name}");
        }
        return Ok(());
    };
    let wort = |gesucht: &str| worte.iter().any(|w| w == gesucht);
    let mut zustand = ausgang.zustand;
    zustand.einstellungen.aussehen.thema = if wort("dunkel") {
        Thema::Dunkel
    } else {
        Thema::Hell
    };
    // Die Bilder der Vorlage zählen die Titelleiste mit
    let groesse = match wort("klein") {
        true => vec2(980.0, 588.0),
        false => vec2(1280.0, 768.0),
    };
    let optionen = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size(groesse)
            .with_position(pos2(40.0, 40.0)),
        ..Default::default()
    };
    eframe::run_native(
        name,
        optionen,
        Box::new(|start| {
            let ctx = &start.egui_ctx;
            oberflaeche::einrichten(ctx, Default::default());
            aufzeichnen(ctx);
            Ok(Box::new(Programm {
                fenster: Fenster::neu(true),
                zustand,
                bilder: beispiel::bilder(ctx),
                beginn: Instant::now(),
                danach: ausgang.danach.into(),
                maus: VecDeque::new(),
                gewartet: 0,
            }))
        }),
    )
}
