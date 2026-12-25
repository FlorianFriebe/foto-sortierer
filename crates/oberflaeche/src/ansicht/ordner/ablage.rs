//! Reiter „Ablage“ (B23): Zielordner, Dateiname aus Bausteinen, Vorschau der Ablage.

use egui::{
    Align, Color32, Context, CursorIcon, EventFilter, Id, Key, Rect, Role, Sense, Stroke,
    StrokeKind, Ui, UiBuilder, Vec2, Widget, WidgetInfo, pos2, vec2,
};
use kern::{
    auswahl::{AblageEinst, Auswahl, Baustein, NameEinst, OrdnerWahl, Sammeln, Trenner},
    befehl::Befehl,
    namen::{self, VORLAGEN},
    vorschau::{Vorschau, vorschau},
};

use super::karte::{
    GRUPPE, LUECKE, danach_waehlen, feld_vergessen, satz, ueberschrift, unter_dem_fenster,
    verlauf_beginnen,
};
use crate::{
    Aussehen,
    ansicht::Blatt,
    bewegung::{Uebergang, bewegt},
    farben::{Tiefe, flaeche, rund},
    kennung::{Merkmal, melden},
    schrift::{GRUND, Schnitt},
    symbole::Symbol,
    teile::{
        self, Art, Auswahlliste, Bild, Eintrag, Knopf, Schrift, Stand, Teil, Textfeld, Umschaltung,
        fokusring, gefaerbt, mit_hinweis, taster_mit, vergroessert,
    },
};

/// Alle Bausteine in der Reihenfolge, in der sie zum Einfügen bereitstehen.
const BAUSTEINE: [(Baustein, &str, &str); 7] = [
    (Baustein::EigenerName, "name", "Eigener Name"),
    (Baustein::Nummer, "nr", "Nummer"),
    (Baustein::Datum, "datum", "Datum"),
    (Baustein::Uhrzeit, "zeit", "Uhrzeit"),
    (Baustein::Originalname, "original", "Originalname"),
    (Baustein::Ordner, "ordner", "Ordner"),
    (Baustein::Ort, "ort", "Ort"),
];

const TRENNER: [(Trenner, &str); 3] = [
    (Trenner::Unterstrich, "Unterstrich"),
    (Trenner::Bindestrich, "Bindestrich"),
    (Trenner::Leerzeichen, "Leerzeichen"),
];

/// Höhe einer Zeile Schrift
const ZEILE: f32 = 20.3;
/// Höhe eines Bausteins und der Knöpfe zum Einfügen
const STEIN: f32 = 36.0;
/// Rand um die Bausteine
const RAND: f32 = 8.0;

/// Platz: im Innern der Karte.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let z = blatt.z;
    let Some(a) = z.aktiv() else {
        return;
    };
    let vorher = vorschau(z, a);

    ueberschrift(ui, "Zielordner");
    zielordner(ui, a, blatt);
    ui.add_space(GRUPPE);

    if a.sammeln == Sammeln::Beides {
        ueberschrift(ui, "Quer und Hochkant");
        let teile = ["Getrennte Ordner", "Alles zusammen"].map(Teil::text);
        let breite = ui.available_width();
        let gewaehlt = usize::from(!a.ablage.getrennt);
        let wahl = Umschaltung::neu("steil", &teile, gewaehlt).breite(breite);
        if let Some(neu) = wahl.zeige(ui) {
            setzen(blatt, a, |ablage| ablage.getrennt = neu == 0);
        }
        ui.add_space(GRUPPE);
    }

    vorlagen(ui, a, blatt);
    ui.add_space(LUECKE);
    if let Some(teile) = bausteine(ui, &a.ablage.name) {
        setzen(blatt, a, |ablage| ablage.name.teile = teile);
    }
    ui.add_space(LUECKE);
    ergibt(ui, &vorher.beispiel);
    ui.add_space(LUECKE);
    if let Some(neu) = einfuegen(ui, &a.ablage.name.teile) {
        setzen(blatt, a, |ablage| ablage.name.teile.push(neu));
    }
    ui.add_space(GRUPPE);

    angaben(ui, a, blatt);
    ui.add_space(GRUPPE);

    baum(ui, a, &vorher);
    ui.add_space(GRUPPE);
    let akz = Aussehen::von(ui.ctx()).farben.akz;
    satz(
        ui,
        Some((Symbol::Schild, akz)),
        "Es entstehen nur Kopien. Originale werden nie verändert, ersetzt oder gelöscht.",
    );
}

