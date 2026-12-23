//! Kennungen der Bauteile: für Vorleseprogramme und für den Vergleich mit der Vorlage.

use egui::{Color32, Context, Id, Rect, Response, emath::TSTransform};

use crate::schrift::Schnitt;

/// Was ein Bauteil von sich zeigt. Verglichen wird es mit docs/design/zustaende.
#[derive(Clone, Debug, PartialEq)]
pub struct Merkmal {
    /// Kennung aus der Vorlage, zum Beispiel `ja` oder `pop:farbe_tf`
    pub teil: String,
    pub lage: Rect,
    pub grund: Option<Color32>,
    pub ecken: Option<f32>,
    pub text: Option<Schriftzug>,
}

/// Ein gezeichneter Text mit seiner Schrift.
#[derive(Clone, Debug, PartialEq)]
pub struct Schriftzug {
    pub text: String,
    pub groesse: f32,
    pub schnitt: Schnitt,
    pub farbe: Color32,
}

impl Merkmal {
    pub fn neu(teil: impl Into<String>, lage: Rect) -> Self {
        Self {
            teil: teil.into(),
            lage,
            grund: None,
            ecken: None,
            text: None,
        }
    }

    pub fn grund(mut self, farbe: Color32) -> Self {
        self.grund = Some(farbe);
        self
    }

    pub fn ecken(mut self, ecken: f32) -> Self {
        self.ecken = Some(ecken);
        self
    }

    pub fn text(mut self, text: &str, groesse: f32, schnitt: Schnitt, farbe: Color32) -> Self {
        self.text = Some(Schriftzug {
            text: text.to_owned(),
            groesse,
            schnitt,
            farbe,
        });
        self
    }
}

/// Gibt einem Bauteil seine Kennung und den Namen, den Vorleseprogramme sagen.
/// Nach `Response::widget_info` aufrufen, das die Art des Bauteils festlegt.
pub fn kennung(ctx: &Context, antwort: &Response, teil: &str, name: &str) {
    ctx.accesskit_node_builder(antwort.id, |knoten| {
        knoten.set_author_id(teil);
        knoten.set_label(name);
    });
}

#[derive(Clone, Default)]
struct Aufzeichnung {
    an: bool,
    durchlauf: u64,
    merkmale: Vec<Merkmal>,
}

fn platz() -> Id {
    Id::unique("oberflaeche::aufzeichnung")
}

/// Ab jetzt merken sich alle Bauteile, wo und wie sie gezeichnet sind. Nur für Prüfungen.
pub fn aufzeichnen(ctx: &Context) {
    ctx.data_mut(|daten| {
        daten.get_temp_mut_or_default::<Aufzeichnung>(platz()).an = true;
    });
}

/// Meldet ein gezeichnetes Bauteil. Ohne [`aufzeichnen`] wird `merkmal` nicht gerechnet.
/// Auch melden, was gerade aus dem Blick gescrollt ist: Die Vorlage enthält es.
pub fn melden(ctx: &Context, merkmal: impl FnOnce() -> Merkmal) {
    if !ctx.data_mut(|daten| daten.get_temp_mut_or_default::<Aufzeichnung>(platz()).an) {
        return;
    }
    let durchlauf = ctx.cumulative_pass_nr();
    let merkmal = merkmal();
    ctx.data_mut(|daten| {
        let stand = daten.get_temp_mut_or_default::<Aufzeichnung>(platz());
        if stand.durchlauf != durchlauf {
            stand.durchlauf = durchlauf;
            stand.merkmale.clear();
        }
        stand.merkmale.push(merkmal);
    });
}

/// Stelle in der Aufzeichnung, für [`verwandeln`].
pub(crate) fn stelle(ctx: &Context) -> usize {
    ctx.data_mut(|daten| {
        let stand = daten.get_temp_mut_or_default::<Aufzeichnung>(platz());
        stand.merkmale.len()
    })
}

/// Rechnet alles, was seit `ab` gemeldet ist, auf die Lage um, in der es gezeichnet wird.
pub(crate) fn verwandeln(ctx: &Context, ab: usize, form: TSTransform) {
    ctx.data_mut(|daten| {
        let stand = daten.get_temp_mut_or_default::<Aufzeichnung>(platz());
        for merkmal in stand.merkmale.iter_mut().skip(ab) {
            merkmal.lage = form * merkmal.lage;
        }
    });
}

/// Alle Bauteile des letzten Bildes.
pub fn aufgezeichnet(ctx: &Context) -> Vec<Merkmal> {
    let durchlauf = ctx.cumulative_pass_nr();
    ctx.data_mut(|daten| {
        let stand = daten.get_temp_mut_or_default::<Aufzeichnung>(platz());
        // Hat das letzte Bild nichts gemeldet, steht hier noch ein älteres
        if stand.durchlauf + 1 < durchlauf {
            return Vec::new();
        }
        stand.merkmale.clone()
    })
}
