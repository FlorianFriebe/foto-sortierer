//! Das Fenster und alles dahinter: Es bringt Oberfläche, `kern` und Arbeiter zusammen.

use std::path::{Path, absolute};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use ablage::orte::Orte;
use ablage::stand::{Ablage, Geladen};
use eframe::egui::{Context, Ui, ViewportCommand};
use kern::auswahl::Auswahl;
use kern::befehl::{Auftrag, Befehl, Hinweis};
use kern::einstellungen::Fenstergroesse;
use kern::zustand::{Zeit, Zustand};
use oberflaeche::bilder::Bilder;
use oberflaeche::rahmen::Fenster;
use oberflaeche::schliessen::Antwort;
use system::wach::Wach;

use crate::arbeiter::{Arbeiter, werkstatt::Echt};
use crate::auftraege::{
    self, Rueckweg, Werkzeug, foto::Anzeige, gleiches::Gleiches, toene::Horcher,
};
use crate::vorerst;

/// Nur für die Prüfung: schreibt nach dem ersten Bild, womit gezeichnet wird, und endet.
const PRUEFEN: &str = "FOTO_SORTIERER_PRUEFEN";
/// So lange darf beim Schließen noch gesichert werden.
const FRIST: Duration = Duration::from_secs(5);
/// So lange wird vorher versucht, den Stand zu sichern. Sonst bleibt das Fenster offen.
const STAND_FRIST: Duration = Duration::from_secs(3);