/// Ändert die Ablage der Auswahl. Ohne Unterschied geschieht nichts.
pub(super) fn setzen(blatt: &mut Blatt<'_>, a: &Auswahl, aendern: impl FnOnce(&mut AblageEinst)) {
    let mut neu = a.ablage.clone();
    aendern(&mut neu);
    if neu != a.ablage {
        blatt.befehl(Befehl::AblageSetzen(neu));
    }
}

/// Verwirft, was in einer anderen Auswahl getippt oder gezogen wurde.
pub(super) fn vergessen(ctx: &Context) {
    feld_vergessen(ctx, "ntext");
    feld_vergessen(ctx, "nstart");
    ctx.data_mut(|d| d.remove::<Zug>(zug_id()));
}

fn an(ui: &mut Ui, lage: Rect, teil: impl Widget) -> egui::Response {
    ui.new_child(UiBuilder::new().max_rect(lage)).add(teil)
}

// ---- Zielordner ----

/// Zeile mit einem Zielordner und dem Knopf, um ihn zu ändern, 42 hoch. Sagt, ob der Knopf gedrückt
/// ist. `teil` nennt ihn, `pfad` den Ordner daneben.
pub(in crate::ansicht) fn pfadzeile(ui: &mut Ui, teil: &str, pfad: &str, ort: &str) -> bool {
    let farben = Aussehen::von(ui.ctx()).farben;
    let (_, lage) = ui.allocate_space(vec2(ui.available_width(), 42.0));
    flaeche(ui.painter(), lage, 12.0, farben.hoch, Tiefe::Flach, &farben);
    melden(ui.ctx(), || {
        Merkmal::neu("pfadz", lage).grund(farben.hoch).ecken(12.0)
    });
    let (text, farbe, titel) = if ort.is_empty() {
        ("Noch kein Ordner gewählt", farben.leise, "Wählen")
    } else {
        (ort, farben.text, "Ändern")
    };
    let breite = Schrift::neu(GRUND, Schnitt::Mittel, farbe).breite(ui, titel) + 28.0;
    let knopf = Rect::from_min_max(
        pos2(lage.right() - 4.0 - breite, lage.top() + 4.0),
        lage.right_bottom() - vec2(4.0, 4.0),
    );
    let name = format!("Zielordner {}", titel.to_lowercase());
    let aendern = Knopf::neu(teil, titel)
        .art(Art::Normal)
        .grund(farben.wahl)
        .vorlesen(&name)
        .breite(breite)
        .hoehe(knopf.height());
    let gedrueckt = an(ui, knopf, aendern).clicked();

    let kasten = Rect::from_min_max(
        pos2(lage.left() + 12.0, lage.top()),
        pos2(knopf.left() - 8.0, lage.bottom()),
    );
    let schrift = Schrift::neu(GRUND, Schnitt::Normal, farbe);
    let gezeigt = ende(ui, schrift, text, kasten.width());
    let maler = ui.painter();
    schrift.schreiben(ui, maler, kasten, Align::Min, &gezeigt);
    let info = WidgetInfo::labeled(Role::Label, true, text);
    let pfad = ui.interact(kasten, teile::id(pfad), Sense::hover());
    pfad.widget_info(|| info.clone());
    mit_hinweis(pfad, gezeigt != text, text, None);
    gedrueckt
}

fn zielordner(ui: &mut Ui, a: &Auswahl, blatt: &mut Blatt<'_>) {
    let farben = Aussehen::von(ui.ctx()).farben;
    if pfadzeile(ui, "zort", "zpfad", &a.ablage.ort) {
        blatt.befehl(Befehl::ZielordnerSuchen);
    }
    if a.ziel_ist_quelle() {
        ui.add_space(LUECKE);
        satz(
            ui,
            Some((Symbol::Warnung, farben.warn)),
            "Hier liegen auch Fotos dieser Auswahl. Nimm besser einen eigenen Ordner, sonst mischen \
             sich die fertigen Bilder unter deine Originale.",
        );
    }
    if let Some(grund) = blatt.z.ziel_gestoert.get(&a.id) {
        ui.add_space(LUECKE);
        satz(ui, Some((Symbol::Warnung, farben.warn)), grund);
        ui.add_space(LUECKE);
        let knopf = Knopf::neu("znoch", "Noch einmal").art(Art::Normal);
        if ui.add(knopf).clicked() {
            blatt.befehl(Befehl::NochEinmalAblegen);
        }
    }
}

/// Das Ende eines Pfads, vorn mit „…“, wenn er nicht ganz passt. Dort steht der Ordner selbst.
fn ende(ui: &Ui, schrift: Schrift, text: &str, breite: f32) -> String {
    if schrift.breite(ui, text) <= breite {
        return text.to_owned();
    }
    let stellen: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
    let gekuerzt = |ab: usize| format!("…{}", &text[ab..]);
    let zu_breit = |ab: &usize| schrift.breite(ui, &gekuerzt(*ab)) > breite;
    let nr = stellen.partition_point(zu_breit);
    gekuerzt(stellen.get(nr).copied().unwrap_or(text.len()))
}

