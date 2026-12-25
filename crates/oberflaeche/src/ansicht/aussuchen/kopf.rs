//! Zähler in der Kopfzeile (B27), auch über dem Vergleich.
//!
//! Vorn liegen die letzten drei behaltenen Bilder als Stapel, dahinter stehen Anzahl und Zielmenge.

use egui::{
    Color32, Context, Id, Rect, Role, Sense, Shape, Stroke, Ui, UiBuilder, WidgetInfo, emath::Rot2,
    epaint::RectShape, pos2, vec2,
};
use kern::{
    auswahl::{Auswahl, AuswahlId, Entscheidung, FotoId, Phase},
    befehl::Befehl,
    kontrolle::noch_zuzuschneiden,
    verlauf::Schritt,
    zustand::{Ansicht, Zustand},
};

use crate::{
    Aussehen,
    ansicht::Blatt,
    bewegung::{Bewegung, Uebergang, bewegt},
    farben::{Farben, Tiefe, flaeche, rund},
    kennung::{Merkmal, melden},
    rahmen::ENG,
    schrift::Schnitt,
    tasten::Aktion,
    teile::{
        FertigesBild, Ring, Schrift, Stand, fertig, fokusring, gefaerbt, gerundet, mit_hinweis,
        taster_mit, vergroessert,
    },
};

const HOEHE: f32 = 44.0;
/// Rand links und rechts, Abstand zwischen Stapel, Zahl und Ring
const LINKS: f32 = 10.0;
const RECHTS: f32 = 14.0;
const LUECKE: f32 = 8.0;
/// Platz für den Stapel und darin für ein Bild
const STAPEL: egui::Vec2 = vec2(44.0, 30.0);
const BILD: egui::Vec2 = vec2(36.0, 24.0);
/// So viele Bilder liegen höchstens im Stapel.
const BILDER: usize = 3;
/// Weiter zurück sucht der Stapel nicht im Verlauf.
const ZURUECK: usize = 500;
const RING: f32 = 24.0;
/// So lange freut sich der Ring über die erreichte Zielmenge (Millisekunden).
const FREUDE: f32 = 600.0;

/// Woran zu erkennen ist, dass gerade etwas dazukam.
#[derive(Clone)]
struct Merk {
    auswahl: AuswahlId,
    ja: usize,
    ziel: Option<u32>,
    oben: Option<FotoId>,
    /// Größe des obersten Bildes
    gelandet: Bewegung<f32>,
    erreicht: Option<f64>,
}

