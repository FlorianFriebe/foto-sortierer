//! Das Fenster in „Ansehen“ mit Maus, Tastatur und dem, was vorgelesen wird (D38, D39).

use std::time::{Duration, Instant};

use egui::{
    Color32, ColorImage, CursorIcon, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect,
    accesskit, pos2,
};
use kern::{
    anwenden,
    auswahl::{Entscheidung, FotoId, FotoStand, OrdnerWahl},
    befehl::{Auftrag, Befehl},
    zustand::{FotoInfo, Zeit},
};
use oberflaeche::{
    bilder::Fassung,
    kennung::{Merkmal, aufgezeichnet},
};

use super::{GROESSE, Programm, beispiel::foto};

/// Das kleinste Fenster ohne Titelleiste
pub const KLEIN: Rect = Rect {
    min: Pos2::ZERO,
    max: pos2(980.0, 588.0),
};
/// Neben allem
pub const FREI: Pos2 = pos2(4.0, 300.0);
pub const OHNE: Modifiers = Modifiers::NONE;
pub const STRG: Modifiers = Modifiers::COMMAND;
pub const UMSCHALT: Modifiers = Modifiers::SHIFT;

pub struct Test {
    pub p: Programm,
    pub fenster: Rect,
    pub auftraege: Vec<Auftrag>,
    pub vorgelesen: Option<accesskit::TreeUpdate>,
    /// Bis dahin will egui nicht von allein neu zeichnen.
    pub ruht: Duration,
    pub cursor: CursorIcon,
}

impl Test {
    pub fn neu(zustand: &str) -> Self {
        let mut t = Self {
            p: Programm::neu(zustand),
            fenster: GROESSE,
            auftraege: Vec::new(),
            vorgelesen: None,
            ruht: Duration::ZERO,
            cursor: CursorIcon::Default,
        };
        t.p.ctx.enable_accesskit();
        t.maus(FREI);
        t.ruhen();
        t
    }

    /// So viele behaltene Fotos in Ordnern zu je `je`, jedes vierte hochkant.
    pub fn viele(anzahl: usize, je: usize) -> Self {
        let mut t = Self::neu("ansehen");
        let p = &mut t.p;
        let vorlage = foto(0);
        p.z.bestand.clear();
        let a = p.z.auswahlen.first_mut().unwrap();
        a.ordner.clear();
        a.fotos.clear();
        a.aktuell = None;
        for nr in 0..anzahl {
            let pfad = format!("D:\\Fotos\\Ordner {:02}", nr / je);
            if nr % je == 0 {
                a.ordner.push(OrdnerWahl::neu(&pfad));
            }
            let datei = format!("{pfad}\\IMG_{nr:04}.jpg");
            let (breite, hoehe) = if nr % 4 == 3 { (2, 3) } else { (3, 2) };
            let info = FotoInfo {
                id: FotoId::neu(&datei, 1, 1),
                pfad: datei.into(),
                name: format!("IMG_{nr:04}"),
                breite: breite * 1000,
                hoehe: hoehe * 1000,
                ..vorlage.clone()
            };
            let stand = FotoStand {
                entscheidung: Some(Entscheidung::Ja),
                ..Default::default()
            };
            a.fotos.insert(info.id.clone(), stand);
            let bild =
                ColorImage::filled([breite as usize * 12, hoehe as usize * 12], Color32::RED);
            p.bilder.setzen(&p.ctx, &info.id, Fassung::Klein, bild);
            p.z.bestand.entry(pfad).or_default().push(info);
        }
        t.ruhen();
        t
    }

    pub fn bild(&mut self, modifiers: Modifiers, mut events: Vec<Event>) -> f64 {
        // Jedes Ereignis lässt egui gleich noch einmal zeichnen
        if self.p.ctx.input(|i| i.modifiers) != modifiers {
            events.insert(0, Event::ModifiersChanged(modifiers));
        }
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
        let beginn = Instant::now();
        let mut aus = p.ctx.run_ui(eingabe, |ui| {
            befehle.extend(fenster.zeichnen(ui, z, bilder));
        });
        let netz = p.ctx.tessellate(aus.shapes, aus.pixels_per_point);
        let dauer = beginn.elapsed().as_secs_f64() * 1000.0;
        assert!(!netz.is_empty());
        aus.textures_delta.clear();
        self.ruht = aus.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
        self.cursor = aus.platform_output.cursor_icon;
        self.vorgelesen = aus.platform_output.accesskit_update;
        for befehl in befehle {
            self.tun(befehl);
        }
        dauer
    }

