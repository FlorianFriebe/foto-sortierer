//! Touchpad-Probe: fünf Schritte, zeichnet die rohen Eingaben in eine Textdatei auf.
//!
//! Die Aufzeichnung wird zum Test unter `tests/gesten`. Fotos kommen darin nicht vor.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::cell::RefCell;
use std::fmt::Write;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use eframe::egui::{self, Align2, Color32, Event, FontId, Rect, Sense, Vec2, pos2, vec2};
use kern::auswahl::Entscheidung;
use kern::einstellungen::{Doppeltippen, Wischweg};
use kern::gesten::{Bereich, Eingabe, Geste, Gesten, Umfeld};
use oberflaeche::eingabe::Leser;
use system::radmeldung::Radmeldung;

/// So oft soll jeder Schritt gemacht werden.
const MAL: u32 = 3;
/// Nach dieser Ruhe gilt ein Zoomen oder Schieben als beendet.
const RUHE_MS: f64 = 700.0;
const GRUEN: Color32 = Color32::from_rgb(0x18, 0x74, 0x4a);

struct Schritt {
    titel: &'static str,
    text: &'static str,
    /// Der Zuschnitt ist von Anfang an offen.
    zuschnitt: bool,
}

const SCHRITTE: [Schritt; 5] = [
    Schritt {
        titel: "Ruhig nach rechts wischen",
        text: "Schieb das Feld mit zwei Fingern auf dem Touchpad langsam nach rechts, bis „Ja“ erscheint. Dreimal, mit kurzer Pause dazwischen.",
        zuschnitt: false,
    },
    Schritt {
        titel: "Mit Schwung nach links wischen",
        text: "Jetzt kurz und schnell mit zwei Fingern nach links, wie beim Blättern. Dreimal, bis „Nein“ erscheint.",
        zuschnitt: false,
    },
    Schritt {
        titel: "Hoch und runter",
        text: "Zieh zwei Finger nach oben und nach unten. Das Muster wird größer und kleiner. Dreimal, mit kurzer Pause dazwischen.",
        zuschnitt: true,
    },
    Schritt {
        titel: "Spreizen",
        text: "Zieh zwei Finger auf dem Touchpad auseinander, so wie du auf dem Handy vergrößerst. Dreimal, mit kurzer Pause dazwischen.",
        zuschnitt: false,
    },
    Schritt {
        titel: "Doppeltippen und halten",
        text: "Tipp zweimal mit einem Finger, lass ihn beim zweiten Mal liegen und zieh das Muster herum. Dreimal, dazwischen loslassen.",
        zuschnitt: false,
    },
];

struct Probe {
    schritt: usize,
    mal: u32,
    protokoll: String,
    fenster: Rc<RefCell<Vec<Radmeldung>>>,
    leser: Leser,
    gesten: Gesten,
    umfeld: Umfeld,
    halten: f32,
    lage: Vec2,
    gegriffen: Vec2,
    gemeldet: String,
    unterwegs: bool,
    gedrueckt: bool,
    zuletzt: f64,
    datei: Option<Result<PathBuf, String>>,
}

impl Probe {
    fn neu(fenster: Rc<RefCell<Vec<Radmeldung>>>) -> Self {
        let mut probe = Self {
            schritt: 0,
            mal: 0,
            protokoll: format!(
                "Touchpad-Probe {}, {}\n",
                env!("CARGO_PKG_VERSION"),
                std::env::consts::OS
            ),
            fenster,
            leser: Leser::default(),
            gesten: Gesten::default(),
            umfeld: Umfeld {
                zuschnitt_offen: false,
                zoom: 1.0,
                ganz: false,
                foto: [0.0; 4],
                ausschnitt: [0.0; 4],
                wischweg: Wischweg::Normal,
                doppeltippen: Doppeltippen::Zuschnitt,
            },
            halten: 0.0,
            lage: Vec2::ZERO,
            gegriffen: Vec2::ZERO,
            gemeldet: String::new(),
            unterwegs: false,
            gedrueckt: false,
            zuletzt: 0.0,
            datei: None,
        };
        probe.beginnen(0, 0.0);
        probe
    }

