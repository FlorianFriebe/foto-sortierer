//! Kurze Meldungen, immer nur eine zur Zeit. Wo es passt, mit „Rückgängig“.

use egui::{
    Align, Align2, Area, Context, Id, Order, Pos2, Rect, Role, Sense, Ui, UiBuilder, WidgetInfo,
    accesskit::Live, pos2, vec2,
};
use kern::{
    auswahl::AuswahlId,
    befehl::{Befehl, Hinweis},
    einstellungen::Einstellungen,
    verlauf::Schritt,
    zustand::{Ansicht, StartSchritt, Zustand},
};

use crate::{
    Aussehen,
    ansicht::ordner::karte,
    bewegung::{Takt, Uebergang},
    farben::{Tiefe, durchsichtig, flaeche, rund},
    kennung::{Merkmal, melden},
    schrift::{GRUND, Schnitt},
    symbole::Symbol,
    tasten::Aktion,
    teile::{Bild, Schrift, Stand, fokusring, gefaerbt, taster_mit, vergroessert},
};

/// So lange ist eine Meldung zu sehen (Sekunden).
const SICHTBAR: f64 = 3.2;

/// Was in einer Meldung steht.
#[derive(Clone, Debug, PartialEq)]
pub struct Inhalt {
    pub bild: Bild,
    pub text: String,
    /// lässt sich gleich hier zurücknehmen
    pub ruecknehmbar: bool,
}

fn anzahl(n: usize, eins: &str, viele: &str) -> String {
    format!("{n} {}", if n == 1 { eins } else { viele })
}

fn exportiert(bilder: usize, fehlend: usize, abgebrochen: bool) -> String {
    let kopiert = match bilder {
        0 if abgebrochen => "Abgebrochen, es ist nichts kopiert.".to_owned(),
        0 if fehlend == 1 => {
            return "Das Bild ist noch nicht fertig. Versuch es gleich noch einmal.".into();
        }
        0 => return "Die Bilder sind noch nicht fertig. Versuch es gleich noch einmal.".into(),
        n if abgebrochen => {
            let schon = anzahl(n, "Bild ist", "Bilder sind");
            format!("Abgebrochen, {schon} schon kopiert.")
        }
        n => format!("{} exportiert.", anzahl(n, "Bild", "Bilder")),
    };
    match fehlend {
        0 => kopiert,
        1 => format!("{kopiert} Eins fehlt, es ist noch nicht fertig."),
        n => format!("{kopiert} {n} fehlen, sie sind noch nicht fertig."),
    }
}

fn uebernommen(auswahlen: usize, fotos: usize, rest: bool) -> String {
    let mit = match fotos {
        0 => String::new(),
        n => format!(
            " mit {}",
            anzahl(n, "entschiedenen Foto", "entschiedenen Fotos")
        ),
    };
    let da = match auswahlen {
        0 if fotos == 0 => "Deine Auswahlen waren schon da.".to_owned(),
        0 => {
            let fotos = anzahl(fotos, "entschiedenes Foto", "entschiedene Fotos");
            format!("{fotos} nachgeholt.")
        }
        1 => format!("1 Auswahl{mit} ist übernommen."),
        n => format!("{n} Auswahlen{mit} sind übernommen."),
    };
    if rest {
        format!("{da} Was fehlt, steht auf der Karte.")
    } else {
        da
    }
}

