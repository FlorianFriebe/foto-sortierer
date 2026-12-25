//! Updates, Verknüpfungen, Problem melden, Protokoll (E44).

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ablage::orte::Orte;
use eframe::egui::ViewportCommand;
use kern::befehl::{Befehl, Hinweis, Meldung};
use kern::version::Version;
use system::absturz::Protokoll;
use system::update::{self, Fehler, Laufend, Quelle};
use system::verknuepfung::{self, Ziele};
use system::{aufzeichnung, melden, oeffnen};

use super::{Rueckweg, Werkzeug};

/// Was außerhalb des Fensters aufgehen soll.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Oeffnen {
    Protokoll(PathBuf),
    /// Die Meldung im Wortlaut, wie sie zu lesen war
    Meldung(String),
}

type Oeffner = dyn Fn(Oeffnen) -> io::Result<()> + Send + Sync;

/// Alles, was das Programm außerhalb seiner Daten anfasst: seine eigene Datei, Startmenü, Desktop,
/// Browser und Internet. Prüfungen setzen hier ihren Testordner ein.
#[derive(Clone)]
pub struct Umgebung {
    /// die laufende Programmdatei
    pub exe: PathBuf,
    pub quelle: Quelle,
    pub ziele: fn(&Path) -> io::Result<Ziele>,
    pub protokoll: Arc<Protokoll>,
    pub oeffner: Arc<Oeffner>,
    /// Einmal am Tag wird beim Start von allein gesucht.
    pub von_allein: bool,
    /// Nach dem Ende geht es mit der neuen Version weiter.
    pub neustart: Arc<AtomicBool>,
    pub laufend: Laufend,
}

fn uhr() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

impl Umgebung {
    /// Wie auf dem PC. `von_allein` gilt nicht, wenn nur der Start geprüft wird.
    pub fn echt(orte: &Orte, von_allein: bool) -> io::Result<Self> {
        Ok(Self {
            exe: std::env::current_exe()?,
            quelle: Quelle::github(),
            ziele: |_| Ziele::von_windows(),
            oeffner: Arc::new(|was| match was {
                Oeffnen::Meldung(text) => melden::oeffnen(&text),
                Oeffnen::Protokoll(datei) => {
                    oeffnen::datei(&datei).or_else(|_| aufzeichnung::zeigen(&datei))
                }
            }),
            von_allein,
            ..Self::in_ordner(orte)
        })
    }

    /// Für Prüfungen: Alles liegt bei den Daten des Programms, nichts geht ins Internet und nichts
    /// geht auf.
    pub fn in_ordner(orte: &Orte) -> Self {
        let protokoll = orte.protokoll();
        Self {
            exe: protokoll.with_file_name(update::DATEI),
            quelle: Quelle::auf_diesem_rechner(9),
            ziele: |exe| {
                let hier = exe.parent().unwrap_or(exe);
                Ok(Ziele {
                    programme: hier.join("Programme"),
                    verknuepfungen: vec![hier.join("Startmenü"), hier.join("Desktop")],
                })
            },
            protokoll: Arc::new(Protokoll::neu(protokoll, uhr)),
            oeffner: Arc::new(|_| Ok(())),
            von_allein: false,
            neustart: Arc::default(),
            laufend: Laufend::default(),
        }
    }

    /// Einmal, sobald das Fenster steht: Reste eines Updates wegräumen, einen Absturz melden, nach
    /// einer neuen Version sehen.
    pub fn beim_start(&self, weg: &Rueckweg) {
        let exe = self.exe.clone();
        weg.im_hintergrund(move |_| update::aufraeumen(&exe));
        if self.protokoll.war_abgestuerzt() {
            weg.befehl(Befehl::Gemeldet(Meldung::Abgestuerzt));
        }
        if self.von_allein {
            weg.befehl(Befehl::UpdateTaeglichSuchen);
        }
    }
}

