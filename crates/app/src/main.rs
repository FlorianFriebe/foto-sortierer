//! Programmstart: Fenster öffnen und alles zusammensetzen.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::time::{Duration, Instant};

use ablage::orte::Orte;
use ablage::sperre::{Sperre, Start, sperren};
use ablage::stand::{Ablage, Geladen, Takt, Was};
use eframe::egui::{Context, ViewportBuilder, ViewportCommand};
use eframe::{NativeOptions, Renderer};
use kern::anwenden::anwenden;
use kern::befehl::{Auftrag, Befehl, Hinweis};
use kern::einstellungen::Fenstergroesse;
use kern::zustand::{Zeit, Zustand};
use oberflaeche::bilder::Bilder;
use oberflaeche::rahmen::Fenster;

/// Nur für die Prüfung: schreibt nach dem ersten Bild, womit gezeichnet wird, und endet.
const PRUEFEN: &str = "FOTO_SORTIERER_PRUEFEN";

struct Programm {
    zustand: Zustand,
    fenster: Fenster,
    /// gefüllt von den Arbeitern
    bilder: Bilder,
    ablage: Ablage,
    takt: Takt,
    /// Sichern misslang zuletzt. Gemeldet wird es nur einmal.
    gestoert: bool,
    beginn: Instant,
    pruefen: bool,
}

impl Programm {
    fn starten((ablage, geladen): (Ablage, Geladen), ctx: &Context) -> Self {
        let mut fenster = Fenster::neu(system::fenster::animiert());
        fenster.melden(geladen.meldungen.into_iter().map(Hinweis::Fehler).collect());
        oberflaeche::einrichten(ctx, Default::default());
        let beginn = Instant::now();
        Self {
            zustand: Zustand::neu(geladen.einstellungen, geladen.auswahlen, zeit(beginn)),
            fenster,
            bilder: Bilder::default(),
            ablage,
            takt: Takt::default(),
            gestoert: false,
            beginn,
            pruefen: std::env::var_os(PRUEFEN).is_some(),
        }
    }

    fn ausfuehren(&mut self, ctx: &Context, befehl: Befehl) -> Vec<Hinweis> {
        let mut hinweise = Vec::new();
        for auftrag in anwenden(&mut self.zustand, befehl, zeit(self.beginn)) {
            match auftrag {
                Auftrag::Hinweis(hinweis) => hinweise.push(hinweis),
                Auftrag::Vollbild(an) => ctx.send_viewport_cmd(ViewportCommand::Fullscreen(an)),
                Auftrag::EinstellungenSichern => self.takt.geaendert(Was::Einstellungen),
                Auftrag::StandSichern(id) => self.takt.geaendert(Was::Auswahl(id)),
                // Alles andere übernehmen die Arbeiter
                _ => {}
            }
        }
        hinweise
    }

    fn sichern(&mut self, faellig: Vec<Was>) -> Vec<Hinweis> {
        let mut fehler = Vec::new();
        for was in faellig {
            let ergebnis = match &was {
                Was::Einstellungen => self
                    .ablage
                    .einstellungen_sichern(&self.zustand.einstellungen),
                Was::Auswahl(id) => match self.zustand.auswahlen.iter().find(|a| a.id == *id) {
                    Some(auswahl) => self.ablage.auswahl_sichern(auswahl),
                    None => Ok(()),
                },
            };
            let Err(grund) = ergebnis else {
                self.gestoert = false;
                continue;
            };
            if !self.gestoert {
                let text = format!("Dein Stand ließ sich nicht sichern: {grund}");
                fehler.push(Hinweis::Fehler(text));
            }
            self.gestoert = true;
            self.takt.geaendert(was);
        }
        fehler
    }
}

