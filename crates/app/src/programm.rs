//! Das Fenster und alles dahinter: Es bringt Oberfläche, `kern` und Arbeiter zusammen.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use ablage::orte::Orte;
use ablage::stand::{Ablage, Geladen};
use eframe::egui::{Context, Ui, ViewportCommand};
use kern::befehl::{Auftrag, Befehl, Hinweis};
use kern::einstellungen::Fenstergroesse;
use kern::zustand::{Zeit, Zustand};
use oberflaeche::bilder::Bilder;
use oberflaeche::rahmen::Fenster;

use crate::arbeiter::{Arbeiter, werkstatt::Echt};
use crate::auftraege::{self, Rueckweg, Werkzeug, foto::Anzeige, toene::Horcher};

/// Nur für die Prüfung: schreibt nach dem ersten Bild, womit gezeichnet wird, und endet.
const PRUEFEN: &str = "FOTO_SORTIERER_PRUEFEN";
/// So lange darf beim Schließen noch gesichert werden.
const FRIST: Duration = Duration::from_secs(5);

pub struct Programm {
    zustand: Zustand,
    fenster: Fenster,
    bilder: Bilder,
    anzeige: Anzeige,
    /// fehlt nur, während das Programm endet
    arbeiter: Option<Arbeiter>,
    rueckweg: Rueckweg,
    /// Befehle aus anderen Fäden
    post: Receiver<Befehl>,
    beginn: Instant,
    pruefen: bool,
}

impl Programm {
    pub fn starten(
        orte: &Orte,
        (ablage, geladen): (Ablage, Geladen),
        ctx: &Context,
    ) -> std::io::Result<Self> {
        let mut fenster = Fenster::neu(system::fenster::animiert());
        fenster.melden(geladen.meldungen.into_iter().map(Hinweis::Fehler).collect());
        oberflaeche::einrichten(ctx, Default::default());
        let beginn = Instant::now();
        let (sender, post) = channel();
        let wecken = Arc::new(ctx.clone());
        Ok(Self {
            zustand: Zustand::neu(geladen.einstellungen, geladen.auswahlen, zeit(beginn)),
            fenster,
            bilder: Bilder::default(),
            anzeige: Anzeige::starten(ctx.clone())?,
            arbeiter: Some(Arbeiter::starten(orte, ablage, Echt, move || {
                wecken.request_repaint();
            })?),
            rueckweg: Rueckweg::neu(sender, ctx.clone()),
            post,
            beginn,
            pruefen: std::env::var_os(PRUEFEN).is_some(),
        })
    }

    /// Führt Befehle aus und erledigt, was dabei anfällt.
    fn ausfuehren(&mut self, ctx: &Context, befehle: impl IntoIterator<Item = Befehl>) {
        let Some(arbeiter) = &mut self.arbeiter else {
            return;
        };
        let mut auftraege = Vec::new();
        for befehl in befehle {
            let horcher = Horcher::neu(&self.zustand);
            let neue = arbeiter.befehl(&mut self.zustand, befehl, zeit(self.beginn));
            horcher.spielen(&self.zustand, &neue, &self.rueckweg);
            auftraege.extend(neue);
        }
        self.erledigen(ctx, auftraege);
    }

    fn erledigen(&mut self, ctx: &Context, auftraege: Vec<Auftrag>) {
        let Some(arbeiter) = &mut self.arbeiter else {
            return;
        };
        let mut hinweise = Vec::new();
        let mut werkzeug = Werkzeug {
            ctx,
            z: &self.zustand,
            arbeiter,
            bilder: &mut self.bilder,
            rueckweg: &self.rueckweg,
            hinweise: &mut hinweise,
        };
        for auftrag in auftraege {
            auftraege::ausfuehren(auftrag, &mut werkzeug);
        }
        for hinweis in &hinweise {
            if let Hinweis::Fehler(text) = hinweis {
                tracing::warn!("{text}");
            }
        }
        self.fenster.melden(hinweise);
    }

    /// Holt ab, was Arbeiter und Dialoge seit dem letzten Bild geschafft haben.
    fn abholen(&mut self, ctx: &Context) {
        let Some(arbeiter) = &mut self.arbeiter else {
            return;
        };
        let auftraege = arbeiter.verarbeiten(&mut self.zustand, zeit(self.beginn));
        self.erledigen(ctx, auftraege);
        let post: Vec<_> = self.post.try_iter().collect();
        self.ausfuehren(ctx, post);
        if let Some(arbeiter) = &self.arbeiter {
            self.anzeige
                .vorbereiten(ctx, &self.zustand, arbeiter, &mut self.bilder);
        }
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
    fn ui(&mut self, ui: &mut Ui, rahmen: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.abholen(&ctx);
        let befehle = self.fenster.zeichnen(ui, &self.zustand, &self.bilder);
        self.ausfuehren(&ctx, befehle);
        let bisher = self.zustand.einstellungen.fenster;
        let groesse = fenstergroesse(&ctx, bisher);
        if groesse != bisher {
            self.ausfuehren(&ctx, [Befehl::FensterMerken(groesse)]);
        }
        if let Some(arbeiter) = &mut self.arbeiter {
            self.anzeige
                .nachliefern(&ctx, &self.zustand, arbeiter, &mut self.bilder);
            if let Some(wann) = arbeiter.wecken_um() {
                let warten = wann.saturating_sub(zeit(self.beginn).ms).max(100);
                ctx.request_repaint_after(Duration::from_millis(warten));
            }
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
        if let Some(arbeiter) = self.arbeiter.take() {
            let beginn = self.beginn;
            arbeiter.beenden(&mut self.zustand, || zeit(beginn), FRIST);
        }
    }
}
