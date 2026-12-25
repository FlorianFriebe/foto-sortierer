//! Das ganze Fenster samt `kern`, mit echter Zeit und ohne Grafik.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen
#![allow(dead_code, reason = "nicht jede Prüfung braucht alles")]

#[path = "../referenz/beispiel.rs"]
pub mod beispiel;
pub mod uebersicht;

use std::time::Instant;

use egui::{
    Color32, ColorImage, Context, CursorIcon, Event, Key, Modifiers, PointerButton, Pos2, RawInput,
    Rect, pos2,
};
use kern::{
    anwenden,
    auswahl::{Auswahl, Entscheidung, FotoId},
    befehl::Befehl,
    zustand::{Zeit, Zustand},
};
use oberflaeche::{
    bilder::{Bilder, Fassung},
    kennung::{aufgezeichnet, aufzeichnen},
    rahmen::Fenster,
};

pub const GROESSE: Rect = Rect {
    min: Pos2::ZERO,
    max: Pos2 {
        x: 1280.0,
        y: 768.0,
    },
};
/// Auf dem Foto
pub const MITTE: Pos2 = pos2(640.0, 330.0);

pub struct Programm {
    pub ctx: Context,
    pub fenster: Fenster,
    pub z: Zustand,
    pub bilder: Bilder,
    pub ms: f64,
    /// Mauszeiger im letzten Bild
    pub zeiger: CursorIcon,
}

impl Programm {
    pub fn neu(zustand: &str) -> Self {
        let ctx = Context::default();
        oberflaeche::einrichten(&ctx, Default::default());
        aufzeichnen(&ctx);
        let mut p = Self {
            bilder: beispiel::bilder(&ctx),
            fenster: Fenster::neu(true),
            z: beispiel::ausgang(zustand).unwrap().zustand,
            ctx,
            ms: 0.0,
            zeiger: CursorIcon::Default,
        };
        p.bild(0.0, vec![Event::PointerMoved(MITTE)]);
        p.bild(16.0, vec![]);
        p
    }

    /// Mehr Fotos, als das Beispiel hat, damit lange genug entschieden werden kann.
    pub fn mit_vielen() -> Self {
        let mut p = Self::neu("aussuchen");
        for fotos in p.z.bestand.values_mut() {
            let mehr: Vec<_> = (0..12)
                .map(|i| {
                    let mut foto = fotos[0].clone();
                    foto.name = format!("{} {i}", foto.name);
                    foto.id = FotoId::neu(&format!("{}-{i}", foto.pfad.display()), i, 0);
                    let bild = ColorImage::filled([36, 24], Color32::GRAY);
                    p.bilder.setzen(&p.ctx, &foto.id, Fassung::Klein, bild);
                    foto
                })
                .collect();
            fotos.extend(mehr);
        }
        p
    }

    /// Ein Bild, so viele Millisekunden nach dem vorigen. Gibt zurück, wie lange es dauerte.
    pub fn bild(&mut self, nach: f64, events: Vec<Event>) -> f64 {
        self.ms += nach;
        let eingabe = RawInput {
            screen_rect: Some(GROESSE),
            time: Some(self.ms / 1000.0),
            events,
            ..Default::default()
        };
        let (fenster, z, bilder) = (&mut self.fenster, &self.z, &self.bilder);
        let mut befehle = Vec::new();
        let beginn = Instant::now();
        let mut aus = self.ctx.run_ui(eingabe, |ui| {
            befehle.extend(fenster.zeichnen(ui, z, bilder));
        });
        let netz = self.ctx.tessellate(aus.shapes, aus.pixels_per_point);
        let dauer = beginn.elapsed().as_secs_f64() * 1000.0;
        assert!(!netz.is_empty());
        aus.textures_delta.clear();
        self.zeiger = aus.platform_output.cursor_icon;
        for befehl in befehle {
            self.tun(befehl);
        }
        dauer
    }

    pub fn tun(&mut self, befehl: Befehl) {
        let zeit = Zeit {
            ms: self.ms as u64,
            ..self.z.jetzt
        };
        drop(anwenden(&mut self.z, befehl, zeit));
    }

    pub fn auswahl(&self) -> &Auswahl {
        self.z.aktiv().unwrap()
    }

    pub fn aktuell(&self) -> FotoId {
        self.z.aktuell().unwrap().clone()
    }

    /// Was im Verlauf steht, älteste zuerst.
    pub fn entschieden(&self) -> Vec<Entscheidung> {
        use kern::verlauf::Schritt;
        let auswahl = self.auswahl();
        auswahl
            .verlauf
            .iter()
            .filter_map(|s| match s {
                Schritt::Entschieden { vorher, .. } => auswahl.entscheidung(&vorher.foto),
                _ => None,
            })
            .collect()
    }

    pub fn lage(&self, teil: &str) -> Option<Rect> {
        let teile = aufgezeichnet(&self.ctx);
        teile.iter().find(|m| m.teil == teil).map(|m| m.lage)
    }

    /// Wartet, bis sich nichts mehr bewegt.
    pub fn ruhen(&mut self) {
        for _ in 0..120 {
            self.bild(16.0, vec![]);
        }
    }
}

pub fn taste(key: Key, modifiers: Modifiers) -> Vec<Event> {
    [true, false]
        .map(|pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        })
        .into()
}

pub fn knopf(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}