// ---- Dateiname ----

fn vorlagen(ui: &mut Ui, a: &Auswahl, blatt: &mut Blatt<'_>) {
    let farben = Aussehen::von(ui.ctx()).farben;
    let (_, zeile) = ui.allocate_space(vec2(ui.available_width(), 34.0));
    let schrift = Schrift::neu(GRUND, Schnitt::Mittel, farben.text);
    schrift.schreiben(ui, ui.painter(), zeile, Align::Min, "Dateiname");

    let mut eintraege: Vec<Eintrag<'_>> = VORLAGEN
        .iter()
        .map(|(titel, _)| Eintrag {
            teil: titel,
            text: titel,
            erklaerung: None,
        })
        .collect();
    let gewaehlt = namen::vorlage(&a.ablage.name)
        .and_then(|name| VORLAGEN.iter().position(|(titel, _)| *titel == name));
    if gewaehlt.is_none() {
        eintraege.push(Eintrag {
            teil: "Selbst gebaut",
            text: "Selbst gebaut",
            erklaerung: None,
        });
    }
    let stelle = gewaehlt.unwrap_or(VORLAGEN.len());
    // So breit wie der längste Eintrag, samt Platz für den Pfeil
    let breiteste = eintraege.iter().map(|e| schrift.breite(ui, e.text));
    let breite = breiteste.fold(0.0, f32::max) + 12.0 + 6.0 + 13.0 + 12.0;
    let platz = zeile.with_min_x(zeile.right() - breite.max(230.0).min(zeile.width() - 80.0));
    let mut rechts = ui.new_child(UiBuilder::new().max_rect(platz));
    let liste = Auswahlliste::neu("nvor", "Namensvorlage", &eintraege, stelle)
        .in_karte()
        .listenbreite(platz.width() + 16.0);
    if let Some((_, teile)) = liste.zeige(&mut rechts).and_then(|i| VORLAGEN.get(i)) {
        setzen(blatt, a, |ablage| ablage.name.teile = teile.to_vec());
    }
}

/// Ein Baustein, der gerade gezogen wird.
#[derive(Clone)]
struct Zug {
    baustein: Baustein,
    /// Vom linken Rand des Bausteins bis zum Zeiger
    griff: f32,
    reihe: Vec<Baustein>,
}

fn zug_id() -> Id {
    Id::unique("ordner::ablage::zug")
}

/// Kennung und Name eines Bausteins.
fn benannt(baustein: Baustein) -> (&'static str, &'static str) {
    BAUSTEINE
        .iter()
        .find(|(b, _, _)| *b == baustein)
        .map_or(("", ""), |(_, teil, text)| (teil, text))
}

/// Verteilt Teile gleicher Höhe auf so viele Reihen wie nötig. Die Lagen beginnen bei 0, 0.
fn umbrechen(breiten: &[f32], platz: f32) -> (Vec<Rect>, f32) {
    let (mut x, mut y) = (0.0, 0.0);
    let lagen: Vec<Rect> = breiten
        .iter()
        .map(|breite| {
            if x > 0.0 && x + breite > platz + 0.5 {
                (x, y) = (0.0, y + STEIN + LUECKE);
            }
            let lage = Rect::from_min_size(pos2(x, y), vec2(*breite, STEIN));
            x += breite + LUECKE;
            lage
        })
        .collect();
    (lagen, y + STEIN)
}