    fn notieren(&mut self, ms: f64, zeile: std::fmt::Arguments) {
        // in einen String zu schreiben kann nicht scheitern
        let _ = writeln!(self.protokoll, "{ms:.1} {zeile}");
    }

    fn beginnen(&mut self, schritt: usize, ms: f64) {
        self.schritt = schritt;
        self.mal = 0;
        self.gemeldet.clear();
        self.zuruecksetzen();
        self.notieren(ms, format_args!("schritt {}", schritt + 1));
    }

    fn zuruecksetzen(&mut self) {
        self.gesten.verwerfen();
        self.umfeld.zuschnitt_offen = SCHRITTE.get(self.schritt).is_some_and(|s| s.zuschnitt);
        self.umfeld.zoom = 1.0;
        self.halten = 0.0;
        self.lage = Vec2::ZERO;
        self.unterwegs = false;
    }

    fn verarbeiten(&mut self, eingabe: Eingabe, ms: f64) {
        match eingabe {
            Eingabe::Ab { .. } => self.gedrueckt = true,
            Eingabe::Auf { .. } | Eingabe::Abgebrochen { .. } => self.gedrueckt = false,
            _ => {}
        }
        for geste in self.gesten.eingabe(eingabe, ms, &self.umfeld) {
            self.notieren(ms, format_args!("geste {geste:?}"));
            self.ausfuehren(geste, ms);
        }
    }

    fn ausfuehren(&mut self, geste: Geste, ms: f64) {
        self.zuletzt = ms;
        match geste {
            Geste::Halten(weg) => self.halten = weg,
            Geste::Zurueck => self.halten = 0.0,
            Geste::Entscheiden(e) => {
                self.halten = 0.0;
                let ja = e == Entscheidung::Ja;
                self.gemeldet = if ja { "Ja" } else { "Nein" }.into();
                if self.schritt == usize::from(!ja) {
                    self.mal += 1;
                }
            }
            Geste::ZuschnittOeffnen => self.umfeld.zuschnitt_offen = true,
            Geste::ZuschnittSchliessen => {
                self.umfeld.zuschnitt_offen = SCHRITTE[self.schritt.min(4)].zuschnitt;
            }
            Geste::Greifen => self.gegriffen = self.lage,
            Geste::Schieben(um) => {
                self.lage = self.gegriffen + Vec2::from(um);
                self.gemeldet = "Verschoben".into();
                self.unterwegs |= self.schritt == 4;
            }
            Geste::ZoomAuf(zoom) => self.umfeld.zoom = zoom,
            Geste::ZoomMal(faktor) => {
                self.umfeld.zoom = (self.umfeld.zoom * faktor).clamp(1.0, 8.0);
                self.gemeldet = format!("Zoom {:.1}", self.umfeld.zoom);
                self.unterwegs |= self.schritt == 2 || self.schritt == 3;
            }
            Geste::VollansichtUmschalten | Geste::LeisteRollen(_) => {}
        }
    }