/// Platz: in der Kopfzeile rechts, von rechts nach links.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let z = blatt.z;
    let Some(auswahl) = z.aktiv() else {
        return;
    };
    let ctx = ui.ctx().clone();
    let farben = Aussehen::von(&ctx).farben;
    let behalten: Vec<&FotoId> = z
        .fotos(auswahl)
        .into_iter()
        .map(|f| &f.id)
        .filter(|id| auswahl.entscheidung(id) == Some(Entscheidung::Ja))
        .collect();
    let stapel = oberste(auswahl, &behalten);
    let breit = ctx.content_rect().width() >= ENG;
    // Im zweiten Durchgang zählt er, wie viele davon schon zugeschnitten sind
    let zweiter = auswahl.phase == Phase::Zuschneiden;
    let (anzahl, von) = if zweiter {
        let rest = noch_zuzuschneiden(z, auswahl);
        (behalten.len() - rest, Some(behalten.len() as u32))
    } else {
        (behalten.len(), auswahl.ziel)
    };
    let (landung, freude) = neues(&ctx, auswahl, (anzahl, von), stapel.last());
    let zahl = anzahl.to_string();
    let ziel = von.map(|ziel| format!("von {ziel}"));
    let gross = Schrift::neu(16.0, Schnitt::Halbfett, farben.text);
    let klein = Schrift::neu(
        if breit { 14.0 } else { 13.0 },
        Schnitt::Mittel,
        farben.text,
    );
    let satz_zahl = gross.zeile(ui, &zahl, f32::INFINITY);
    let satz_ziel = ziel
        .as_ref()
        .map(|ziel| klein.zeile(ui, &format!(" {ziel}"), f32::INFINITY));
    let text = satz_zahl.size().x + satz_ziel.as_ref().map_or(0.0, |s| s.size().x);
    let ring = von.filter(|_| breit);
    let platz_ring = ring.map_or(0.0, |_| LUECKE + RING);
    let breite = LINKS + STAPEL.x + LUECKE + text + platz_ring + RECHTS;

    let (_, lage) = ui.allocate_space(vec2(breite, HOEHE));
    let name = match &ziel {
        Some(ziel) if zweiter => format!("{zahl} {ziel} zugeschnitten, ansehen"),
        Some(ziel) => format!("{zahl} {ziel} behalten, ansehen"),
        None => format!("{zahl} behalten, ansehen"),
    };
    let info = WidgetInfo::labeled(Role::Button, ui.is_enabled(), name);
    // Dieselbe Kennung hat auch der Schritt „Ansehen“
    let id = Id::unique("aussuchen::zaehler");
    let antwort = taster_mit(ui, id, "go:ansehen", lage, Sense::click(), info);
    let stand = Stand::von(&ctx, &antwort);
    let platz = Rect::from_min_size(
        pos2(lage.left() + LINKS, lage.center().y - STAPEL.y / 2.0),
        STAPEL,
    );
    // Dorthin fliegt das nächste Ja
    blatt.fluege.merken("stapel", platz);

    let (ecken, faktor) = if stand.gedrueckt {
        (24.0, 0.96)
    } else {
        (18.0, 1.0)
    };
    let grund = if stand.ueberfahren {
        farben.hoch
    } else {
        farben.flaeche
    };
    let ecken_jetzt = gerundet(&ctx, id, ecken);
    let grund_jetzt = gefaerbt(&ctx, id, grund);
    let faktor = bewegt(&ctx, id.with("groesse"), faktor, Uebergang::Druecken);
    let ueber = if stand.ueberfahren { 1.0 } else { 0.0 };
    let offen = bewegt(&ctx, id.with("offen"), ueber, Uebergang::FotoLage);
    vergroessert(&mut *ui, lage.center(), faktor, |ui: &mut Ui| {
        let maler = ui.painter();
        let tiefe = Tiefe::Schwebend;
        flaeche(maler, lage, ecken_jetzt, grund_jetzt, tiefe, &farben);
        melden(&ctx, || {
            Merkmal::neu("go:ansehen", lage).grund(grund).ecken(ecken)
        });
        if stapel.is_empty() {
            leer(ui, platz, &farben);
        }
        for (i, foto) in stapel.iter().enumerate() {
            let stelle = i as f32 + 1.0 - stapel.len() as f32;
            let mal = if stelle == 0.0 { landung } else { 1.0 };
            bild(ui, blatt, foto, platz, (stelle, offen, mal), &farben);
        }

        let links = platz.right() + LUECKE;
        let oben = lage.center().y - satz_zahl.size().y / 2.0;
        let breite_zahl = satz_zahl.size().x;
        if let (Some(satz), Some(ziel)) = (satz_ziel, &ziel) {
            // Beide stehen auf derselben Grundlinie
            let tiefer = 0.5 * (satz_zahl.size().y - satz.size().y)
                + 0.364 * (16.0 - if breit { 14.0 } else { 13.0 });
            let ecke = pos2(links + breite_zahl, oben + tiefer);
            klein.malen(ui, ui.painter(), ecke, satz);
            melden(&ctx, || {
                let ganz = Rect::from_min_size(pos2(links, oben), vec2(text, 23.2));
                klein.nennen(Merkmal::neu("text", ganz), ziel)
            });
        }
        gross.setzen(ui, ui.painter(), pos2(links, oben), satz_zahl, &zahl);

        if let Some(ziel) = ring {
            let lage = Rect::from_min_size(
                pos2(links + text + LUECKE, lage.center().y - RING / 2.0),
                vec2(RING, RING),
            );
            let anteil = anzahl as f32 / ziel.max(1) as f32;
            let mut platz = ui.new_child(UiBuilder::new().max_rect(lage));
            vergroessert(&mut platz, lage.center(), freude, |ui: &mut Ui| {
                let name = if zweiter {
                    "Zugeschnitten"
                } else {
                    "Zielmenge"
                };
                ui.add(Ring::neu(name, anteil));
            });
        }
    });
    if stand.tastatur {
        fokusring(ui, lage, ecken, 2.0);
    }
    let hinweis = match Aktion::Ansehen.hinweis(&z.einstellungen) {
        Some(taste) => format!("Behaltene ansehen ({taste})"),
        None => "Behaltene ansehen".to_owned(),
    };
    if mit_hinweis(antwort, false, "", Some(&hinweis)).clicked() {
        blatt.befehl(Befehl::AnsichtOeffnen(Ansicht::Ansehen));
    }
}