/// Die Bausteine des Dateinamens. Gibt sie zurück, wenn sich etwas geändert hat.
///
/// Ziehen und die Pfeiltasten ändern die Reihenfolge. Solange gezogen wird, gilt sie nur hier,
/// sonst würden laufend Dateien umbenannt.
fn bausteine(ui: &mut Ui, name: &NameEinst) -> Option<Vec<Baustein>> {
    let ctx = ui.ctx().clone();
    let farben = Aussehen::von(&ctx).farben;
    let mut zug: Option<Zug> = ctx.data(|d| d.get_temp(zug_id()));
    let passt = |zug: &Zug| {
        zug.reihe.len() == name.teile.len() && zug.reihe.iter().all(|b| name.teile.contains(b))
    };
    zug = zug.filter(passt);
    let reihe = zug
        .as_ref()
        .map_or_else(|| name.teile.clone(), |zug| zug.reihe.clone());

    let schrift = Schrift::neu(GRUND, Schnitt::Halbfett, farben.aufaw);
    let breiten: Vec<f32> = reihe
        .iter()
        .map(|b| schrift.breite(ui, benannt(*b).1) + 62.0)
        .collect();
    let weit = ui.available_width();
    let (lagen, hoehe) = umbrechen(&breiten, weit - 2.0 * RAND);
    let (_, bau) = ui.allocate_space(vec2(weit, hoehe + 2.0 * RAND));
    flaeche(
        ui.painter(),
        bau,
        14.0,
        farben.hoch,
        Tiefe::Vertieft,
        &farben,
    );
    melden(&ctx, || {
        Merkmal::neu("bau", bau).grund(farben.hoch).ecken(14.0)
    });
    if reihe.is_empty() {
        let leise = Schrift::neu(GRUND, Schnitt::Normal, farben.leise);
        let kasten = bau.shrink(RAND);
        let text = "Füg unten einen Baustein ein.";
        leise.schreiben(ui, ui.painter(), kasten, Align::Min, text);
        return None;
    }

    let ecke = bau.min.to_vec2() + Vec2::splat(RAND);
    let mut aus = None;
    let mut wird_gezogen = false;
    let mut oben = None;
    for (nr, (baustein, lage)) in reihe.iter().zip(&lagen).enumerate() {
        let (teil, text) = benannt(*baustein);
        let ziel = lage.translate(ecke);
        let id = teile::id(&format!("teil:{teil}"));
        let vorgelesen = format!("{text}, Stelle {} von {}", nr + 1, reihe.len());
        let info = WidgetInfo::labeled(Role::Button, ui.is_enabled(), &vorgelesen);
        let kennung = format!("teil:{teil}");
        let antwort = taster_mit(ui, id, &kennung, ziel, Sense::click_and_drag(), info);
        if antwort.clicked() || antwort.drag_started() {
            antwort.request_focus();
        }
        if antwort.drag_started() {
            let beginn = ctx.input(|i| i.pointer.press_origin());
            zug = Some(Zug {
                baustein: *baustein,
                griff: beginn.map_or(0.0, |ort| ort.x - ziel.left()),
                reihe: reihe.clone(),
            });
        }
        // Wo er gezeichnet wird: Nach einem Tausch gleitet er an seinen neuen Platz.
        let von = lage.min.to_vec2();
        let gleitend = bewegt(&ctx, id.with("ort"), von, Uebergang::Umschalten);
        let mut hier = Rect::from_min_size((ecke + gleitend).to_pos2(), ziel.size());
        if let Some(zug) = zug.as_mut().filter(|zug| zug.baustein == *baustein) {
            if antwort.drag_stopped() {
                wird_gezogen = false;
                if zug.reihe != name.teile {
                    aus = Some(zug.reihe.clone());
                }
            } else if antwort.dragged() {
                wird_gezogen = true;
                ctx.set_cursor_icon(CursorIcon::Grabbing);
                if let Some(zeiger) = antwort.interact_pointer_pos() {
                    let am_ort: Vec<Rect> = lagen.iter().map(|l| l.translate(ecke)).collect();
                    if let Some(mit) = tauschen(&am_ort, nr, zeiger) {
                        zug.reihe.swap(nr, mit);
                        ctx.request_repaint();
                    }
                    let links =
                        (zeiger.x - zug.griff).clamp(bau.left(), bau.right() - ziel.width());
                    hier = Rect::from_min_size(pos2(links, ziel.top()), ziel.size());
                    oben = Some((*baustein, hier));
                }
            }
        }
        if !wird_gezogen || oben.is_none_or(|(b, _)| b != *baustein) {
            stein(ui, hier, ziel, text, false);
        }
        let stand = Stand::von(&ctx, &antwort);
        if stand.tastatur {
            fokusring(ui, hier, 12.0, 2.0);
        }
        if antwort.has_focus()
            && !wird_gezogen
            && let Some(schritt) = pfeil(ui, id)
        {
            let mit = nr as i32 + schritt;
            if let Some(mit) = usize::try_from(mit).ok().filter(|m| *m < reihe.len()) {
                let mut neu = reihe.clone();
                neu.swap(nr, mit);
                aus = Some(neu);
            }
        }
        let hinweis = (!wird_gezogen).then_some("Ziehen ändert die Reihenfolge");
        mit_hinweis(
            antwort.on_hover_cursor(CursorIcon::Grab),
            false,
            "",
            hinweis,
        );
        if entfernen(ui, hier, ziel, teil, text) {
            let mut neu = reihe.clone();
            neu.remove(nr);
            let danach = neu.get(nr).or(neu.last());
            let danach = danach.map_or_else(
                || format!("nrein:{teil}"),
                |b| format!("teil:{}", benannt(*b).0),
            );
            danach_waehlen(&ctx, &danach);
            aus = Some(neu);
        }
    }
    if let Some((baustein, hier)) = oben {
        // Der gezogene liegt über den anderen
        stein(ui, hier, hier, benannt(baustein).1, true);
    }
    ctx.data_mut(|d| {
        if let Some(zug) = zug.filter(|_| wird_gezogen) {
            d.insert_temp(zug_id(), zug);
        } else {
            d.remove::<Zug>(zug_id());
        }
    });
    aus
}