    fn eingaben(&mut self, ctx: &egui::Context, feld: Rect) {
        let (ereignisse, ms) = ctx.input(|i| (i.events.clone(), i.time * 1000.0));
        for m in self.fenster.take() {
            let art = if m.waagerecht { "seitlich" } else { "hoch" };
            self.notieren(
                ms,
                format_args!("windows {} {art} {} strg={}", m.zeit, m.wert, m.strg),
            );
        }
        let bereich = |p| {
            if feld.contains(p) {
                Bereich::Foto
            } else {
                Bereich::Sonst
            }
        };
        self.verarbeiten(Eingabe::Zeit, ms);
        for e in &ereignisse {
            // Tasten und Text gehören nicht in die Aufzeichnung.
            if matches!(
                e,
                Event::PointerMoved(_)
                    | Event::PointerButton { .. }
                    | Event::PointerGone
                    | Event::Touch { .. }
                    | Event::MouseWheel { .. }
                    | Event::Zoom(_)
                    | Event::WindowFocused(_)
            ) {
                self.notieren(ms, format_args!("egui {e:?}"));
            }
            if let Some(eingabe) = self.leser.lesen(e, bereich, |_| false) {
                self.verarbeiten(eingabe, ms);
            }
        }
        if self.unterwegs && !self.gedrueckt && ms - self.zuletzt > RUHE_MS {
            self.mal += 1;
            self.zuruecksetzen();
        }
        let mut warten = self.gesten.wecken().map(|wann| wann - ms);
        if self.unterwegs {
            warten = Some(warten.unwrap_or(f64::MAX).min(100.0));
        }
        if let Some(warten) = warten {
            ctx.request_repaint_after(Duration::from_secs_f64(warten.max(0.0) / 1000.0));
        }
    }

    fn speichern(&mut self) {
        if self.datei.is_none() {
            self.datei = Some(
                system::aufzeichnung::ablegen("Touchpad-Probe", &self.protokoll)
                    .map_err(|e| e.to_string()),
            );
        }
    }

    fn fertig(&mut self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.3);
            ui.label(egui::RichText::new("Fertig, danke!").size(30.0).strong());
            ui.add_space(12.0);
            match &self.datei {
                Some(Ok(pfad)) => {
                    let name = pfad.file_name().unwrap_or_default().to_string_lossy();
                    ui.label(format!("Zieh die Datei „{name}“ in den Chat."));
                    ui.label("Darin stehen nur Fingerbewegungen und Zeiten, keine Fotos.");
                    ui.add_space(20.0);
                    if knopf(ui, "Datei zeigen", true)
                        && system::aufzeichnung::zeigen(pfad).is_err()
                    {
                        self.gemeldet = format!("Sie liegt hier: {}", pfad.display());
                    }
                    ui.add_space(12.0);
                    ui.label(&self.gemeldet);
                }
                Some(Err(fehler)) => {
                    ui.label(format!("Die Datei ließ sich nicht speichern: {fehler}"));
                    ui.add_space(20.0);
                    if knopf(ui, "Text kopieren", true) {
                        ui.ctx().copy_text(self.protokoll.clone());
                    }
                }
                None => {}
            }
        });
    }
}

fn knopf(ui: &mut egui::Ui, text: &str, voll: bool) -> bool {
    let schrift = egui::RichText::new(text).size(17.0);
    let knopf = if voll {
        egui::Button::new(schrift.color(Color32::WHITE)).fill(GRUEN)
    } else {
        egui::Button::new(schrift)
    };
    ui.add_sized([140.0, 44.0], knopf.corner_radius(22.0))
        .clicked()
}

fn muster(maler: &egui::Painter, feld: Rect, zoom: f32, lage: Vec2) {
    maler.rect_filled(feld, 22.0, Color32::from_rgb(0x2f, 0x6f, 0x8f));
    let maler = maler.with_clip_rect(feld.shrink(10.0).intersect(maler.clip_rect()));
    let abstand = 70.0 * zoom;
    for zeile in -6i32..=6 {
        for spalte in -10i32..=10 {
            let ort = feld.center() + lage + vec2(spalte as f32, zeile as f32) * abstand;
            let farbe = if (zeile + spalte).rem_euclid(2) == 0 {
                Color32::from_rgb(0xf2, 0xc1, 0x6b)
            } else {
                Color32::from_rgb(0x8f, 0xc7, 0xc9)
            };
            maler.circle_filled(ort, 14.0 * zoom, farbe);
        }
    }
}

