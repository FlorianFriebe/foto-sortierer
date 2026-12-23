//! Updates, Verknüpfungen, Problem melden, Protokoll (E44).

use kern::befehl::Befehl;

use super::Werkzeug;

pub fn ausfuehren(befehl: Befehl, w: &mut Werkzeug<'_>) {
    match befehl {
        Befehl::VerknuepfungAnlegen => w.fehlt("Verknüpfung anlegen"),
        Befehl::UpdateSuchen | Befehl::UpdateLaden => w.fehlt("Updates"),
        Befehl::ProblemMelden => w.fehlt("Problem melden"),
        Befehl::ProtokollOeffnen => w.fehlt("Protokoll öffnen"),
        _ => {}
    }
}