/// Mit welchem Nachbarn der Baustein `nr` den Platz tauscht, wenn der Zeiger hier ist.
fn tauschen(lagen: &[Rect], nr: usize, zeiger: egui::Pos2) -> Option<usize> {
    let eigene = lagen.get(nr)?;
    let darin = |mit: usize| {
        let lage = lagen.get(mit)?;
        let gleiche_reihe = lage.top() == eigene.top();
        // Der Zeiger muss auch nach dem Tausch auf dem gezogenen liegen, sonst tauschten ein
        // schmaler und ein breiter immer hin und her.
        let weit_genug = !gleiche_reihe
            || if mit > nr {
                zeiger.x > lage.right() - eigene.width()
            } else {
                zeiger.x < lage.left() + eigene.width()
            };
        let getroffen = lage.expand2(vec2(0.0, 4.0)).contains(zeiger);
        (getroffen && weit_genug).then_some(mit)
    };
    darin(nr + 1).or_else(|| darin(nr.checked_sub(1)?))
}

/// Ein Druck auf Pfeil links oder rechts.
fn pfeil(ui: &Ui, id: Id) -> Option<i32> {
    let pfeile = EventFilter {
        horizontal_arrows: true,
        ..Default::default()
    };
    ui.memory_mut(|m| m.set_focus_lock_filter(id, pfeile));
    ui.input_mut(|i| {
        if i.consume_key(Default::default(), Key::ArrowLeft) {
            Some(-1)
        } else {
            i.consume_key(Default::default(), Key::ArrowRight)
                .then_some(1)
        }
    })
}

/// Zeichnet einen Baustein. `platz` ist die Stelle, an die er gehört.
fn stein(ui: &Ui, hier: Rect, platz: Rect, text: &str, gehoben: bool) {
    let farben = Aussehen::von(ui.ctx()).farben;
    let schrift = Schrift::neu(GRUND, Schnitt::Halbfett, farben.aufaw);
    let faktor = if gehoben { 1.04 } else { 1.0 };
    vergroessert(ui, hier.center(), faktor, |ui| {
        let maler = ui.painter();
        let tiefe = if gehoben {
            Tiefe::Schwebend
        } else {
            Tiefe::Flach
        };
        flaeche(maler, hier, 12.0, farben.aw, tiefe, &farben);
        melden(ui.ctx(), || {
            let merkmal = Merkmal::neu("teil", platz).grund(farben.aw).ecken(12.0);
            schrift.nennen(merkmal, text)
        });
        let mitte = hier.center().y;
        let griff = pos2(hier.left() + 14.0, mitte);
        let blass = farben.aufaw.gamma_multiply(0.6);
        Bild::Symbol(Symbol::Griff).zeichnen(ui, maler, griff, 16.0, blass);
        let satz = schrift.zeile(ui, text, f32::INFINITY);
        let ecke = pos2(hier.left() + 26.0, mitte - satz.size().y / 2.0);
        schrift.malen(ui, maler, ecke, satz);
        if gehoben {
            let kreuz = pos2(hier.right() - 18.0, mitte);
            Bild::Symbol(Symbol::Kreuz).zeichnen(ui, maler, kreuz, 11.0, farben.aufaw);
        }
    });
}

/// Kreuz am Ende eines Bausteins.
fn entfernen(ui: &Ui, hier: Rect, platz: Rect, teil: &str, text: &str) -> bool {
    let farben = Aussehen::von(ui.ctx()).farben;
    let am_ende = |stein: Rect| {
        let ecke = pos2(stein.right() - 32.0, stein.top() + 4.0);
        Rect::from_min_size(ecke, Vec2::splat(28.0))
    };
    let lage = am_ende(platz);
    let kennung = format!("nraus:{teil}");
    let name = format!("{text} entfernen");
    let info = WidgetInfo::labeled(Role::Button, ui.is_enabled(), &name);
    let id = teile::id(&kennung);
    let antwort = taster_mit(ui, id, &kennung, lage, Sense::click(), info);
    melden(ui.ctx(), || Merkmal::neu(&kennung, lage).ecken(9.0));
    let stand = Stand::von(ui.ctx(), &antwort);
    let grund = if stand.ueberfahren {
        Color32::from_black_alpha(0x22)
    } else {
        Color32::TRANSPARENT
    };
    let gezeichnet = am_ende(hier);
    let maler = ui.painter();
    maler.rect_filled(gezeichnet, rund(9.0), gefaerbt(ui.ctx(), id, grund));
    let kreuz = Bild::Symbol(Symbol::Kreuz);
    kreuz.zeichnen(ui, maler, gezeichnet.center(), 11.0, farben.aufaw);
    if stand.tastatur {
        fokusring(ui, gezeichnet, 9.0, 0.0);
    }
    mit_hinweis(antwort, false, "", Some(&name)).clicked()
}