impl Inhalt {
    /// Nennt eine Meldung eine Taste, dann die eingestellte.
    fn neu(hinweis: Hinweis, einstellungen: &Einstellungen) -> Self {
        let haken = Bild::Voll(Symbol::Haken);
        let ordner = Bild::Symbol(Symbol::OrdnerOffen);
        let kopie = Bild::Voll(Symbol::Kopie);
        let schrift = Bild::Symbol(Symbol::Text);
        let warnung = Bild::Voll(Symbol::Warnung);
        let (bild, text, ruecknehmbar) = match hinweis {
            Hinweis::Pausiert(name) => (
                haken,
                format!("„{name}“ ist gemerkt. Du kannst jederzeit weitermachen."),
                false,
            ),
            Hinweis::Umbenannt(name) => (haken, format!("Heißt jetzt „{name}“."), true),
            Hinweis::AuswahlEntfernt(name) => (
                haken,
                format!("„{name}“ ist aus der Liste. Fertige Bilder bleiben."),
                true,
            ),
            Hinweis::OrdnerDabei { name, fotos } => {
                let fotos = anzahl(fotos, "Foto", "Fotos");
                (ordner, format!("„{name}“ ist dabei: {fotos}."), false)
            }
            Hinweis::OrdnerSchonDa(name) => {
                (ordner, format!("„{name}“ ist schon in der Liste."), false)
            }
            Hinweis::OrdnerOhneFotos(name) => {
                (ordner, format!("In „{name}“ sind keine Fotos."), false)
            }
            Hinweis::OrdnerErsetzt {
                name,
                fehlend,
                schon_entschieden,
            } => {
                let mut text = format!("Deine Entscheidungen gelten jetzt in „{name}“.");
                if fehlend > 0 {
                    let fotos = anzahl(
                        fehlend,
                        "entschiedenes Foto fehlt",
                        "entschiedene Fotos fehlen",
                    );
                    let was = if fehlend == 1 {
                        "seine Entscheidung bleibt"
                    } else {
                        "ihre Entscheidungen bleiben"
                    };
                    text += &format!(" {fotos} dort, {was} gemerkt.");
                }
                if schon_entschieden > 0 {
                    let fotos = anzahl(schon_entschieden, "Foto war", "Fotos waren");
                    text += &format!(" {fotos} dort schon entschieden, dabei bleibt es.");
                }
                (ordner, text, true)
            }
            Hinweis::OrdnerUmgestellt(name) => (
                ordner,
                format!("„{name}“ steht jetzt anstelle des fehlenden Ordners."),
                true,
            ),
            Hinweis::OrdnerPasstNicht(name) => (
                ordner,
                format!(
                    "In „{name}“ ist kein Foto, das du schon entschieden hast. Es bleibt alles, wie es war."
                ),
                false,
            ),
            Hinweis::OrdnerAusListe(name) => (
                ordner,
                format!("„{name}“ ist aus der Liste. Die Fotos bleiben, wo sie sind."),
                false,
            ),
            Hinweis::KeineFotos => (
                Bild::Symbol(Symbol::Bild),
                "Hier gibt es noch keine Fotos.".into(),
                false,
            ),
            Hinweis::DiashowLeer => (
                Bild::Symbol(Symbol::Bild),
                "Für die Diashow ist kein passendes Bild dabei.".into(),
                false,
            ),
            Hinweis::ZielordnerFehlt => (
                Bild::Symbol(Symbol::OrdnerOffen),
                "Wähl zuerst, wohin die fertigen Bilder sollen.".into(),
                false,
            ),
            Hinweis::NichtsZuExportieren => (
                Bild::Symbol(Symbol::Bild),
                "Hier ist noch kein Bild behalten.".into(),
                false,
            ),
            Hinweis::FotoNichtDa => (
                Bild::Symbol(Symbol::Bild),
                "Dieses Foto ist gerade nicht da.".into(),
                false,
            ),
            Hinweis::Vollansicht => (
                Bild::Symbol(Symbol::Vollansicht),
                match Aktion::Vollansicht.im_satz(einstellungen) {
                    Some(taste) => format!("Nur dein Foto. Esc oder {taste} bringt dich zurück."),
                    None => "Nur dein Foto. Esc bringt dich zurück.".into(),
                },
                false,
            ),
            Hinweis::ZielErreicht(ziel) => (
                haken,
                format!(
                    "Ziel erreicht: {}. Du kannst weiter aussuchen oder sie ansehen.",
                    anzahl(ziel as usize, "Bild", "Bilder")
                ),
                false,
            ),
            Hinweis::WeiterMitOrdner(name) => (ordner, format!("Weiter mit „{name}“"), false),
            Hinweis::NichtsRueckgaengig => (
                Bild::Symbol(Symbol::Rueckgaengig),
                "Es gibt nichts zurückzunehmen.".into(),
                false,
            ),
            Hinweis::WiederDa(1) => (haken, "Wieder da.".into(), false),
            Hinweis::WiederDa(n) => (
                haken,
                format!("{} wieder da.", anzahl(n, "Bild ist", "Bilder sind")),
                false,
            ),
            Hinweis::WiederOffen(0) => {
                (haken, "In diesem Ordner gibt es keine Neins.".into(), false)
            }
            Hinweis::WiederOffen(n) => {
                let fotos = anzahl(n, "Foto ist", "Fotos sind");
                (haken, format!("{fotos} wieder offen."), true)
            }
            Hinweis::VonVorn(name) => (haken, format!("„{name}“ beginnt von vorn."), true),
            Hinweis::Entfernt(1) => (haken, "Entfernt.".into(), true),
            Hinweis::Entfernt(n) => (haken, format!("{n} Bilder entfernt."), true),
            Hinweis::Exportiert {
                bilder,
                fehlend,
                abgebrochen,
            } => {
                let zeichen = if bilder == 0 {
                    Bild::Symbol(Symbol::Bild)
                } else {
                    haken
                };
                (zeichen, exportiert(bilder, fehlend, abgebrochen), false)
            }
            Hinweis::ExportGescheitert { grund, bilder } => {
                let text = match bilder {
                    0 => grund,
                    n => {
                        let schon = anzahl(n, "Bild ist", "Bilder sind");
                        format!("{grund} {schon} schon kopiert.")
                    }
                };
                (Bild::Symbol(Symbol::Warnung), text, false)
            }
            Hinweis::Uebertragen(n) => {
                let fotos = anzahl(n, "ähnliches Foto", "ähnliche Fotos");
                (kopie, format!("Übertragen auf {fotos}."), true)
            }
            Hinweis::LichtFuerOrdner { fotos, ordner } => {
                let fotos = anzahl(fotos, "weiteres Foto", "weitere Fotos");
                let text = format!("Licht und Farbe gelten jetzt für {fotos} in „{ordner}“.");
                (kopie, text, true)
            }
            Hinweis::KeineAehnlichen => (
                Bild::Symbol(Symbol::Serie),
                "Zu diesem Foto gibt es keine ähnlichen.".into(),
                false,
            ),
            Hinweis::Automatisch(an) => (
                Bild::Symbol(Symbol::Zauberstab),
                if an {
                    "Automatisch verbessert"
                } else {
                    "Wieder wie das Original"
                }
                .into(),
                false,
            ),
            Hinweis::KeinHorizont => (
                Bild::Symbol(Symbol::Linie),
                match Aktion::HorizontZeichnen.im_satz(einstellungen) {
                    Some(taste) => {
                        format!("Kein Horizont gefunden. Mit {taste} zeichnest du ihn selbst.")
                    }
                    None => "Kein Horizont gefunden. Du kannst ihn selbst zeichnen.".into(),
                },
                false,
            ),
            Hinweis::HorizontZeichnen => (
                Bild::Symbol(Symbol::Linie),
                "Zieh eine Linie entlang des Horizonts oder einer Hauskante.".into(),
                false,
            ),
            Hinweis::Begradigt(zehntel) => {
                let (grad, rest) = (zehntel / 10, zehntel % 10);
                let text = format!("Gerade ausgerichtet, um {grad},{rest}° gedreht.");
                (haken, text, true)
            }
            Hinweis::SchonGerade => (haken, "Das Foto ist schon gerade.".into(), false),
            Hinweis::Gemerkt(name) => (haken, format!("„{name}“ ist gemerkt."), false),
            Hinweis::StilUebernommen(name) => {
                (schrift, format!("Stil „{name}“ übernommen."), false)
            }
            Hinweis::StilUmbenannt(name) => (schrift, format!("Er heißt jetzt „{name}“."), false),
            Hinweis::StilEntfernt(name) => (schrift, format!("„{name}“ ist gelöscht."), false),
            Hinweis::StilAusgegeben(name) => (
                schrift,
                format!("„{name}“ liegt jetzt als Datei da."),
                false,
            ),
            Hinweis::OrdnerStil {
                ordner,
                eigener: true,
            } => {
                let text = format!("Dieser Stil gilt jetzt nur für „{ordner}“.");
                (schrift, text, false)
            }
            Hinweis::OrdnerStil { ordner, .. } => {
                let text = format!("„{ordner}“ hat wieder denselben Stil wie die anderen Ordner.");
                (schrift, text, false)
            }
            Hinweis::RahmenEntfernt(name) => (
                Bild::Symbol(Symbol::Rahmen),
                format!("„{name}“ ist entfernt."),
                false,
            ),
            Hinweis::FormUngueltig => (
                Bild::Symbol(Symbol::Zuschnitt),
                "Dieses Format geht nicht. Höchstens 10 zu 1.".into(),
                false,
            ),
            Hinweis::Uebernommen {
                auswahlen,
                fotos,
                rest,
            } => (haken, uebernommen(auswahlen, fotos, rest), false),
            Hinweis::VorgaengerAusgeblendet => (
                ordner,
                "Ausgeblendet. Im Bilderrahmen-Swiper bleibt alles, wie es ist.".into(),
                true,
            ),
            Hinweis::Fehler(text) => (warnung, text, false),
            Hinweis::NochNichtGebaut(was) => (
                Bild::Symbol(Symbol::Info),
                format!("{was}: kommt im fertigen Programm."),
                false,
            ),
        };
        Self {
            bild,
            text,
            ruecknehmbar,
        }
    }
}