pub struct Programm {
    zustand: Zustand,
    fenster: Fenster,
    bilder: Bilder,
    anzeige: Anzeige,
    gleiches: Gleiches,
    /// fehlt nur, während das Programm endet
    arbeiter: Option<Arbeiter>,
    rueckweg: Rueckweg,
    /// Befehle aus anderen Fäden
    post: Receiver<Befehl>,
    beginn: Instant,
    /// Der Bildschirm bleibt an, solange die Diashow läuft (S53).
    wach: Wach,
    pruefen: bool,
    /// Die Auswahl für einen hineingezogenen Ordner beginnt, sobald er gelesen ist.
    gleich_starten: bool,
    /// „Trotzdem schließen“: Der letzte Stand darf fehlen.
    trotzdem: bool,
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
        let zustand = Zustand::neu(geladen.einstellungen, geladen.auswahlen, zeit(beginn));
        let ordner = std::env::args_os().nth(1).and_then(|o| absolute(o).ok());
        let mitgegeben = ordner
            .filter(|o| o.is_dir())
            .map(|o| mit_ordner(&zustand, &o));
        let gleich_starten = matches!(mitgegeben.as_deref(), Some([Befehl::NeueAuswahl, ..]));
        for befehl in mitgegeben.into_iter().flatten() {
            // Der Empfänger liegt in dieser Funktion, das geht nie schief.
            let _ = sender.send(befehl);
        }
        let wecken = Arc::new(ctx.clone());
        let mut arbeiter = Arbeiter::starten(orte, ablage, Echt, move || {
            wecken.request_repaint();
        })?;
        arbeiter.nachsichern(geladen.ungesichert);
        arbeiter.start_ordner_lesen(&zustand);
        Ok(Self {
            zustand,
            fenster,
            bilder: Bilder::default(),
            anzeige: Anzeige::starten(ctx.clone())?,
            gleiches: Gleiches::default(),
            arbeiter: Some(arbeiter),
            rueckweg: Rueckweg::neu(sender, ctx.clone()),
            post,
            beginn,
            wach: Wach::default(),
            pruefen: std::env::var_os(PRUEFEN).is_some(),
            gleich_starten,
            trotzdem: std::env::var_os(PRUEFEN).is_some(),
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

    /// Das Fenster soll zugehen: Es bleibt offen und sagt es, wenn der letzte Stand nicht sicher ist.
    fn schliessen_pruefen(&mut self, ctx: &Context) {
        if self.trotzdem || !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        let Some(arbeiter) = &mut self.arbeiter else {
            return;
        };
        let beginn = self.beginn;
        let uhr = || zeit(beginn);
        let (auftraege, ergebnis) = arbeiter.stand_sichern(&mut self.zustand, uhr, STAND_FRIST);
        self.erledigen(ctx, auftraege);
        if let Err(grund) = ergebnis {
            tracing::warn!("Schließen angehalten: {grund}");
            self.fenster.schliessen_nachfragen(grund);
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            // Auch wer es über die Taskleiste schließt, soll die Nachfrage sehen.
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
            ctx.request_repaint();
        }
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
        if jetzt_starten(&self.zustand, &mut self.gleich_starten) {
            self.ausfuehren(ctx, [Befehl::Starten]);
        }
        if let Some(arbeiter) = &self.arbeiter {
            self.anzeige
                .vorbereiten(ctx, &self.zustand, arbeiter, &mut self.bilder);
            let suchen = |foto: &_| arbeiter.schon_behalten(&self.zustand, foto);
            self.gleiches
                .vorbereiten(ctx, &self.zustand, &mut self.bilder, suchen);
        }
    }
}

/// Wer einen Ordner auf die .exe zieht, kommt gleich zum Aussuchen. Gibt es für ihn schon eine
/// Auswahl, geht es damit weiter. Fertige Bilder kommen in einen eigenen Ordner daneben.
fn mit_ordner(z: &Zustand, ordner: &Path) -> Vec<Befehl> {
    let pfad = ordner.to_string_lossy();
    let schon_da = |a: &&Auswahl| a.ordner.iter().any(|o| o.pfad == pfad);
    if let Some(a) = z.auswahlen.iter().find(schon_da) {
        return vec![Befehl::Weitermachen(a.id.clone())];
    }
    let mut befehle = vec![Befehl::NeueAuswahl];
    if let Some(name) = ordner.file_name() {
        let ziel = format!("{} für den Bilderrahmen", name.to_string_lossy());
        let ziel = ordner.with_file_name(ziel).to_string_lossy().into_owned();
        befehle.push(Befehl::ZielordnerSetzen(ziel));
    }
    befehle.push(Befehl::OrdnerHinzufuegen(vec![ordner.to_owned()]));
    befehle
}

/// Ist der hineingezogene Ordner gelesen? Wer inzwischen zur Startseite ging, will nicht mehr gleich
/// aussuchen, auch nicht mit der nächsten Auswahl.
fn jetzt_starten(z: &Zustand, wartet: &mut bool) -> bool {
    let gelesen = z.entwurf.as_ref().map(|a| !a.ordner.is_empty());
    let starten = *wartet && gelesen == Some(true);
    *wartet &= gelesen == Some(false);
    starten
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
    /// Läuft vor jedem Bild und auch, wenn das Fenster verdeckt oder minimiert ist.
    fn logic(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.schliessen_pruefen(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, rahmen: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.abholen(&ctx);
        let befehle = self.fenster.zeichnen(ui, &self.zustand, &self.bilder);
        let (befehle, hinweise) = vorerst::gebaut(&self.zustand, befehle);
        self.fenster.melden(hinweise);
        self.ausfuehren(&ctx, befehle);
        self.wach.halten(self.zustand.ansehen.diashow);
        if let Some(antwort) = self.fenster.schliessen_antwort() {
            // „Noch einmal“ sichert beim nächsten Schließen wieder zuerst.
            self.trotzdem = antwort == Antwort::TrotzdemSchliessen;
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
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
            for auftrag in arbeiter.beenden(&mut self.zustand, || zeit(beginn), FRIST) {
                if let Auftrag::Hinweis(Hinweis::Fehler(text)) = auftrag {
                    tracing::warn!("{text}");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kern::auswahl::OrdnerWahl;
    use kern::befehl::Meldung;

    fn auf(z: &mut Zustand, befehle: Vec<Befehl>) -> Vec<Auftrag> {
        let jetzt = zeit(Instant::now());
        let auftraege = befehle.into_iter().map(|b| kern::anwenden(z, b, jetzt));
        auftraege.flatten().collect()
    }

    /// Ein Bild, in dem das Fenster geschlossen werden soll. Zurück kommt, was das Fenster tun muss.
    fn schliessen(p: &mut Programm, ctx: &Context) -> Vec<ViewportCommand> {
        let mut eingabe = eframe::egui::RawInput::default();
        let fenster = eingabe.viewports.entry(eingabe.viewport_id).or_default();
        fenster.events.push(eframe::egui::ViewportEvent::Close);
        let mut aus = ctx.run_ui(eingabe, |ui| {
            p.schliessen_pruefen(ui.ctx());
            let befehle = p.fenster.zeichnen(ui, &p.zustand, &p.bilder);
            assert_eq!(befehle, []);
        });
        aus.textures_delta.clear();
        let fenster = aus.viewport_output.into_values();
        fenster.flat_map(|f| f.commands).collect()
    }

    /// Befund 3 aus dem zweiten Teil des Probelaufs, mit echten Dateien
    #[test]
    #[allow(clippy::unwrap_used)]
    fn fenster_bleibt_offen_solange_der_stand_nicht_sicher_ist() {
        let ordner = tempfile::tempdir().unwrap();
        let orte = Orte::in_ordner(ordner.path());
        let a = Auswahl::neu(
            kern::auswahl::AuswahlId("a".into()),
            zeit(Instant::now()).uhr,
        );
        Ablage::laden(orte.clone()).0.auswahl_sichern(&a).unwrap();
        let ctx = Context::default();
        let mut p = Programm::starten(&orte, Ablage::laden(orte.clone()), &ctx).unwrap();
        // Unter diesem Namen entsteht die neue Fassung.
        let sperren = || {
            let mut ordner = tempfile::Builder::new();
            let ordner = ordner.prefix("a.neu").suffix(".json").rand_bytes(0);
            ordner.tempdir_in(orte.auswahlen()).unwrap()
        };
        let sperre = sperren();
        p.ausfuehren(&ctx, [Befehl::Umbenennen(a.id.clone(), "Flur".into())]);
        assert!(schliessen(&mut p, &ctx).contains(&ViewportCommand::CancelClose));
        drop(sperre);
        assert!(!schliessen(&mut p, &ctx).contains(&ViewportCommand::CancelClose));
        let geladen = Ablage::laden(orte.clone()).1;
        assert_eq!(geladen.auswahlen[0].name, "Flur");

        // „Trotzdem schließen“ hält nichts mehr auf.
        let _sperre = sperren();
        p.ausfuehren(&ctx, [Befehl::Umbenennen(a.id, "Küche".into())]);
        p.trotzdem = true;
        assert!(!schliessen(&mut p, &ctx).contains(&ViewportCommand::CancelClose));
    }

    #[test]
    fn hineingezogener_ordner_beginnt_eine_auswahl_und_geht_spaeter_dort_weiter() {
        let mut z = Zustand::neu(Default::default(), Vec::new(), zeit(Instant::now()));
        let ordner = Path::new("Fotos").join("Urlaub");
        let befehle = mit_ordner(&z, &ordner);
        let auftraege = auf(&mut z, befehle);
        assert!(
            auftraege
                .iter()
                .any(|a| matches!(a, Auftrag::OrdnerKlaeren(pfade) if *pfade == [ordner.clone()]))
        );
        let mut auswahl = z.entwurf.clone().expect("Entwurf");
        let ziel = Path::new("Fotos").join("Urlaub für den Bilderrahmen");
        assert_eq!(auswahl.ablage.ort, ziel.to_string_lossy());

        auswahl
            .ordner
            .push(OrdnerWahl::neu(ordner.to_string_lossy()));
        let id = auswahl.id.clone();
        z.auswahlen.push(auswahl);
        assert_eq!(mit_ordner(&z, &ordner), [Befehl::Weitermachen(id)]);
    }

    #[test]
    fn nach_dem_haus_beginnt_keine_auswahl_von_selbst() {
        let mut z = Zustand::neu(Default::default(), Vec::new(), zeit(Instant::now()));
        let ordner = Path::new("Fotos").join("Urlaub");
        let gelesen = |z: &Zustand, ordner: &Path| {
            Befehl::Gemeldet(Meldung::OrdnerGelesen {
                ordner: ordner.to_string_lossy().into_owned(),
                fotos: Vec::new(),
                neu_fuer: z.aktiv().map(|a| a.id.clone()),
            })
        };
        let befehle = mit_ordner(&z, &ordner);
        auf(&mut z, befehle);
        let mut wartet = true;
        assert!(!jetzt_starten(&z, &mut wartet));
        assert!(wartet, "der Ordner wird noch gelesen");
        let spaet = gelesen(&z, &ordner);
        auf(&mut z, vec![Befehl::Startseite]);
        assert!(!jetzt_starten(&z, &mut wartet));
        auf(&mut z, vec![spaet]);
        // Die Auswahl steht auf der Startseite. Eine neue beginnt nicht von selbst.
        assert_eq!(z.auswahlen[0].ordner.len(), 1);
        auf(&mut z, vec![Befehl::NeueAuswahl]);
        z.entwurf.as_mut().unwrap().ordner = vec![OrdnerWahl::neu("Fotos")];
        assert!(!jetzt_starten(&z, &mut wartet));
        // Wartet es noch, beginnt genau diese, und nur einmal.
        wartet = true;
        assert!(jetzt_starten(&z, &mut wartet) && !wartet);
    }
}