pub fn ausfuehren(befehl: Befehl, w: &mut Werkzeug<'_>) {
    let u = w.umgebung.clone();
    match befehl {
        Befehl::VerknuepfungAnlegen => w.rueckweg.im_hintergrund(move |weg| {
            let angelegt =
                (u.ziele)(&u.exe).and_then(|ziele| verknuepfung::anlegen(&u.exe, &ziele));
            match angelegt {
                Ok(()) => weg.befehl(Befehl::Gemeldet(Meldung::VerknuepfungAngelegt)),
                Err(e) => weg.fehler(format!("Die Verknüpfung ließ sich nicht anlegen: {e}")),
            }
        }),
        Befehl::UpdateTaeglichSuchen => w.rueckweg.im_hintergrund(move |weg| {
            // Danach hat niemand gefragt. Ohne Internet bleibt es still.
            if let Ok(gefunden) = update::suchen(&u.quelle, &u.laufend) {
                gesucht(weg, gefunden.map(|a| a.version));
            }
        }),
        Befehl::UpdateSuchen => {
            w.rueckweg
                .im_hintergrund(move |weg| match update::suchen(&u.quelle, &u.laufend) {
                    Ok(gefunden) => gesucht(weg, gefunden.map(|a| a.version)),
                    Err(e) => gescheitert(weg, &e),
                })
        }
        Befehl::UpdateLaden => w.rueckweg.im_hintergrund(move |weg| {
            if let Err(e) = update_laden(&u, weg) {
                gescheitert(weg, &e);
            }
        }),
        Befehl::NeuStarten => {
            u.neustart.store(true, Ordering::Release);
            w.ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        Befehl::ProblemMelden => w.rueckweg.im_hintergrund(move |weg| {
            let version = Version::laufende().to_string();
            let text = melden::bericht(&version, &u.protokoll.ende());
            weg.befehl(Befehl::Gemeldet(Meldung::BerichtFertig(text)));
        }),
        Befehl::MeldungOeffnen(text) => {
            if let Err(e) = (u.oeffner)(Oeffnen::Meldung(text)) {
                let text = format!("Der Browser ließ sich nicht öffnen: {e}");
                w.hinweise.push(Hinweis::Fehler(text));
            }
        }
        Befehl::ProtokollOeffnen => {
            let datei = u.protokoll.datei().to_owned();
            if !datei.exists() {
                w.hinweise.push(Hinweis::KeinProtokoll);
            } else if let Err(e) = (u.oeffner)(Oeffnen::Protokoll(datei)) {
                let text = format!("Das Protokoll ließ sich nicht öffnen: {e}");
                w.hinweise.push(Hinweis::Fehler(text));
            }
        }
        _ => {}
    }
}

fn gesucht(weg: &Rueckweg, gefunden: Option<Version>) {
    weg.befehl(Befehl::Gemeldet(Meldung::UpdateGesucht(gefunden)));
}

fn gescheitert(weg: &Rueckweg, fehler: &Fehler) {
    tracing::warn!("{}", fehler.ursache());
    let text = fehler.to_string();
    weg.befehl(Befehl::Gemeldet(Meldung::UpdateGescheitert(text)));
}

/// Fragt noch einmal nach der neuesten: Seit der Suche kann eine neuere erschienen sein.
fn update_laden(u: &Umgebung, weg: &Rueckweg) -> Result<(), Fehler> {
    let ausgabe = update::suchen(&u.quelle, &u.laufend)?;
    gesucht(weg, ausgabe.as_ref().map(|a| a.version));
    let Some(ausgabe) = ausgabe else {
        return Ok(());
    };
    let melden = |prozent| weg.befehl(Befehl::Gemeldet(Meldung::UpdateLaedt(prozent)));
    update::laden(&u.quelle, &ausgabe, &u.exe, &u.laufend, melden)?;
    weg.befehl(Befehl::Gemeldet(Meldung::UpdateBereit(ausgabe.version)));
    Ok(())
}