/// Zu welchem Verlaufsschritt ein „Rückgängig“-Knopf in der Meldung gehört.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Quelle {
    StartUmbenannt,
    StartEntfernt,
    StartErsetzt,
    VorgaengerAusgeblendet,
    OrdnerZurueck,
    Entfernt,
    Uebertragen,
    Begradigt,
}

impl Quelle {
    fn von(hinweis: &Hinweis) -> Option<Self> {
        match hinweis {
            Hinweis::Umbenannt(_) => Some(Self::StartUmbenannt),
            Hinweis::AuswahlEntfernt(_) => Some(Self::StartEntfernt),
            Hinweis::OrdnerErsetzt { .. } | Hinweis::OrdnerUmgestellt(_) => {
                Some(Self::StartErsetzt)
            }
            Hinweis::VorgaengerAusgeblendet => Some(Self::VorgaengerAusgeblendet),
            Hinweis::WiederOffen(n) if *n > 0 => Some(Self::OrdnerZurueck),
            Hinweis::VonVorn(_) => Some(Self::OrdnerZurueck),
            Hinweis::Entfernt(_) => Some(Self::Entfernt),
            Hinweis::Uebertragen(_) | Hinweis::LichtFuerOrdner { .. } => Some(Self::Uebertragen),
            Hinweis::Begradigt(_) => Some(Self::Begradigt),
            _ => None,
        }
    }