/// Die zuletzt behaltenen, das neueste am Ende. Reicht der Verlauf nicht, etwa nach einem Rückgriff
/// auf eine ältere Auswahl, kommen die letzten in der Reihenfolge der Fotos dazu.
fn oberste(auswahl: &Auswahl, behalten: &[&FotoId]) -> Vec<FotoId> {
    let mut neueste: Vec<FotoId> = Vec::with_capacity(BILDER);
    let mut dazu = |foto: &FotoId| {
        if neueste.len() < BILDER && !neueste.contains(foto) && behalten.contains(&foto) {
            neueste.push(foto.clone());
        }
        neueste.len() < BILDER
    };
    let ja = |foto: &FotoId| auswahl.entscheidung(foto) == Some(Entscheidung::Ja);
    if !behalten.is_empty() {
        for schritt in auswahl.verlauf.iter().rev().take(ZURUECK) {
            if !entschiedene(schritt)
                .into_iter()
                .filter(|f| ja(f))
                .all(&mut dazu)
            {
                break;
            }
        }
    }
    for foto in behalten.iter().rev() {
        if !dazu(foto) {
            break;
        }
    }
    neueste.reverse();
    neueste
}

/// Fotos, die in diesem Schritt entschieden wurden, das letzte zuerst.
fn entschiedene(schritt: &Schritt) -> Vec<&FotoId> {
    match schritt {
        Schritt::Entschieden { vorher, .. } => vec![&vorher.foto],
        Schritt::Gruppe(schritte) => schritte.iter().rev().flat_map(entschiedene).collect(),
        _ => Vec::new(),
    }
}

/// Wie groß das oberste Bild und der Ring gerade sind. Beide federn kurz, wenn etwas dazukommt.
fn neues(
    ctx: &Context,
    auswahl: &Auswahl,
    (ja, ziel): (usize, Option<u32>),
    oben: Option<&FotoId>,
) -> (f32, f32) {
    let takt = Aussehen::von(ctx).takt;
    let jetzt = ctx.input(|i| i.time);
    let platz = Id::unique("aussuchen::zaehler::merk");
    let alt = ctx.data(|d| d.get_temp::<Merk>(platz));
    let mut merk = Merk {
        auswahl: auswahl.id.clone(),
        ja,
        ziel,
        oben: oben.cloned(),
        gelandet: Bewegung::bei(1.0),
        erreicht: None,
    };
    if let Some(alt) = alt.filter(|alt| alt.auswahl == auswahl.id) {
        (merk.gelandet, merk.erreicht) = (alt.gelandet, alt.erreicht);
        if ja > alt.ja && alt.oben != merk.oben {
            merk.gelandet = Bewegung::bei(1.35);
            merk.gelandet
                .nach(1.0, jetzt, Uebergang::NaechstesFoto, &takt);
        }
        let voll = |ja: usize| merk.ziel.is_some_and(|ziel| ja >= ziel as usize);
        if alt.ziel == merk.ziel && voll(ja) && !voll(alt.ja) {
            merk.erreicht = Some(jetzt);
        }
    }
    let dauer = takt.sekunden(FREUDE);
    let freude = match merk.erreicht {
        Some(beginn) if !takt.steht() && jetzt < beginn + dauer => {
            ctx.request_repaint();
            let t = ((jetzt - beginn) / dauer) as f32;
            1.0 + 0.3 * (t * std::f32::consts::PI).sin()
        }
        _ => {
            merk.erreicht = None;
            1.0
        }
    };
    if merk.gelandet.laeuft(jetzt) {
        ctx.request_repaint();
    }
    let landung = merk.gelandet.wert(jetzt);
    ctx.data_mut(|d| d.insert_temp(platz, merk));
    (landung, freude)
}

