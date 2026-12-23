//! Alle Bauteile an denselben Stellen wie in docs/design/teile. Die Prüfung in tests/teile nutzt
//! dieselbe Seite.

use egui::{
    Context, Margin, Pos2, Rect, TextureHandle, Ui, UiBuilder, Vec2, load::SizedTexture, pos2, vec2,
};
use oberflaeche::{
    symbole::Symbol,
    teile::{
        Art, Auswahlkarte, Auswahlliste, Bild, Einheit, Eintrag, Faecher, FertigesBild,
        Fortschritt, KleinesBild, Knopf, Leiste, Regler, Reglerart, Ring, Schalter, Sicht, Stand,
        Teil, Textfeld, Umschaltung, Werkzeugknopf, Zahlenfeld, zeige_als,
    },
};

/// Größe der Seite, wie `fenster` in docs/design/teile
pub const GROESSE: Vec2 = vec2(1240.0, 2312.0);

/// Zustände einer Zelle, in der Reihenfolge der Vorlage
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lage {
    Normal,
    Ueber,
    Druck,
    Tasten,
    Aus,
}
use Lage::{Aus, Druck, Normal, Tasten, Ueber};

impl Lage {
    const fn name(self) -> &'static str {
        match self {
            Normal => "normal",
            Ueber => "ueber",
            Druck => "druck",
            Tasten => "tasten",
            Aus => "aus",
        }
    }

    /// Normale und gesperrte Zellen lassen sich auf der Musterseite wirklich bedienen.
    const fn stand(self) -> Option<Stand> {
        let ruhe = Stand {
            ueberfahren: false,
            gedrueckt: false,
            tastatur: false,
        };
        match self {
            Normal | Aus => None,
            Ueber => Some(Stand {
                ueberfahren: true,
                ..ruhe
            }),
            Druck => Some(Stand {
                ueberfahren: true,
                gedrueckt: true,
                ..ruhe
            }),
            Tasten => Some(Stand {
                tastatur: true,
                ..ruhe
            }),
        }
    }
}

const ALLE: &[Lage] = &[Normal, Ueber, Druck, Tasten, Aus];

/// Name, Höhe der Zeile, Breite einer Zelle, Zustände. Wie `TEILE` in tools/design/teile.js.
const ZEILEN: [(&str, f32, f32, &[Lage]); 29] = [
    ("still", 64.0, 200.0, ALLE),
    ("normal", 64.0, 200.0, ALLE),
    ("haupt", 64.0, 200.0, ALLE),
    ("gross", 72.0, 240.0, ALLE),
    ("feld", 72.0, 200.0, ALLE),
    ("feldan", 72.0, 200.0, ALLE),
    ("rund", 72.0, 120.0, ALLE),
    ("werkzeug", 80.0, 120.0, ALLE),
    ("werkzeugan", 80.0, 120.0, ALLE),
    ("haken", 72.0, 140.0, ALLE),
    ("hakenan", 72.0, 140.0, ALLE),
    ("umschaltung", 64.0, 300.0, &[Normal]),
    ("symbole", 64.0, 300.0, &[Normal]),
    ("schalter", 64.0, 240.0, &[Normal, Tasten, Aus]),
    ("schalteran", 64.0, 240.0, &[Normal, Tasten, Aus]),
    ("regler", 80.0, 260.0, &[Normal, Ueber, Druck, Tasten]),
    ("reglermitte", 88.0, 260.0, &[Normal, Druck, Tasten]),
    ("reglertext", 72.0, 260.0, &[Normal, Druck, Tasten]),
    ("zahl", 64.0, 200.0, &[Normal, Tasten]),
    ("textfeld", 88.0, 260.0, &[Normal, Tasten]),
    ("mehrzeilig", 144.0, 280.0, &[Normal, Tasten]),
    ("liste", 72.0, 200.0, ALLE),
    ("karte", 104.0, 240.0, ALLE),
    ("kartean", 104.0, 240.0, ALLE),
    ("fortschritt", 40.0, 260.0, &[Normal]),
    ("fortschrittgross", 40.0, 260.0, &[Normal]),
    ("ring", 56.0, 100.0, &[Normal]),
    ("faecher", 160.0, 220.0, &[Normal, Ueber]),
    ("mini", 160.0, 220.0, &[Normal]),
];