    fn schritte(self, z: &Zustand) -> usize {
        match self {
            Self::StartUmbenannt
            | Self::StartEntfernt
            | Self::StartErsetzt
            | Self::VorgaengerAusgeblendet => z.start_verlauf.len(),
            Self::OrdnerZurueck | Self::Entfernt | Self::Uebertragen | Self::Begradigt => {
                z.aktiv().map_or(0, |a| a.verlauf.len())
            }
        }
    }

    /// Nimmt `Befehl::Rueckgaengig` in dieser Ansicht genau diesen Schritt zurück?
    fn passt(self, z: &Zustand, auswahl: Option<&AuswahlId>, schritte: usize) -> bool {
        match self {
            Self::StartUmbenannt => {
                z.ansicht == Ansicht::Start
                    && z.start_verlauf.len() == schritte
                    && matches!(z.start_verlauf.last(), Some(StartSchritt::Umbenannt { .. }))
            }
            Self::StartEntfernt => {
                z.ansicht == Ansicht::Start
                    && z.start_verlauf.len() == schritte
                    && matches!(z.start_verlauf.last(), Some(StartSchritt::Entfernt { .. }))
            }
            Self::StartErsetzt => {
                z.ansicht == Ansicht::Start
                    && z.start_verlauf.len() == schritte
                    && matches!(z.start_verlauf.last(), Some(StartSchritt::OrdnerErsetzt(_)))
            }
            Self::VorgaengerAusgeblendet => {
                let letzter = z.start_verlauf.last();
                z.ansicht == Ansicht::Start
                    && z.start_verlauf.len() == schritte
                    && matches!(letzter, Some(StartSchritt::VorgaengerAusgeblendet(_)))
            }
            Self::OrdnerZurueck => {
                matches!(z.ansicht, Ansicht::Ordner | Ansicht::Aussuchen)
                    && z.vergleich.is_none()
                    && z.aktiv().is_some_and(|a| {
                        Some(&a.id) == auswahl
                            && a.verlauf.len() == schritte
                            && matches!(a.verlauf.last(), Some(Schritt::OrdnerZurueck { .. }))
                    })
            }
            Self::Entfernt => {
                matches!(z.ansicht, Ansicht::Ansehen | Ansicht::Aussuchen)
                    && z.vergleich.is_none()
                    && z.aktiv().is_some_and(|a| {
                        Some(&a.id) == auswahl
                            && a.verlauf.len() == schritte
                            && matches!(a.verlauf.last(), Some(Schritt::Entfernt { .. }))
                    })
            }
            Self::Uebertragen => {
                z.ansicht == Ansicht::Aussuchen
                    && z.vergleich.is_none()
                    && z.aktiv().is_some_and(|a| {
                        Some(&a.id) == auswahl
                            && a.verlauf.len() == schritte
                            && matches!(a.verlauf.last(), Some(Schritt::Uebertragen { .. }))
                    })
            }
            Self::Begradigt => {
                z.ansicht == Ansicht::Aussuchen
                    && z.vergleich.is_none()
                    && z.aktiv().is_some_and(|a| {
                        Some(&a.id) == auswahl
                            && a.verlauf.len() == schritte
                            && matches!(a.verlauf.last(), Some(Schritt::Begradigt { .. }))
                    })
            }
        }
    }
}