fn ergibt(ui: &mut Ui, beispiel: &str) {
    let farben = Aussehen::von(ui.ctx()).farben;
    let (_, zeile) = ui.allocate_space(vec2(ui.available_width(), ZEILE));
    let zeile = zeile.shrink2(vec2(4.0, 0.0));
    let maler = ui.painter();
    let leise = Schrift::neu(GRUND, Schnitt::Normal, farben.leise);
    leise.schreiben(ui, maler, zeile, Align::Min, "Ergibt");
    let rechts = zeile.with_min_x(zeile.left() + leise.breite(ui, "Ergibt") + 10.0);
    let stark = Schrift::neu(GRUND, Schnitt::Halbfett, farben.text);
    let gekuerzt = stark.schreiben(ui, maler, rechts, Align::Min, beispiel);
    let antwort = ui.interact(zeile, teile::id("nz"), Sense::hover());
    antwort.widget_info(|| WidgetInfo::labeled(Role::Label, true, format!("Ergibt {beispiel}")));
    mit_hinweis(antwort, gekuerzt, beispiel, None);
}

/// Knöpfe für alle Bausteine, die noch nicht im Namen stehen.
fn einfuegen(ui: &mut Ui, schon_da: &[Baustein]) -> Option<Baustein> {
    let farben = Aussehen::von(ui.ctx()).farben;
    let schrift = Schrift::neu(GRUND, Schnitt::Mittel, farben.text);
    let frei: Vec<_> = BAUSTEINE
        .iter()
        .filter(|(b, _, _)| !schon_da.contains(b))
        .collect();
    if frei.is_empty() {
        return None;
    }
    ui.add_space(2.0);
    let breiten: Vec<f32> = frei
        .iter()
        .map(|(_, _, text)| 9.0 + 20.0 + 6.0 + schrift.breite(ui, text) + 12.0)
        .collect();
    let weit = ui.available_width();
    let (lagen, hoehe) = umbrechen(&breiten, weit);
    let (_, ganz) = ui.allocate_space(vec2(weit, hoehe));
    ui.add_space(2.0);

    let mut neu = None;
    for ((baustein, teil, text), lage) in frei.into_iter().zip(lagen) {
        let lage = lage.translate(ganz.min.to_vec2());
        let kennung = format!("nrein:{teil}");
        let name = format!("{text} einfügen");
        let info = WidgetInfo::labeled(Role::Button, ui.is_enabled(), &name);
        let id = teile::id(&kennung);
        let antwort = taster_mit(ui, id, &kennung, lage, Sense::click(), info);
        let stand = Stand::von(ui.ctx(), &antwort);
        let grund = if stand.ueberfahren {
            farben.druck
        } else {
            farben.hoch
        };
        let faktor = if stand.gedrueckt { 0.94 } else { 1.0 };
        let faktor = bewegt(ui.ctx(), id.with("groesse"), faktor, Uebergang::Druecken);
        vergroessert(&*ui, lage.center(), faktor, |ui| {
            let maler = ui.painter();
            maler.rect_filled(lage, rund(10.0), gefaerbt(ui.ctx(), id, grund));
            melden(ui.ctx(), || {
                let merkmal = Merkmal::neu(&kennung, lage).grund(grund).ecken(10.0);
                schrift.nennen(merkmal, text)
            });
            let mitte = lage.center().y;
            let plus = pos2(lage.left() + 19.0, mitte);
            Bild::Symbol(Symbol::Plus).zeichnen(ui, maler, plus, 20.0, farben.text);
            let satz = schrift.zeile(ui, text, f32::INFINITY);
            let ecke = pos2(lage.left() + 35.0, mitte - satz.size().y / 2.0);
            schrift.malen(ui, maler, ecke, satz);
        });
        if stand.tastatur {
            fokusring(ui, lage, 10.0, 2.0);
        }
        if antwort.clicked() {
            // Der Knopf verschwindet, danach lässt sich der neue Baustein gleich verschieben
            danach_waehlen(ui.ctx(), &format!("teil:{teil}"));
            neu = Some(*baustein);
        }
    }
    neu
}

