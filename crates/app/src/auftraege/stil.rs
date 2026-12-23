//! Textstile als Datei ausgeben und einlesen (C34).

use kern::befehl::Befehl;

use super::Werkzeug;

pub fn ausfuehren(befehl: Befehl, w: &mut Werkzeug<'_>) {
    match befehl {
        Befehl::StilEinlesen => w.fehlt("Textstil einlesen"),
        _ => w.fehlt("Textstil ausgeben"),
    }
}