const HINTERGRUND: [&str; 5] = ["Ohne", "Schatten", "Verlauf", "Unschärfe", "Kasten"];

/// Werte hinter den Bauteilen, je Zustand einer.
pub struct Muster {
    pub schalter: [[bool; 5]; 2],
    pub prozent: [f32; 5],
    pub helligkeit: [f32; 5],
    pub groesse: [f32; 5],
    pub zahl: [u32; 5],
    pub name: [String; 5],
    pub notiz: [String; 5],
    pub liste: [usize; 5],
    pub filter: usize,
    pub symbol: usize,
    /// Kennungen der Knöpfe, die gedrückt wurden
    pub geklickt: Vec<String>,
    fotos: Vec<TextureHandle>,
}

impl Muster {
    pub fn neu(ctx: &Context) -> Self {
        Self {
            schalter: [[false; 5], [true; 5]],
            prozent: [92.0; 5],
            helligkeit: [20.0; 5],
            groesse: [100.0; 5],
            zahl: [8; 5],
            name: std::array::from_fn(|_| "Wohnzimmer".to_owned()),
            notiz: std::array::from_fn(|_| {
                "Unser erster Tag auf der Insel. Wir sind früh los.".to_owned()
            }),
            liste: [1; 5],
            filter: 1,
            symbol: 2,
            geklickt: Vec::new(),
            fotos: ["ballon", "dorf", "sonne", "strand"]
                .map(|name| foto(ctx, name))
                .to_vec(),
        }
    }

    /// Zeichnet die ganze Seite ab `ecke`.
    pub fn zeichnen(&mut self, ui: &mut Ui, ecke: Pos2) {
        ui.expand_to_include_rect(Rect::from_min_size(ecke, GROESSE));
        let mut oben = 0.0;
        for (name, hoehe, breite, lagen) in ZEILEN {
            for (i, lage) in lagen.iter().enumerate() {
                let platz = Rect::from_min_size(
                    ecke + vec2(20.0 + i as f32 * breite, oben + 12.0),
                    vec2(breite, hoehe),
                );
                let mut zelle = ui.new_child(UiBuilder::new().max_rect(platz).id_salt((name, i)));
                let im_feld = matches!(name, "feld" | "feldan" | "haken" | "hakenan" | "liste");
                if *lage == Aus && !im_feld {
                    zelle.disable();
                }
                match lage.stand() {
                    Some(stand) => zeige_als(&mut zelle, stand, |ui| self.zelle(ui, name, *lage)),
                    None => self.zelle(&mut zelle, name, *lage),
                }
            }
            oben += hoehe;
        }
    }