/// Eigener Name, Nummern und Trennzeichen.
fn angaben(ui: &mut Ui, a: &Auswahl, blatt: &mut Blatt<'_>) {
    let name = &a.ablage.name;
    if name.teile.contains(&Baustein::EigenerName) {
        verlauf_beginnen(ui.ctx(), "ntext");
        let mut text = name.text.clone();
        let feld = Textfeld::neu("ntext", "Eigener Name", &mut text)
            .hoechstens(40)
            .leer(&a.name);
        if ui.add(feld).changed() {
            setzen(blatt, a, |ablage| ablage.name.text = text);
        }
        ui.add_space(GRUPPE);
    }
    if name.teile.contains(&Baustein::Nummer) {
        let (_, reihe) = ui.allocate_space(vec2(ui.available_width(), 67.3));
        let links = reihe.with_max_x(reihe.left() + 120.0);
        if let Some(start) = erste_nummer(ui, links, name.start) {
            setzen(blatt, a, |ablage| ablage.name.start = start);
        }
        let rechts = reihe.with_min_x(links.right() + 12.0);
        let teile = ["1", "01", "001", "0001"].map(Teil::text);
        let gewaehlt = usize::from(name.stellen.clamp(1, 4)) - 1;
        let mut platz = ui.new_child(UiBuilder::new().max_rect(rechts));
        if let Some(neu) = beschriftet(&mut platz, "Stellen", "nst", &teile, gewaehlt) {
            setzen(blatt, a, |ablage| ablage.name.stellen = neu as u8 + 1);
        }
        ui.add_space(16.0);
    }
    let teile = TRENNER.map(|(_, text)| Teil::text(text));
    let gewaehlt = TRENNER.iter().position(|(t, _)| *t == name.trenner);
    let gewaehlt = gewaehlt.unwrap_or_default();
    if let Some(neu) = beschriftet(ui, "Trennzeichen", "ntr", &teile, gewaehlt) {
        setzen(blatt, a, |ablage| ablage.name.trenner = TRENNER[neu].0);
    }
}

/// Umschaltung mit einer Beschriftung darüber, so hoch wie ein Textfeld.
fn beschriftet(
    ui: &mut Ui,
    text: &str,
    teil: &str,
    teile: &[Teil<'_>],
    gewaehlt: usize,
) -> Option<usize> {
    ui.spacing_mut().item_spacing.y = 0.0;
    let farben = Aussehen::von(ui.ctx()).farben;
    let breite = ui.available_width();
    let (_, lage) = ui.allocate_space(vec2(breite, ZEILE + 5.0));
    let schrift = Schrift::neu(GRUND, Schnitt::Mittel, farben.text);
    let kasten = lage.with_max_y(lage.top() + ZEILE);
    schrift.schreiben(ui, ui.painter(), kasten, Align::Min, text);
    Umschaltung::neu(teil, teile, gewaehlt)
        .beschriftet()
        .breite(breite)
        .hoehe(42.0)
        .zeige(ui)
}

/// Solange getippt wird, bleibt stehen, was im Feld steht. Leer zählt als 0.
fn erste_nummer(ui: &mut Ui, lage: Rect, wert: u32) -> Option<u32> {
    verlauf_beginnen(ui.ctx(), "nstart");
    let feld = teile::id("nstart");
    let merker = feld.with("getippt");
    let tippt = ui.memory(|m| m.has_focus(feld));
    let getippt = ui.data(|d| d.get_temp::<String>(merker));
    let gilt = wert.to_string();
    let mut text = getippt.filter(|_| tippt).unwrap_or_else(|| gilt.clone());
    let eingabe = Textfeld::neu("nstart", "Erste Nummer", &mut text).hoechstens(5);
    let antwort = an(ui, lage, eingabe);
    let neu = antwort.changed().then(|| {
        text.retain(|c| c.is_ascii_digit());
        text.parse().unwrap_or(0)
    });
    // Außerhalb fragen: Beides greift auf denselben Speicher zu
    let tippt = antwort.has_focus();
    if !tippt && text != gilt {
        // Gerade verlassen: Das nächste Bild zeigt, was gilt
        ui.ctx().request_repaint();
    }
    ui.data_mut(|d| {
        if tippt {
            d.insert_temp(merker, text);
        } else {
            d.remove::<String>(merker);
        }
    });
    neu.filter(|neu| *neu != wert)
}

// ---- Vorschau ----

/// Eine Zeile der Vorschau: Tiefe, ob es ein Ordner ist, Name.
type Zeile<'a> = (u8, bool, &'a str);