/// Größe des Fensters, wenn sie für den nächsten Start zählt.
fn fenstergroesse(ctx: &Context, bisher: Fenstergroesse) -> Fenstergroesse {
    let faktor = ctx.zoom_factor();
    ctx.input(|i| {
        let fenster = i.viewport();
        if fenster.fullscreen == Some(true) || fenster.minimized == Some(true) {
            return bisher;
        }
        let maximiert = fenster.maximized == Some(true);
        match fenster.inner_rect {
            // inner_rect rechnet mit der Schriftgröße, gemerkt wird ohne sie
            Some(lage) if !maximiert && lage.is_positive() => {
                let groesse = lage.size() * faktor;
                Fenstergroesse {
                    breite: groesse.x.round(),
                    hoehe: groesse.y.round(),
                    maximiert,
                }
            }
            _ => Fenstergroesse {
                maximiert,
                ..bisher
            },
        }
    })
}

fn zeit(beginn: Instant) -> Zeit {
    Zeit {
        ms: beginn.elapsed().as_millis() as u64,
        uhr: chrono::Local::now().naive_local(),
    }
}

impl eframe::App for Programm {
    fn ui(&mut self, ui: &mut eframe::egui::Ui, rahmen: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let befehle = self.fenster.zeichnen(ui, &self.zustand, &self.bilder);
        let mut hinweise: Vec<Hinweis> = befehle
            .into_iter()
            .flat_map(|befehl| self.ausfuehren(&ctx, befehl))
            .collect();
        let bisher = self.zustand.einstellungen.fenster;
        let groesse = fenstergroesse(&ctx, bisher);
        if groesse != bisher {
            self.ausfuehren(&ctx, Befehl::FensterMerken(groesse));
        }

        let jetzt = zeit(self.beginn).ms;
        let faellig = self.takt.faellig(jetzt);
        hinweise.extend(self.sichern(faellig));
        self.fenster.melden(hinweise);
        if let Some(wann) = self.takt.wecken() {
            ctx.request_repaint_after(Duration::from_millis(wann.saturating_sub(jetzt).max(100)));
        }

        if self.pruefen {
            let grafik = if rahmen.wgpu_render_state().is_some() {
                "wgpu"
            } else {
                "OpenGL"
            };
            println!("{grafik}");
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        let alles = self.takt.alles(zeit(self.beginn).ms);
        self.sichern(alles);
    }
}

/// Läuft das Programm schon, kommt dessen Fenster nach vorn und dieser Start endet.
fn einmal_starten(orte: &Orte) -> Option<Option<Sperre>> {
    // Das erste Programm hat vielleicht noch kein Fenster.
    for _ in 0..30 {
        match sperren(orte) {
            Ok(Start::Frei(sperre)) => return Some(Some(sperre)),
            Ok(Start::Laeuft(Some(nummer))) if system::fenster::nach_vorn(nummer) => return None,
            Ok(Start::Laeuft(_)) => std::thread::sleep(Duration::from_millis(100)),
            // Lässt sich nichts sperren, ist ein Start ohne Sperre besser als keiner.
            Err(_) => return Some(None),
        }
    }
    None
}

fn oeffnen(orte: &Orte, renderer: Renderer) -> eframe::Result {
    let geladen = Ablage::laden(orte.clone());
    let groesse = geladen.1.einstellungen.fenster;
    let fenster = ViewportBuilder::default()
        .with_title(oberflaeche::NAME)
        .with_inner_size([groesse.breite, groesse.hoehe])
        .with_maximized(groesse.maximiert)
        .with_min_inner_size(Fenstergroesse::KLEINSTE);
    eframe::run_native(
        oberflaeche::NAME,
        NativeOptions {
            viewport: fenster,
            renderer,
            ..Default::default()
        },
        Box::new(move |start| Ok(Box::new(Programm::starten(geladen, &start.egui_ctx)))),
    )
}

fn main() -> eframe::Result {
    system::ohne_laufwerksdialoge();
    let orte = Orte::vorgabe();
    let Some(_sperre) = einmal_starten(&orte) else {
        return Ok(());
    };
    // Ohne passende Grafik für wgpu geht es mit OpenGL (G15)
    oeffnen(&orte, Renderer::Wgpu).or_else(|_| oeffnen(&orte, Renderer::Glow))
}
