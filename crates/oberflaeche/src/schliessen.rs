//! Nachfrage, wenn sich der letzte Stand beim Schließen nicht sichern lässt oder noch exportiert
//! wird. Nur dann hält etwas das Schließen auf.

use egui::{Align, Color32, Context, Frame, Id, Key, Layout, Modal, Modifiers, Role, Ui, vec2};

use crate::{
    Aussehen, aufklapp,
    farben::rund,
    kennung::{Merkmal, melden},
    schrift::Schnitt,
    symbole::{Symbol, symbol},
    teile::{self, Art, Knopf, Schrift},
};

const NOCH_EINMAL: &str = "schliessen:nochmal";
const TROTZDEM: &str = "schliessen:trotzdem";
const BREITE: f32 = 420.0;
const RAND: f32 = 28.0;
const ECKEN: f32 = 26.0;

/// Weshalb das Fenster noch offen bleibt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Anlass {
    /// Der letzte Stand ist nicht sicher. Der Grund ist ein ganzer Satz.
    Stand(String),
    /// Es werden noch fertige Bilder kopiert.
    Export,
}

impl Anlass {
    fn titel(&self) -> &'static str {
        match self {
            Self::Stand(_) => "Dein letzter Stand ist noch nicht gesichert",
            Self::Export => "Der Export läuft noch",
        }
    }

    fn grund(&self) -> &str {
        match self {
            Self::Stand(grund) => grund,
            Self::Export => "Es sind noch nicht alle Bilder kopiert.",
        }
    }

    fn folge(&self) -> &'static str {
        match self {
            Self::Stand(_) => {
                "Versuch es noch einmal. Schließt du trotzdem, fehlt beim nächsten Start \
                 vielleicht, was du zuletzt geändert hast."
            }
            Self::Export => {
                "Schließt du trotzdem, fehlen die übrigen am Exportort. Was schon kopiert ist, bleibt."
            }
        }
    }

    fn trotzdem(&self) -> Antwort {
        match self {
            Self::Stand(_) => Antwort::TrotzdemSchliessen,
            Self::Export => Antwort::ExportAbbrechen,
        }
    }

    /// Der Weg, bei dem nichts verloren geht
    fn sicher(&self) -> (&'static str, Antwort) {
        match self {
            Self::Stand(_) => ("Noch einmal", Antwort::NochEinmal),
            Self::Export => ("Weiter exportieren", Antwort::WeiterExportieren),
        }
    }
}

/// Was der Mensch auf die Nachfrage tun will.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Antwort {
    NochEinmal,
    WeiterExportieren,
    ExportAbbrechen,
    TrotzdemSchliessen,
}

/// Die offene Nachfrage und die letzte Antwort darauf.
#[derive(Clone, Debug, Default)]
pub(crate) struct Nachfrage {
    anlass: Option<Anlass>,
    /// Beim ersten Bild geht der Fokus auf den sicheren Weg.
    neu: bool,
    antwort: Option<Antwort>,
}

impl Nachfrage {
    pub fn stellen(&mut self, anlass: Anlass) {
        *self = Self {
            anlass: Some(anlass),
            neu: true,
            antwort: None,
        };
    }

    pub fn offen(&self) -> bool {
        self.anlass.is_some()
    }

    /// Ist inzwischen alles kopiert, gibt es nichts mehr zu fragen.
    pub fn export_fertig(&mut self) {
        self.anlass.take_if(|a| *a == Anlass::Export);
    }

    pub fn antwort(&mut self) -> Option<Antwort> {
        self.antwort.take()
    }

    pub fn zeigen(&mut self, ctx: &Context) {
        let Some(anlass) = self.anlass.clone() else {
            return;
        };
        if self.neu {
            aufklapp::alles_schliessen(ctx);
        }
        // Esc soll nur die Nachfrage schließen, nicht auch noch das Fenster dahinter.
        let mut zu = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let farben = Aussehen::von(ctx).farben;
        let deckt = if farben.dunkel { 0x80 } else { 0x3d };
        let karte = Frame::new()
            .fill(farben.flaeche)
            .corner_radius(rund(ECKEN))
            .inner_margin(RAND);
        let gezeigt = Modal::new(Id::unique("schliessen"))
            .backdrop_color(Color32::from_black_alpha(deckt))
            .frame(karte)
            .show(ctx, |ui| self.inhalt(ui, &anlass));
        let lage = gezeigt.response.rect;
        melden(ctx, || {
            Merkmal::neu("schliessen", lage)
                .grund(farben.flaeche)
                .ecken(ECKEN)
        });
        zu |= gezeigt.backdrop_response.clicked();
        self.antwort = gezeigt.inner;
        if zu || self.antwort.is_some() {
            self.anlass = None;
        }
        self.neu = false;
    }

    fn inhalt(&self, ui: &mut Ui, anlass: &Anlass) -> Option<Antwort> {
        let (titel_text, grund, folge) = (anlass.titel(), anlass.grund(), anlass.folge());
        let farben = Aussehen::von(ui.ctx()).farben;
        ui.set_width(BREITE);
        ui.spacing_mut().item_spacing = vec2(8.0, 12.0);
        // Ein Vorleseprogramm nennt damit alles, sobald die Nachfrage aufgeht.
        ui.ctx().accesskit_node_builder(ui.unique_id(), |knoten| {
            knoten.set_role(Role::AlertDialog);
            knoten.set_modal();
            knoten.set_label(titel_text);
            knoten.set_description(format!("{grund} {folge}"));
        });
        let titel = Schrift::neu(18.0, Schnitt::Halbfett, farben.text);
        let satz = titel.zeilen(ui, titel_text, BREITE - 32.0, 2);
        let (_, zeile) = ui.allocate_space(vec2(BREITE, satz.size().y));
        let zeichen = zeile.left_center() + vec2(11.0, 0.0);
        symbol(
            ui.painter(),
            zeichen,
            22.0,
            Symbol::Warnung,
            true,
            0.0,
            farben.warn,
        );
        titel.setzen(
            ui,
            ui.painter(),
            zeile.min + vec2(32.0, 0.0),
            satz,
            titel_text,
        );
        let text = Schrift::neu(14.0, Schnitt::Normal, farben.text);
        for absatz in [grund, folge] {
            let satz = text.zeilen(ui, absatz, BREITE, 6);
            let (_, lage) = ui.allocate_space(vec2(BREITE, satz.size().y));
            text.setzen(ui, ui.painter(), lage.min, satz, absatz);
        }
        ui.add_space(8.0);
        let zeile = vec2(BREITE, 40.0);
        let rechts = Layout::right_to_left(Align::Center);
        ui.allocate_ui_with_layout(zeile, rechts, |ui| {
            let (name, sicher) = anlass.sicher();
            let nochmal = ui.add(Knopf::neu(NOCH_EINMAL, name).art(Art::Haupt));
            let trotzdem = ui.add(Knopf::neu(TROTZDEM, "Trotzdem schließen").art(Art::Normal));
            if self.neu {
                ui.memory_mut(|m| m.request_focus(teile::id(NOCH_EINMAL)));
            }
            if nochmal.clicked() {
                Some(sicher)
            } else if trotzdem.clicked() {
                Some(anlass.trotzdem())
            } else {
                None
            }
        })
        .inner
    }
}