/// Ein Bild im Stapel. `stelle` ist 0 für das oberste, darunter −1 und −2.
fn bild(
    ui: &Ui,
    blatt: &Blatt<'_>,
    foto: &FotoId,
    platz: Rect,
    (stelle, offen, mal): (f32, f32, f32),
    farben: &Farben,
) {
    let zwischen = |ruhe: f32, weit: f32| ruhe + (weit - ruhe) * offen;
    let weg = vec2(
        zwischen(stelle * 3.0, stelle * 8.0 + 6.0),
        zwischen(-stelle, 0.0),
    );
    let grad = zwischen(8.0 + stelle * 9.0, 8.0 + stelle * 14.0);
    let mal = mal * zwischen(1.0, 1.1);
    let mitte = platz.min + vec2(4.0, 3.0) + BILD / 2.0 + weg;
    let form = verhaeltnis(blatt.z, foto);
    let groesse = vec2((BILD.y * form).min(BILD.x), BILD.y) * mal;
    let lage = Rect::from_center_size(mitte, groesse);
    let maler = ui.painter();
    let dunkel = Color32::from_black_alpha(0x66);
    fertig::schatten(maler, lage, 4.0, grad, (1.0, 4.0, 0.0), dunkel);
    let blech = |lage: Rect, ecken: f32, farbe: Color32| {
        RectShape::filled(lage, rund(ecken), farbe).with_angle(grad.to_radians())
    };
    maler.add(blech(lage.expand(1.5), 5.5, farben.flaeche));
    let gedreht = |lage: Rect| {
        let um = mitte.to_vec2();
        let drehung = Rot2::from_angle(grad.to_radians());
        lage.translate(-um).rotate_bb(drehung).translate(um)
    };
    melden(ui.ctx(), || Merkmal::neu("mini", gedreht(lage)).ecken(4.0));
    match FertigesBild::klein(blatt.z, blatt.bilder, foto) {
        Some(bild) => {
            // Wie im Prototyp füllt das ganze Bild die kleine Fläche
            bild.ohne_text()
                .malen(maler, lage, 4.0, grad, Color32::WHITE);
            melden(ui.ctx(), || {
                Merkmal::neu("foto", gedreht(bild.foto_lage(lage)))
            });
        }
        None => {
            maler.add(blech(lage, 4.0, farben.druck));
        }
    }
}

fn verhaeltnis(z: &Zustand, foto: &FotoId) -> f32 {
    fertig::zuschnitt_von(z, foto, None).map_or(1.5, |zuschnitt| zuschnitt.verhaeltnis)
}

/// Gestrichelter Umriss, solange noch nichts behalten ist.
fn leer(ui: &Ui, platz: Rect, farben: &Farben) {
    let lage = Rect::from_min_size(platz.min + vec2(4.0, 3.0), BILD);
    let innen = lage.shrink(0.75);
    let ecken = [
        innen.left_top(),
        innen.right_top(),
        innen.right_bottom(),
        innen.left_bottom(),
        innen.left_top(),
    ];
    let strich = Stroke::new(1.5, farben.leise);
    ui.painter()
        .extend(Shape::dashed_line(&ecken, strich, 4.0, 3.0));
    melden(ui.ctx(), || Merkmal::neu("leer", lage).ecken(4.0));
}