    pub fn tun(&mut self, befehl: Befehl) {
        let zeit = Zeit {
            ms: self.p.ms as u64,
            ..self.p.z.jetzt
        };
        let auftraege = anwenden(&mut self.p.z, befehl, zeit);
        for auftrag in &auftraege {
            if let Auftrag::Hinweis(h) = auftrag {
                self.p.fenster.melden(vec![h.clone()]);
            }
        }
        self.auftraege.extend(auftraege);
    }

    pub fn ruhen(&mut self) {
        for _ in 0..90 {
            self.bild(OHNE, vec![]);
        }
    }

    /// Es vergeht Zeit, in der nichts geschieht.
    pub fn vergehen(&mut self, sekunden: f64) {
        self.p.ms += sekunden * 1000.0;
        self.bild(OHNE, vec![]);
        self.bild(OHNE, vec![]);
    }

    pub fn maus(&mut self, ort: Pos2) {
        self.bild(OHNE, vec![Event::PointerMoved(ort)]);
    }

    pub fn druecken(&mut self, ort: Pos2, button: PointerButton, modifiers: Modifiers) {
        self.bild(modifiers, vec![Event::PointerMoved(ort)]);
        for pressed in [true, false] {
            let ereignis = Event::PointerButton {
                pos: ort,
                button,
                pressed,
                modifiers,
            };
            self.bild(modifiers, vec![ereignis]);
        }
    }

    #[track_caller]
    pub fn lage(&self, teil: &str) -> Rect {
        let da: Vec<_> = self.teile().into_iter().map(|m| m.teil).collect();
        let lage = self.p.lage(teil);
        lage.unwrap_or_else(|| panic!("{teil} fehlt, da ist {da:?}"))
    }

    #[track_caller]
    pub fn klick_mit(&mut self, teil: &str, modifiers: Modifiers) {
        let ort = self.lage(teil).center();
        self.druecken(ort, PointerButton::Primary, modifiers);
        self.maus(FREI);
    }

    #[track_caller]
    pub fn klick(&mut self, teil: &str) {
        self.klick_mit(teil, OHNE);
        self.ruhen();
    }

    pub fn taste(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            let ereignis = Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            };
            self.bild(modifiers, vec![ereignis]);
        }
        self.bild(OHNE, vec![]);
        self.bild(OHNE, vec![]);
    }

    pub fn teile(&self) -> Vec<Merkmal> {
        aufgezeichnet(&self.p.ctx)
    }

    pub fn steht_da(&self, text: &str) -> bool {
        let teile = self.teile();
        teile
            .iter()
            .any(|m| m.text.as_ref().is_some_and(|t| t.text == text))
    }

    /// Kennung und Name dessen, was die Tastatur gerade bedient.
    pub fn gewaehlt(&self) -> (String, String) {
        let baum = self.vorgelesen.as_ref().unwrap();
        let knoten = baum.nodes.iter().find(|(id, _)| *id == baum.focus);
        let knoten = &knoten.unwrap().1;
        let text = |t: Option<&str>| t.unwrap_or_default().to_owned();
        (text(knoten.author_id()), text(knoten.label()))
    }

    /// Mit Tab bis zu einem Bauteil.
    #[track_caller]
    pub fn tab_bis(&mut self, teil: &str) {
        let mut weg = Vec::new();
        for _ in 0..60 {
            self.taste(Key::Tab, OHNE);
            let hier = self.gewaehlt().0;
            if hier == teil {
                return;
            }
            weg.push(hier);
        }
        panic!("{teil} ist mit Tab nicht zu erreichen: {weg:?}");
    }

    pub fn gezeigte(&self) -> Vec<FotoId> {
        self.p.z.gezeigte(self.p.auswahl())
    }

    pub fn markiert(&self) -> usize {
        self.p.z.ansehen.markiert.len()
    }

    pub fn ja(&self) -> usize {
        self.p.z.zahlen(self.p.auswahl()).ja
    }

    pub fn exportiert(&mut self) -> Option<Vec<FotoId>> {
        let auftraege = std::mem::take(&mut self.auftraege);
        auftraege.into_iter().find_map(|a| match a {
            Auftrag::Exportieren(fotos) => Some(fotos),
            _ => None,
        })
    }
}