fn zeilen<'a>(a: &Auswahl, wurzel: &'a str, vorher: &'a Vorschau) -> Vec<Zeile<'a>> {
    let mut alle = vec![(0, true, wurzel)];
    if a.eigene_ordner() {
        for (ordner, bilder) in [("Quer", &vorher.quer), ("Hochkant", &vorher.hochkant)] {
            alle.push((1, true, ordner));
            alle.extend(bilder.iter().map(|b| (2, false, b.as_str())));
        }
    } else {
        alle.extend(vorher.zusammen.iter().map(|b| (1, false, b.as_str())));
    }
    alle
}

fn baum(ui: &mut Ui, a: &Auswahl, vorher: &Vorschau) {
    const HOEHE: f32 = 22.0;
    const LUFT: f32 = 3.0;
    const RAND: f32 = 12.0;
    let farben = Aussehen::von(ui.ctx()).farben;
    let ziel = OrdnerWahl::neu(a.ablage.ort.as_str());
    let wurzel = if a.ablage.ort.is_empty() {
        "Zielordner"
    } else {
        ziel.name()
    };
    let zeilen = zeilen(a, wurzel, vorher);
    let anzahl = zeilen.len() as f32;
    let hoehe = anzahl * HOEHE + (anzahl - 1.0) * LUFT + 2.0 * RAND;
    let (_, lage) = ui.allocate_space(vec2(ui.available_width(), hoehe));
    let rahmen = Stroke::new(1.5, farben.hoch);
    ui.painter()
        .rect_stroke(lage, rund(14.0), rahmen, StrokeKind::Inside);
    melden(ui.ctx(), || Merkmal::neu("baum", lage).ecken(14.0));

    let namen: Vec<_> = zeilen.iter().map(|(_, _, name)| *name).collect();
    let vorgelesen = format!("Vorschau der Ablage: {}", namen.join(", "));
    let antwort = ui.interact(lage, teile::id("baum"), Sense::hover());
    antwort.widget_info(|| WidgetInfo::labeled(Role::Label, true, &vorgelesen));

    for (nr, (tiefe, ist_ordner, name)) in zeilen.into_iter().enumerate() {
        let zeile = Rect::from_min_max(
            pos2(
                lage.left() + RAND + 20.0 * f32::from(tiefe),
                lage.top() + RAND + nr as f32 * (HOEHE + LUFT),
            ),
            pos2(lage.right() - RAND, lage.bottom()),
        );
        let zeile = zeile.with_max_y(zeile.top() + HOEHE);
        if unter_dem_fenster(ui, zeile) {
            break;
        }
        let (bild, farbe, schnitt) = if ist_ordner {
            (Bild::Voll(Symbol::Ordner), farben.akz, Schnitt::Halbfett)
        } else {
            (Bild::Symbol(Symbol::Bild), farben.leise, Schnitt::Normal)
        };
        let maler = ui.painter();
        let mitte = pos2(zeile.left() + 8.0, zeile.center().y);
        bild.zeichnen(ui, maler, mitte, 16.0, farbe);
        let kasten = zeile.with_min_x(zeile.left() + 24.0);
        let schrift = Schrift::neu(13.0, schnitt, farben.text);
        let gekuerzt = schrift.schreiben(ui, maler, kasten, Align::Min, name);
        let antwort = ui.interact(zeile, teile::id(&format!("baum:{nr}")), Sense::hover());
        mit_hinweis(antwort, gekuerzt, name, None);
    }
}

#[cfg(test)]
mod tests {
    use egui::pos2;

    use super::{STEIN, tauschen, umbrechen};

    #[test]
    fn bausteine_brechen_um() {
        let (lagen, hoehe) = umbrechen(&[100.0, 150.0, 120.0], 336.0);
        assert_eq!(lagen[1].min, pos2(108.0, 0.0));
        assert_eq!(lagen[2].min, pos2(0.0, STEIN + 8.0));
        assert_eq!(hoehe, 2.0 * STEIN + 8.0);
    }

    /// Ein schmaler neben einem breiten tauscht nur einmal und bleibt dann liegen.
    #[test]
    fn gezogener_baustein_flattert_nicht() {
        let mut breiten = [80.0, 200.0];
        let zeiger = pos2(150.0, 10.0);
        assert_eq!(tauschen(&umbrechen(&breiten, 400.0).0, 0, zeiger), None);
        let zeiger = pos2(240.0, 10.0);
        assert_eq!(tauschen(&umbrechen(&breiten, 400.0).0, 0, zeiger), Some(1));
        breiten.swap(0, 1);
        assert_eq!(tauschen(&umbrechen(&breiten, 400.0).0, 1, zeiger), None);
        let zurueck = pos2(60.0, 10.0);
        assert_eq!(tauschen(&umbrechen(&breiten, 400.0).0, 1, zurueck), Some(0));
    }
}