    fn zelle(&mut self, ui: &mut Ui, name: &str, lage: Lage) {
        let teil = &format!("{name}-{}", lage.name());
        let i = lage as usize;
        let mut geklickt = false;
        let feld = |ui: &mut Ui, inhalt: &mut dyn FnMut(&mut Ui)| {
            Leiste::feld("zus").innen(Margin::same(12)).zeige(ui, |ui| {
                if lage == Aus {
                    // Gesperrt ist nur das Bauteil, nicht das Feld darum
                    ui.disable();
                }
                inhalt(ui);
            });
        };
        let schmal = |ui: &mut Ui, breite: f32, inhalt: &mut dyn FnMut(&mut Ui)| {
            feld(ui, &mut |ui| {
                ui.vertical(|ui| {
                    ui.set_width(breite);
                    inhalt(ui);
                });
            });
        };
        match name {
            "still" => {
                let knopf = Knopf::neu(teil, "Weiter").symbol(Symbol::Haus).taste("R");
                geklickt = ui.add(knopf).clicked();
            }
            "normal" => {
                let knopf = Knopf::neu(teil, "Vergleichen").art(Art::Normal);
                geklickt = ui.add(knopf.symbol(Symbol::Serie)).clicked();
            }
            "haupt" => geklickt = ui.add(Knopf::neu(teil, "Merken").art(Art::Haupt)).clicked(),
            "gross" => {
                let knopf = Knopf::neu(teil, "Bilder ansehen").art(Art::Gross);
                let knopf = knopf.symbol(Symbol::OrdnerOffen).taste("↵");
                geklickt = ui.add(knopf).clicked();
            }
            "feld" | "feldan" => feld(ui, &mut |ui| {
                let knopf = Knopf::neu(teil, "Automatisch").art(Art::Feld);
                let knopf = knopf.symbol(Symbol::Zauberstab).taste("E");
                geklickt = ui.add(knopf.an(name == "feldan")).clicked();
            }),
            "rund" => {
                geklickt = ui
                    .add(Knopf::rund(teil, "Startseite", Symbol::Haus))
                    .clicked()
            }
            "werkzeug" => {
                let knopf = Werkzeugknopf::neu(teil, "Zuschnitt", Symbol::Zuschnitt);
                geklickt = ui.add(knopf.taste(Some("Z")).an(false)).clicked();
            }
            "werkzeugan" => {
                let knopf = Werkzeugknopf::neu(teil, "Text", Symbol::Text).an(true);
                geklickt = ui.add(knopf.taste(Some("T"))).clicked();
            }
            "haken" | "hakenan" => feld(ui, &mut |ui| {
                ui.set_opacity(1.0);
                Leiste::fach("tab3").zeige(ui, |ui| {
                    if lage == Aus {
                        ui.disable();
                    }
                    let an = name == "hakenan";
                    let knopf = Knopf::neu(teil, "Datum").art(Art::Haken).breite(86.0);
                    geklickt = ui.add(knopf.an(an).gezeigt(an)).clicked();
                });
            }),
            "umschaltung" => {
                let teile = ["Alle", "Quer", "Hochkant"].map(Teil::text);
                let wahl = Umschaltung::neu(teil, &teile, self.filter).breite(260.0);
                self.filter = wahl.zeige(ui).unwrap_or(self.filter);
            }
            "symbole" => {
                let teile = [
                    Teil::symbol("a", "Haus", Symbol::Haus),
                    Teil::symbol("b", "Ordner", Symbol::Ordner),
                    Teil::symbol("c", "Bild", Symbol::Bild),
                ];
                let wahl = Umschaltung::neu(teil, &teile, self.symbol).breite(152.0);
                self.symbol = wahl.zeige(ui).unwrap_or(self.symbol);
            }
            "schalter" | "schalteran" => {
                ui.set_width(200.0);
                let an = &mut self.schalter[usize::from(name == "schalteran")][i];
                ui.add(Schalter::neu(teil, "Zielmenge", an));
            }
            "regler" => {
                ui.set_width(220.0);
                let regler = Regler::neu(teil, "JPEG-Qualität", &mut self.prozent[i], 40.0..=100.0);
                ui.add(regler.einheit(Einheit::Prozent).ausgang(92.0));
            }
            "reglermitte" => schmal(ui, 198.0, &mut |ui| {
                let wert = &mut self.helligkeit[i];
                let regler = Regler::neu(teil, "Helligkeit", wert, -50.0..=50.0);
                ui.add(regler.art(Reglerart::Leiste));
            }),
            "reglertext" => schmal(ui, 152.0, &mut |ui| {
                let regler = Regler::neu(teil, "Größe", &mut self.groesse[i], 50.0..=300.0)
                    .schritt(5.0)
                    .einheit(Einheit::Prozent)
                    .ausgang(100.0);
                ui.add(regler.art(Reglerart::Schmal));
            }),
            "zahl" => {
                ui.add(Zahlenfeld::neu(teil, "Anzahl", &mut self.zahl[i], 1..=9999));
            }
            "textfeld" => {
                ui.set_width(220.0);
                ui.add(Textfeld::neu(teil, "Name der Auswahl", &mut self.name[i]));
            }
            "mehrzeilig" => schmal(ui, 236.0, &mut |ui| {
                let feld = Textfeld::mehrzeilig(teil, "Notiz zu diesem Foto", &mut self.notiz[i]);
                ui.add(feld.leer("Notiz nur zu diesem Foto. Enter macht eine neue Zeile."));
            }),
            "liste" => schmal(ui, 160.0, &mut |ui| {
                let kennungen = HINTERGRUND.map(|wert| format!("{teil}:{wert}"));
                let eintraege = std::array::from_fn::<_, 5, _>(|n| Eintrag {
                    teil: &kennungen[n],
                    text: HINTERGRUND[n],
                    erklaerung: (n == 0).then_some("Nur die Schrift"),
                });
                let liste = Auswahlliste::neu(teil, "Hintergrund", &eintraege, self.liste[i]);
                self.liste[i] = liste.zeige(ui).unwrap_or(self.liste[i]);
            }),
            "karte" | "kartean" => {
                ui.set_width(200.0);
                let karte = Auswahlkarte::neu(teil, "Full HD")
                    .erklaerung("1920 × 1080")
                    .bild(Bild::Form(16.0, 9.0, 26.0));
                geklickt = ui.add(karte.an(name == "kartean")).clicked();
            }
            "fortschritt" | "fortschrittgross" => {
                ui.set_width(220.0);
                let balken = Fortschritt::neu(teil, 0.4);
                ui.add(if name == "fortschritt" {
                    balken
                } else {
                    balken.gross()
                });
            }
            "ring" => {
                ui.add(Ring::neu(teil, 0.4));
            }
            "faecher" => {
                // Im Prototyp mittig in einer 200 breiten Karte
                let platz = Rect::from_min_size(ui.max_rect().min, vec2(200.0, 100.0));
                let platz = Rect::from_center_size(platz.center(), vec2(128.0, 100.0));
                let ueberfahren = lage == Ueber || ui.rect_contains_pointer(platz);
                let mut kind = ui.new_child(UiBuilder::new().max_rect(platz));
                let fotos: Vec<_> = self.fotos[..3].iter().map(ganz).collect();
                kind.add(Faecher::neu(teil, &fotos, 128.0, ueberfahren));
            }
            "mini" => {
                ui.set_width(160.0);
                ui.add(KleinesBild::neu("Strand", ganz(&self.fotos[3]), 16.0 / 9.0));
            }
            _ => unreachable!("{name} fehlt auf der Musterseite"),
        }
        if geklickt {
            self.geklickt.push(teil.clone());
        }
    }
}

#[expect(clippy::unwrap_used, reason = "Die Bilder liegen im Projekt")]
fn foto(ctx: &Context, name: &str) -> TextureHandle {
    let pfad = format!(
        "{}/../../docs/design/prototyp/bilder/{name}.jpg",
        env!("CARGO_MANIFEST_DIR")
    );
    // So klein, wie die Vorschaubilder im Programm ankommen
    let bild = image::open(pfad).unwrap().thumbnail(320, 320).into_rgba8();
    let groesse = [bild.width() as usize, bild.height() as usize];
    let bild = egui::ColorImage::from_rgba_unmultiplied(groesse, bild.as_raw());
    ctx.load_texture(name, bild, Default::default())
}

/// Ein Foto, wie es ist, ohne Bearbeitung.
fn ganz(foto: &TextureHandle) -> FertigesBild {
    let foto = SizedTexture::from(foto);
    let alles = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    FertigesBild::neu(foto, Sicht::neu(foto.size, alles))
}