#[derive(Clone, Debug)]
struct Wartend {
    hinweis: Hinweis,
    quelle: Option<Quelle>,
}

#[derive(Clone, Debug)]
struct Gezeigt {
    inhalt: Inhalt,
    quelle: Option<Quelle>,
    auswahl: Option<AuswahlId>,
    beginn: f64,
    ende: f64,
    /// Schritte im Verlauf, als sie kam. Danach nähme „Rückgängig“ etwas anderes zurück.
    schritte: usize,
}

/// Die Meldung, die gerade zu sehen ist, und was im selben Augenblick noch dazukam.
#[derive(Clone, Debug, Default)]
pub struct Meldungen {
    gezeigt: Option<Gezeigt>,
    wartend: Vec<Wartend>,
    /// Was am Zielordner hakt, und seit wann es zu sehen ist. Steht da, bis es behoben ist.
    dauerhaft: Option<(String, f64)>,
}

impl Meldungen {
    /// Eine neue Meldung löst die alte ab. Mehrere aus demselben Handgriff kommen nacheinander.
    pub fn neu(&mut self, hinweise: Vec<Hinweis>) {
        if !hinweise.is_empty() {
            self.gezeigt = None;
            self.wartend = hinweise
                .into_iter()
                .map(|h| Wartend {
                    quelle: Quelle::von(&h),
                    hinweis: h,
                })
                .collect();
        }
    }

    pub fn ist_leer(&self) -> bool {
        self.gezeigt.is_none() && self.wartend.is_empty()
    }