impl eframe::App for Probe {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let ganz = ui.max_rect();
        ui.painter().rect_filled(ganz, 0.0, ui.visuals().panel_fill);
        if self.schritt >= SCHRITTE.len() {
            self.fertig(ui);
            return;
        }
        let feld = Rect::from_min_max(
            pos2(ganz.left() + 160.0, ganz.top() + 150.0),
            pos2(ganz.right() - 160.0, ganz.bottom() - 100.0),
        );
        self.umfeld.foto = [feld.left(), feld.top(), feld.width(), feld.height()];
        self.umfeld.ausschnitt = self.umfeld.foto;
        self.eingaben(&ctx, feld);
        // hält Klicks im Feld von den Bauteilen fern
        ui.interact(feld, ui.scope_id().with("feld"), Sense::click_and_drag());

        let farbe = ui.visuals().strong_text_color();
        let schritt = &SCHRITTE[self.schritt];
        ui.painter().text(
            pos2(ganz.center().x, ganz.top() + 30.0),
            Align2::CENTER_TOP,
            format!("{} von 5: {}", self.schritt + 1, schritt.titel),
            FontId::proportional(26.0),
            farbe,
        );
        let text = ui.painter().layout(
            schritt.text.into(),
            FontId::proportional(17.0),
            farbe,
            feld.width().min(760.0),
        );
        ui.painter().galley(
            pos2(ganz.center().x - text.size().x / 2.0, ganz.top() + 74.0),
            text,
            farbe,
        );
        let maler = ui.painter().with_clip_rect(ganz);
        muster(
            &maler,
            feld.translate(vec2(self.halten, 0.0)),
            self.umfeld.zoom,
            self.lage,
        );

        let unten = Rect::from_min_max(pos2(feld.left(), feld.bottom() + 24.0), ganz.max);
        let geschafft = self.mal >= MAL;
        ui.painter().text(
            unten.left_top() + vec2(0.0, 22.0),
            Align2::LEFT_CENTER,
            format!("{} von {MAL}   {}", self.mal.min(MAL), self.gemeldet),
            FontId::proportional(20.0),
            farbe,
        );
        ui.painter().text(
            pos2(ganz.center().x, unten.top() + 22.0),
            Align2::CENTER_CENTER,
            "Klappt etwas nicht, klick trotzdem auf „Weiter“.",
            FontId::proportional(14.0),
            ui.visuals().weak_text_color(),
        );
        let ort = Rect::from_min_size(pos2(feld.right() - 140.0, unten.top()), vec2(140.0, 44.0));
        let weiter = ui
            .scope_builder(egui::UiBuilder::new().max_rect(ort), |ui| {
                knopf(ui, "Weiter", geschafft)
            })
            .inner;
        if weiter {
            let ms = ctx.input(|i| i.time * 1000.0);
            self.beginnen(self.schritt + 1, ms);
            if self.schritt == SCHRITTE.len() {
                self.speichern();
            }
            ctx.request_repaint();
        }
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        // auch eine abgebrochene Probe hilft weiter
        self.speichern();
    }
}

fn main() -> eframe::Result {
    let meldungen = Rc::new(RefCell::new(Vec::new()));
    #[cfg(windows)]
    let haken = {
        use winit::platform::windows::EventLoopBuilderExtWindows;
        let meldungen = Rc::clone(&meldungen);
        let haken: eframe::EventLoopBuilderHook = Box::new(move |b| {
            b.with_msg_hook(move |msg| {
                #[allow(unsafe_code)]
                // SAFETY: winit übergibt hier einen Zeiger auf die gerade gelesene `MSG`.
                if let Some(m) = unsafe { system::radmeldung::lesen(msg) } {
                    meldungen.borrow_mut().push(m);
                }
                false
            });
        });
        Some(haken)
    };
    #[cfg(not(windows))]
    let haken = None;
    eframe::run_native(
        "Touchpad-Probe",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_title("Touchpad-Probe")
                .with_inner_size([1280.0, 820.0])
                .with_min_inner_size([980.0, 620.0]),
            event_loop_builder: haken,
            ..Default::default()
        },
        Box::new(|cc| {
            cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
            Ok(Box::new(Probe::neu(meldungen)))
        }),
    )
}