    /// Zeichnet die Meldung über allem anderen.
    pub(crate) fn zeigen(&mut self, ctx: &Context, z: &Zustand, befehle: &mut Vec<Befehl>) {
        let jetzt = ctx.input(|i| i.time);
        let takt = Aussehen::von(ctx).takt;
        let aus = takt.dauer(Uebergang::MeldungAus);
        if self.gezeigt.as_ref().is_some_and(|g| jetzt >= g.ende + aus) {
            self.gezeigt = None;
        }
        if self.gezeigt.is_none() && !self.wartend.is_empty() {
            let naechste = self.wartend.remove(0);
            let schritte = naechste.quelle.map_or(0, |q| q.schritte(z));
            self.gezeigt = Some(Gezeigt {
                inhalt: Inhalt::neu(naechste.hinweis, &z.einstellungen),
                quelle: naechste.quelle,
                auswahl: z.aktiv().map(|a| a.id.clone()),
                beginn: jetzt,
                ende: jetzt + SICHTBAR,
                schritte,
            });
        }
        let stoerung = stoerung(ctx, z);
        if let (Some((grund, _)), Some(g)) = (&stoerung, &self.gezeigt)
            && g.inhalt.text == *grund
        {
            // Dasselbe steht gleich dauerhaft da
            self.gezeigt = None;
        }
        let Some(g) = &mut self.gezeigt else {
            return self.dauerhaft_zeigen(ctx, z, stoerung.map(|(_, text)| text), befehle);
        };
        self.dauerhaft = None;
        let ruecknehmbar = g.inhalt.ruecknehmbar
            && g.quelle
                .is_some_and(|q| q.passt(z, g.auswahl.as_ref(), g.schritte));
        let knopf = ruecknehmbar.then_some(("meldung:undo", "Rückgängig"));
        let (maus, zurueck) = zeichnen(ctx, g, knopf, ort(ctx, z), jetzt, &takt);
        if maus && jetzt < g.ende {
            // Wer mit der Maus darauf steht, liest noch
            g.ende = g.ende.max(jetzt + 1.0);
        }
        if zurueck {
            befehle.push(Befehl::Rueckgaengig);
            self.gezeigt = None;
            ctx.request_repaint();
            return;
        }
        let ein = takt.dauer(Uebergang::MeldungEin);
        let ruht = jetzt >= g.beginn + ein && jetzt < g.ende;
        if ruht {
            ctx.request_repaint_after_secs((g.ende - jetzt) as f32);
        } else {
            ctx.request_repaint();
        }
    }
}

impl Meldungen {
    /// Ist sonst nichts zu sagen, steht hier, warum gerade keine fertigen Bilder entstehen.
    fn dauerhaft_zeigen(
        &mut self,
        ctx: &Context,
        z: &Zustand,
        text: Option<String>,
        befehle: &mut Vec<Befehl>,
    ) {
        let Some(text) = text else {
            self.dauerhaft = None;
            return;
        };
        let Aussehen { takt, .. } = Aussehen::von(ctx);
        let jetzt = ctx.input(|i| i.time);
        let seit = self.dauerhaft.take().filter(|(alt, _)| *alt == text);
        let beginn = seit.map_or(jetzt, |(_, beginn)| beginn);
        let g = Gezeigt {
            inhalt: Inhalt {
                bild: Bild::Voll(Symbol::Warnung),
                text: text.clone(),
                ruecknehmbar: false,
            },
            quelle: None,
            auswahl: None,
            beginn,
            ende: f64::INFINITY,
            schritte: 0,
        };
        let knopf = Some(("meldung:nochmal", "Noch einmal"));
        let (_, nochmal) = zeichnen(ctx, &g, knopf, ort(ctx, z), jetzt, &takt);
        if nochmal {
            befehle.push(Befehl::NochEinmalAblegen);
            ctx.request_repaint();
            return;
        }
        if jetzt < beginn + takt.dauer(Uebergang::MeldungEin) {
            ctx.request_repaint();
        }
        self.dauerhaft = Some((text, beginn));
    }
}

/// Warum gerade nichts in den Zielordner kommt, dazu der Text der Meldung. Auf der Startseite steht
/// davor, um welche Auswahl es geht. Im Reiter „Ablage“ steht es schon beim Zielordner.
fn stoerung(ctx: &Context, z: &Zustand) -> Option<(String, String)> {
    let (auswahl, grund) = z.ziel_stoerung()?;
    let text = match z.ansicht {
        Ansicht::Ordner if karte::zeigt_ablage(ctx) => return None,
        _ if z.ansehen.diashow => return None,
        Ansicht::Start => format!("„{}“: {grund}", auswahl.name),
        _ => grund.to_owned(),
    };
    Some((grund.to_owned(), text))
}

/// Welche Stelle der Meldung wo liegt. Über dem Foto steht sie oben, sonst unten, wo sie nichts
/// verdeckt.
fn ort(ctx: &Context, z: &Zustand) -> (Align2, Pos2) {
    const UEBER_LEISTE: f32 = 98.0;
    let fenster = ctx.content_rect();
    let mitte = fenster.center().x;
    let unten = |x, rand| (Align2::CENTER_BOTTOM, pos2(x, fenster.bottom() - rand));
    // Beim Exportieren liegt auch auf den anderen Seiten unten eine Leiste.
    let rand = if z.export.is_some() {
        UEBER_LEISTE
    } else {
        24.0
    };
    match z.ansicht {
        Ansicht::Aussuchen => (Align2::CENTER_TOP, pos2(mitte, fenster.top() + 70.0)),
        Ansicht::Ordner => unten(mitte - 206.0, rand),
        Ansicht::Ansehen => unten(mitte, UEBER_LEISTE),
        Ansicht::Start => unten(mitte, rand),
    }
}

/// Gibt zurück, ob die Maus darauf steht und ob der Knopf gedrückt wurde. `knopf` ist Kennung und Text.
fn zeichnen(
    ctx: &Context,
    g: &Gezeigt,
    knopf: Option<(&str, &str)>,
    ort: (Align2, Pos2),
    jetzt: f64,
    takt: &Takt,
) -> (bool, bool) {
    const SYMBOL: f32 = 20.0;
    const LUFT: f32 = 10.0;
    let anteil = |von: f64, dauer: f64| {
        if dauer > 0.0 {
            ((jetzt - von) / dauer).clamp(0.0, 1.0) as f32
        } else if jetzt >= von {
            1.0
        } else {
            0.0
        }
    };
    let ein = anteil(g.beginn, takt.dauer(Uebergang::MeldungEin));
    let ein = Uebergang::MeldungEin.kurve(takt.feder).wert(ein);
    let aus = anteil(g.ende, takt.dauer(Uebergang::MeldungAus));
    let deckkraft = (ein * (1.0 - aus)).clamp(0.0, 1.0);

    // Neben der Karte ist weniger Platz: Eine lange Meldung bricht um, statt auf ihr zu liegen.
    let (seite, stelle) = ort;
    let fenster = ctx.content_rect();
    let neben = (stelle.x - fenster.left()).min(fenster.right() - stelle.x);
    let breite = 2.0 * neben - 40.0;
    let antwort = Area::new(Id::unique(("meldung", g.beginn.to_bits())))
        .order(Order::Foreground)
        .pivot(seite)
        .fixed_pos(stelle)
        .show(ctx, |ui| {
            let f = Aussehen::von(ctx).farben;
            ui.set_opacity(deckkraft);
            let schrift = Schrift::neu(GRUND, Schnitt::Mittel, f.grund);
            let stark = Schrift::neu(GRUND, Schnitt::Halbfett, f.grund);
            let weit = knopf.map_or(0.0, |(_, text)| stark.breite(ui, text) + 24.0);
            let rand = if knopf.is_some() { 8.0 } else { 18.0 };
            let neben = 14.0 + SYMBOL + LUFT + rand + knopf.map_or(0.0, |_| weit + LUFT);
            let satz = schrift.zeilen(ui, &g.inhalt.text, breite - neben, 4);
            let groesse = satz.size();
            let ganz = vec2(neben + groesse.x, groesse.y + 22.0);
            let (_, lage) = ui.allocate_space(ganz);
            let form = lage.translate(vec2(0.0, -24.0 * (1.0 - ein)));
            let kind = &mut ui.new_child(UiBuilder::new().max_rect(form));
            let ueber = ui.interact(lage, Id::unique("meldung::flaeche"), Sense::hover());
            ueber.widget_info(|| WidgetInfo::labeled(Role::Status, true, &g.inhalt.text));
            ctx.accesskit_node_builder(ueber.id, |knoten| knoten.set_live(Live::Polite));
            let faktor = 0.8 + 0.2 * ein;
            let gedrueckt = vergroessert(kind, form.center(), faktor, |ui: &mut Ui| {
                let maler = ui.painter();
                flaeche(maler, form, 18.0, f.text, Tiefe::Schwebend, &f);
                melden(ctx, || {
                    Merkmal::neu("toast bar", form).grund(f.text).ecken(18.0)
                });
                let bild = pos2(form.left() + 14.0 + SYMBOL / 2.0, form.center().y);
                g.inhalt.bild.zeichnen(ui, maler, bild, SYMBOL, f.grund);
                let text = pos2(bild.x + SYMBOL / 2.0 + LUFT, form.top() + 11.0);
                schrift.setzen(ui, maler, text, satz, &g.inhalt.text);
                let Some((teil, wort)) = knopf else {
                    return false;
                };
                let platz = Rect::from_center_size(
                    pos2(form.right() - rand - weit / 2.0, form.center().y),
                    vec2(weit, 30.0),
                );
                let info = WidgetInfo::labeled(Role::Button, true, wort);
                let id = Id::unique(("meldung::knopf", teil));
                let antwort = taster_mit(ui, id, teil, platz, Sense::click(), info);
                let stand = Stand::von(ctx, &antwort);
                let grund = if stand.ueberfahren { 0.3 } else { 0.18 };
                let grund = gefaerbt(ctx, id, durchsichtig(f.grund, grund));
                maler.rect_filled(platz, rund(10.0), grund);
                stark.schreiben(ui, maler, platz, Align::Center, wort);
                if stand.tastatur {
                    fokusring(ui, platz, 10.0, 2.0);
                }
                antwort.clicked()
            });
            let maus = ctx
                .pointer_hover_pos()
                .is_some_and(|ort| lage.contains(ort));
            (maus, gedrueckt)
        });
    antwort.inner
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inhalt(hinweis: Hinweis) -> Inhalt {
        Inhalt::neu(hinweis, &Einstellungen::default())
    }

    /// Wortlaut und Symbol wie `rfweg` im Prototyp.
    #[test]
    fn entfernter_rahmen_wird_gemeldet() {
        let ist = inhalt(Hinweis::RahmenEntfernt("Flur".into()));
        let erwartet = Inhalt {
            bild: Bild::Symbol(Symbol::Rahmen),
            text: "„Flur“ ist entfernt.".into(),
            ruecknehmbar: false,
        };
        assert_eq!(ist, erwartet);
    }

    #[test]
    fn uebernahme_sagt_was_dazukam() {
        assert_eq!(
            uebernommen(2, 31, true),
            "2 Auswahlen mit 31 entschiedenen Fotos sind übernommen. Was fehlt, steht auf der Karte."
        );
        assert_eq!(uebernommen(1, 0, false), "1 Auswahl ist übernommen.");
        assert_eq!(uebernommen(0, 0, false), "Deine Auswahlen waren schon da.");
        assert_eq!(uebernommen(0, 1, false), "1 entschiedenes Foto nachgeholt.");
    }

    #[test]
    fn export_sagt_was_angekommen_ist() {
        let text = |bilder, fehlend, abgebrochen| {
            inhalt(Hinweis::Exportiert {
                bilder,
                fehlend,
                abgebrochen,
            })
            .text
        };
        assert_eq!(text(1, 0, false), "1 Bild exportiert.");
        assert_eq!(
            text(12, 2, false),
            "12 Bilder exportiert. 2 fehlen, sie sind noch nicht fertig."
        );
        assert_eq!(
            text(0, 3, false),
            "Die Bilder sind noch nicht fertig. Versuch es gleich noch einmal."
        );
        assert_eq!(text(0, 0, true), "Abgebrochen, es ist nichts kopiert.");
        assert_eq!(text(1, 0, true), "Abgebrochen, 1 Bild ist schon kopiert.");
        let voll = Hinweis::ExportGescheitert {
            grund: "In E: ist kein Platz mehr.".into(),
            bilder: 2,
        };
        assert_eq!(
            inhalt(voll).text,
            "In E: ist kein Platz mehr. 2 Bilder sind schon kopiert."
        );
    }
}
