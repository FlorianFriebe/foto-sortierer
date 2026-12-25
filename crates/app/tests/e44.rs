//! Updates, Verknüpfung, Absturz und Protokoll (E44) im ganzen Programm: echte Dateien in einem
//! Testordner, statt GitHub ein Server auf diesem Rechner, und nichts geht wirklich auf.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen
#![allow(clippy::disallowed_methods)] // schreibt nur in einen Ordner, der danach verschwindet

use std::{
    fs,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex, atomic::Ordering},
    time::{Duration, Instant},
};

use ablage::{orte::Orte, stand::Ablage};
use eframe::{
    App,
    egui::{Context, Event, Modifiers, PointerButton, RawInput, Rect, ViewportCommand, pos2, vec2},
};
use foto_sortierer_app::{
    auftraege::programm::{Oeffnen, Umgebung},
    programm::Programm,
    protokoll,
};
use kern::version::Version;
use oberflaeche::kennung;
use system::{absturz::Protokoll, update};

const ALT: &[u8] = b"MZ alte Version";
const NEU: &[u8] = b"MZ neue Version";
const SUMME: &str = "sha256:0c9f75010487fa9435a64793ddb80c37397e45dfae01e5bd36ac8a1fae8726d8";

const UPDATES: &str = "toast:Updates: kommt im fertigen Programm.";
const VERKNUEPFUNG: &str = "toast:Verknüpfung: kommt im fertigen Programm.";
const MELDEN: &str = "toast:Problem melden: kommt im fertigen Programm.";

/// Was der Server gerade antwortet, und was gefragt wurde.
#[derive(Clone)]
struct Antworten {
    summe: Option<&'static str>,
    datei: &'static [u8],
    /// So groß soll sie laut GitHub sein
    groesse: usize,
    /// Danach reißt die Verbindung ab
    bricht_ab: bool,
    /// Danach kommt nichts mehr
    haengt: bool,
    gefragt: Vec<String>,
}

/// GitHub im Kleinen
struct Server {
    port: u16,
    antworten: Arc<Mutex<Antworten>>,
}

impl Server {
    fn neu() -> Self {
        let tuer = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = tuer.local_addr().unwrap().port();
        let antworten = Arc::new(Mutex::new(Antworten {
            summe: Some(SUMME),
            datei: NEU,
            groesse: NEU.len(),
            bricht_ab: false,
            haengt: false,
            gefragt: vec![],
        }));
        let hier = antworten.clone();
        std::thread::spawn(move || {
            for gast in tuer.incoming().flatten() {
                let hier = hier.clone();
                std::thread::spawn(move || antworten_geben(gast, &hier));
            }
        });
        Self { port, antworten }
    }

    fn stellen(&self, wie: impl FnOnce(&mut Antworten)) {
        wie(&mut self.antworten.lock().unwrap());
    }

    fn gefragt(&self) -> Vec<String> {
        self.antworten.lock().unwrap().gefragt.clone()
    }
}

fn antworten_geben(mut gast: TcpStream, antworten: &Mutex<Antworten>) {
    let mut frage = Vec::new();
    let mut platz = [0; 1024];
    while !frage.ends_with(b"\r\n\r\n") {
        match gast.read(&mut platz) {
            Ok(n) if n > 0 => frage.extend_from_slice(&platz[..n]),
            _ => return,
        }
    }
    let frage = String::from_utf8(frage).unwrap();
    let weg = frage.split(' ').nth(1).unwrap().to_owned();
    let a = {
        let mut a = antworten.lock().unwrap();
        a.gefragt.push(weg.clone());
        a.clone()
    };
    let kopf = |laenge| format!("HTTP/1.1 200 OK\r\nContent-Length: {laenge}\r\n\r\n");
    let _ = match weg.as_str() {
        "/latest" => {
            let summe = a.summe.map_or("null".into(), |s| format!("\"{s}\""));
            let text = format!(
                r#"{{"tag_name":"v9.8.7","draft":false,"prerelease":false,"assets":[
                {{"name":"Foto-Sortierer.exe","size":{},"digest":{summe}}}]}}"#,
                a.groesse
            );
            gast.write_all((kopf(text.len()) + &text).as_bytes())
        }
        "/download/v9.8.7/Foto-Sortierer.exe" => {
            let bis = if a.bricht_ab || a.haengt {
                a.datei.len() / 3
            } else {
                a.datei.len()
            };
            let _ = gast.write_all(kopf(a.datei.len()).as_bytes());
            let _ = gast.write_all(&a.datei[..bis]);
            if a.haengt {
                // Bis curl geht
                let _ = gast.read(&mut platz);
            }
            Ok(())
        }
        _ => gast.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n"),
    };
}

/// Ein Rechner: Dort liegen Programm, Daten, Startmenü und Desktop, alles im Testordner.
struct Rechner {
    ordner: tempfile::TempDir,
    port: u16,
    /// Was im Browser oder Editor aufgegangen wäre
    offen: Arc<Mutex<Vec<Oeffnen>>>,
}

impl Rechner {
    fn neu(port: u16) -> Self {
        let r = Self {
            ordner: tempfile::tempdir().unwrap(),
            port,
            offen: Arc::default(),
        };
        fs::create_dir_all(r.exe().parent().unwrap()).unwrap();
        fs::write(r.exe(), ALT).unwrap();
        r
    }

    fn orte(&self) -> Orte {
        Orte::in_ordner(self.ordner.path().join("Daten"))
    }

    fn neben(&self, name: &str) -> PathBuf {
        self.ordner.path().join("Downloads").join(name)
    }

    fn exe(&self) -> PathBuf {
        self.neben("Foto-Sortierer.exe")
    }

    /// Dateien neben dem Programm, es selbst eingeschlossen
    fn daneben(&self) -> Vec<String> {
        let dateien = fs::read_dir(self.exe().parent().unwrap()).unwrap();
        let mut namen: Vec<_> = dateien
            .map(|d| d.unwrap().file_name().into_string().unwrap())
            .collect();
        namen.sort();
        namen
    }

    fn umgebung(&self, von_allein: bool) -> Umgebung {
        let offen = self.offen.clone();
        Umgebung {
            exe: self.exe(),
            quelle: update::Quelle::auf_diesem_rechner(self.port),
            oeffner: Arc::new(move |was| {
                offen.lock().unwrap().push(was);
                Ok(())
            }),
            von_allein,
            ..Umgebung::in_ordner(&self.orte())
        }
    }

    fn starten(&self, von_allein: bool) -> Lauf {
        let (orte, umgebung) = (self.orte(), self.umgebung(von_allein));
        let ctx = Context::default();
        kennung::aufzeichnen(&ctx);
        let geladen = Ablage::laden(orte.clone());
        let p = Programm::starten(&orte, geladen, &ctx, umgebung.clone()).unwrap();
        let mut lauf = Lauf {
            p,
            ctx,
            rahmen: eframe::Frame::_new_kittest(),
            umgebung,
            zeit: 0.0,
            fenster: vec![],
        };
        lauf.ruhen();
        lauf
    }
}

/// Einmal das Programm, vom Start bis zum Ende
struct Lauf {
    p: Programm,
    ctx: Context,
    rahmen: eframe::Frame,
    umgebung: Umgebung,
    zeit: f64,
    /// Was das Fenster von Windows tun sollte
    fenster: Vec<ViewportCommand>,
}

impl Lauf {
    fn bild(&mut self, events: Vec<Event>) {
        self.zeit += 1.0 / 60.0;
        let eingabe = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 788.0))),
            time: Some(self.zeit),
            events,
            ..Default::default()
        };
        let mut aus = self.ctx.run_ui(eingabe, |ui| {
            self.p.logic(ui.ctx(), &mut self.rahmen);
            self.p.ui(ui, &mut self.rahmen);
        });
        aus.textures_delta.clear();
        let fenster = aus.viewport_output.into_values();
        self.fenster.extend(fenster.flat_map(|f| f.commands));
    }

    fn ruhen(&mut self) {
        for _ in 0..40 {
            self.bild(vec![]);
        }
    }

    fn texte(&self) -> Vec<String> {
        let teile = kennung::aufgezeichnet(&self.ctx).into_iter();
        teile.filter_map(|m| Some(m.text?.text)).collect()
    }

    fn steht_da(&self, text: &str) -> bool {
        self.texte().iter().any(|t| t == text)
    }

    #[track_caller]
    fn bis(&mut self, text: &str) {
        let beginn = Instant::now();
        while !self.steht_da(text) {
            let warten = beginn.elapsed() < Duration::from_secs(30);
            assert!(warten, "„{text}“ fehlt: {:?}", self.texte());
            std::thread::sleep(Duration::from_millis(5));
            self.bild(vec![]);
        }
        // Was gerade aufgeht, steht erst jetzt an seinem Platz
        self.ruhen();
    }

    #[track_caller]
    fn klick(&mut self, teil: &str) {
        let teile = kennung::aufgezeichnet(&self.ctx);
        let da = teile.iter().find(|m| m.teil == teil);
        let pos = da.unwrap_or_else(|| panic!("{teil} fehlt")).lage.center();
        self.bild(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.bild(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        // Die Maus soll keine Meldung festhalten
        self.bild(vec![Event::PointerMoved(pos2(4.0, 300.0))]);
        self.bild(vec![]);
    }

    fn ueber_das_programm(&mut self) {
        self.klick("einst");
        self.ruhen();
        self.klick("ek:ueber");
        self.ruhen();
    }

    fn beenden(mut self) {
        self.p.on_exit(None);
    }
}

fn lesen(pfad: &Path) -> Vec<u8> {
    fs::read(pfad).unwrap()
}

/// Wartet auf einen Faden, der nur Dateien ändert.
#[track_caller]
fn warten(was: &str, fertig: impl Fn() -> bool) {
    let beginn = Instant::now();
    while !fertig() {
        assert!(beginn.elapsed() < Duration::from_secs(30), "{was}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Von der Suche beim Start bis zum nächsten Start mit der neuen Version.
#[test]
fn neue_version_melden_laden_neu_starten() {
    let server = Server::neu();
    let r = Rechner::neu(server.port);
    let mut l = r.starten(true);
    l.bis("Version 9.8.7 ist da.");
    assert_eq!(server.gefragt(), ["/latest"]);
    assert_eq!(lesen(&r.exe()), ALT, "ohne Klick wird nichts geladen");
    l.beenden();

    // Am selben Tag wird nicht noch einmal gefragt, der Hinweis ist trotzdem da
    let mut l = r.starten(true);
    l.bis("Version 9.8.7 ist da.");
    assert_eq!(server.gefragt().len(), 1);

    l.klick("update:laden");
    l.bis("Version 9.8.7 ist bereit.");
    assert_eq!(lesen(&r.exe()), NEU);
    // Die laufende Fassung bleibt bis zum nächsten Start
    assert_eq!(
        r.daneben(),
        ["Foto-Sortierer.alt.exe", "Foto-Sortierer.exe"]
    );
    assert_eq!(lesen(&r.neben("Foto-Sortierer.alt.exe")), ALT);

    assert!(!l.umgebung.neustart.load(Ordering::Acquire));
    l.klick("update:neustart");
    assert!(l.umgebung.neustart.load(Ordering::Acquire));
    assert!(l.fenster.contains(&ViewportCommand::Close));
    l.beenden();

    let l = r.starten(false);
    warten("aufgeräumt", || r.daneben() == ["Foto-Sortierer.exe"]);
    assert_eq!(lesen(&r.exe()), NEU);
    l.beenden();
}

/// Was danach zu lesen ist, und was der Server dafür anders macht
type Fall = (&'static str, fn(&mut Antworten));

/// Was nicht passt, wird verworfen. Das laufende Programm bleibt unberührt, und es geht weiter.
#[test]
fn falsches_und_abgebrochenes_laesst_das_programm_wie_es_ist() {
    let server = Server::neu();
    let r = Rechner::neu(server.port);
    let mut l = r.starten(false);
    l.ueber_das_programm();
    l.klick(UPDATES);
    l.bis("Version 9.8.7 laden");
    let gut = server.antworten.lock().unwrap().clone();
    let falsch = "Die geladene Datei stimmt nicht mit der Prüfsumme überein und wurde verworfen.";
    let faelle: [Fall; 5] = [
        (falsch, |a| {
            a.summe =
                Some("sha256:0000000000000000000000000000000000000000000000000000000000000000");
        }),
        (falsch, |a| a.datei = b"MZ andere Datei"),
        (falsch, |a| a.datei = b"<html>kaputt"),
        (
            "Zu dieser Version fehlt die Prüfsumme. Sie wurde nicht geladen.",
            |a| a.summe = None,
        ),
        (
            "Das Laden ist abgebrochen. Du kannst es jederzeit noch einmal versuchen.",
            |a| a.bricht_ab = true,
        ),
    ];
    for (text, stellen) in faelle {
        server.stellen(|a| *a = gut.clone());
        server.stellen(stellen);
        l.klick(UPDATES);
        l.bis(text);
        assert_eq!(lesen(&r.exe()), ALT, "{text}");
        assert_eq!(r.daneben(), ["Foto-Sortierer.exe"], "{text}");
        // Kein Fenster, das jemand wegklicken muss, und es geht gleich noch einmal
        assert!(l.steht_da("Version 9.8.7 laden"));
        l.zeit += 10.0;
        l.ruhen();
        assert!(!l.steht_da(text), "{text}");
    }
    server.stellen(|a| *a = gut.clone());
    l.klick(UPDATES);
    l.bis("Neu starten");
    assert_eq!(lesen(&r.exe()), NEU);
    l.beenden();
}

#[test]
fn ohne_internet_bleibt_es_ruhig() {
    // Hier hört niemand zu
    let frei = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = frei.local_addr().unwrap().port();
    drop(frei);
    let r = Rechner::neu(port);
    let mut l = r.starten(true);
    // So lange, bis auch die Suche beim Start gescheitert ist
    l.ueber_das_programm();
    let vorher = l.texte();
    l.klick(UPDATES);
    let satz = "GitHub ist gerade nicht zu erreichen. Versuch es später noch einmal.";
    assert!(
        !vorher.iter().any(|t| t == satz),
        "danach hat niemand gefragt"
    );
    l.bis(satz);
    assert!(l.steht_da("Jetzt suchen"));
    assert_eq!(lesen(&r.exe()), ALT);
    l.beenden();
}

#[test]
fn wer_mitten_im_laden_schliesst_behaelt_die_alte_version() {
    let server = Server::neu();
    // So viel, dass curl den Anfang schon auf die Platte schreibt
    static GROSS: [u8; 90_000] = [b'M'; 90_000];
    server.stellen(|a| (a.haengt, a.datei, a.groesse) = (true, &GROSS, GROSS.len()));
    let r = Rechner::neu(server.port);
    let mut l = r.starten(false);
    l.ueber_das_programm();
    l.klick(UPDATES);
    l.bis("Version 9.8.7 laden");
    l.klick(UPDATES);
    warten("angefangen", || server.gefragt().len() == 3);
    // Wie viel curl schon abgelegt hat, hängt von seinem Puffer ab
    let laeuft = |l: &Lauf| {
        let mut texte = l.texte().into_iter();
        texte.any(|t| t.starts_with("Lädt … ") && t != "Lädt … 0 %")
    };
    let beginn = Instant::now();
    while !laeuft(&l) {
        assert!(
            beginn.elapsed() < Duration::from_secs(30),
            "{:?}",
            l.texte()
        );
        std::thread::sleep(Duration::from_millis(5));
        l.bild(vec![]);
    }
    l.beenden();
    warten("weggeräumt", || r.daneben() == ["Foto-Sortierer.exe"]);
    assert_eq!(lesen(&r.exe()), ALT);
}

const GEHEIM: [&str; 9] = [
    "Jörg", "Müller", "Users", "NAS", "Zoë", "Straße", "IMG_0042", "Hochzeit", "\\",
];

/// Läuft nur als Kind der nächsten Prüfung, ein Absturz gilt ja für das ganze Programm.
#[test]
#[ignore = "stürzt ab, wird von absturz_wird_beim_naechsten_start_gemeldet gestartet"]
fn stuerzt_ab() {
    let Some(ordner) = std::env::var_os("E44_ORDNER") else {
        return;
    };
    let orte = Orte::in_ordner(PathBuf::from(ordner));
    protokoll::einrichten(&Umgebung::in_ordner(&orte).protokoll);
    tracing::warn!(r"\\NAS-Müller\Straße\IMG_0042.jpg: Die Datei ist beschädigt.");
    tracing::info!("nur nebenbei");
    // Der Faden mit dem Fenster heißt so
    let haupt = std::thread::Builder::new().name("main".into());
    let absturz = || panic!(r"C:\Users\Jörg Müller\Hochzeit von Zoë\IMG_0042.jpg");
    haupt.spawn(absturz).unwrap().join().unwrap_err();
}

#[test]
fn absturz_wird_beim_naechsten_start_gemeldet() {
    let r = Rechner::neu(9);
    let kind = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "stuerzt_ab", "--ignored"])
        .env("E44_ORDNER", r.ordner.path().join("Daten"))
        .output()
        .unwrap();
    assert!(kind.status.success(), "{kind:?}");
    let aufgezeichnet = fs::read_to_string(r.orte().protokoll()).unwrap();
    assert_eq!(aufgezeichnet.lines().count(), 2, "{aufgezeichnet}");
    for text in [r"\\NAS-Müller\Straße\IMG_0042.jpg", "ABSTURZ", "Hochzeit"] {
        assert!(aufgezeichnet.contains(text), "{text}: {aufgezeichnet}");
    }

    let mut l = r.starten(false);
    l.bis("Das Programm ist zuletzt abgestürzt.");
    l.klick("absturz:melden");
    l.bis("Auf GitHub öffnen");
    let texte = l.texte();
    let bericht = texte.iter().find(|t| t.contains("Letzte Fehler:")).unwrap();
    let kopf = format!("Version {}, ", Version::laufende());
    assert!(bericht.starts_with(&kopf), "{bericht}");
    assert!(
        bericht.contains("\n- Absturz: Anderer Fehler\n- Foto beschädigt"),
        "{bericht}"
    );
    for geheim in GEHEIM {
        assert!(!bericht.contains(geheim), "{geheim} in {bericht}");
    }
    assert_eq!(*r.offen.lock().unwrap(), [], "von allein geht nichts auf");
    l.klick("melden:github");
    let soll = Oeffnen::Meldung(bericht.clone());
    assert_eq!(*r.offen.lock().unwrap(), [soll], "genau, was zu lesen war");
    l.beenden();

    let l = r.starten(false);
    assert!(
        !l.steht_da("Das Programm ist zuletzt abgestürzt."),
        "nur einmal"
    );
    l.beenden();
}

#[test]
fn protokoll_oeffnen() {
    let r = Rechner::neu(9);
    let mut l = r.starten(false);
    l.ueber_das_programm();
    l.klick(MELDEN);
    l.bis("Protokoll öffnen");
    assert!(
        l.texte()
            .iter()
            .any(|t| t.ends_with("Keine Fehler aufgezeichnet."))
    );
    l.klick("melden:protokoll");
    l.bis("Es gibt noch kein Protokoll. Bisher ist nichts schiefgegangen.");
    assert_eq!(*r.offen.lock().unwrap(), []);

    let datei = r.orte().protokoll();
    Protokoll::neu(datei.clone(), || "heute".into()).fehler("Etwas ging schief.");
    l.klick("melden:protokoll");
    assert_eq!(*r.offen.lock().unwrap(), [Oeffnen::Protokoll(datei)]);
    l.beenden();
}

/// Nur im Testordner, nie im echten Startmenü oder auf dem echten Desktop
#[test]
fn verknuepfung_anlegen() {
    let r = Rechner::neu(9);
    let ziele = (r.umgebung(false).ziele)(&r.exe()).unwrap();
    for ziel in ziele.verknuepfungen.iter().chain([&ziele.programme]) {
        assert!(ziel.starts_with(r.ordner.path()), "{}", ziel.display());
    }
    for ordner in ["Startmenü", "Desktop"] {
        fs::create_dir_all(r.neben(ordner)).unwrap();
    }
    let mut l = r.starten(false);
    l.ueber_das_programm();
    l.klick(VERKNUEPFUNG);
    if cfg!(windows) {
        l.bis("Der Foto-Sortierer liegt jetzt auf dem Desktop und im Startmenü.");
        for ordner in ["Startmenü", "Desktop"] {
            assert!(r.neben(ordner).join("Foto-Sortierer.lnk").exists());
        }
        let programm = r.neben("Programme/Foto-Sortierer/Foto-Sortierer.exe");
        assert_eq!(lesen(&programm), ALT);
    } else {
        l.bis("Die Verknüpfung ließ sich nicht anlegen: unsupported");
    }
    assert_eq!(lesen(&r.exe()), ALT, "die eigene Datei bleibt, wo sie ist");
    l.beenden();
}

/// Veröffentlicht wird nur, wenn der Besitzer es will, und unter dem Namen, den das Update sucht.
#[test]
fn ausgabe_laeuft_nur_auf_wunsch_des_besitzers() {
    let text = include_str!("../../../.github/workflows/ausgabe.yml").replace('\r', "");
    let zeilen: Vec<_> = text.lines().collect();
    let block = |kopf: &str| -> Vec<&str> {
        let ab = zeilen.iter().position(|z| *z == kopf).unwrap() + 1;
        let rest = zeilen[ab..].iter().copied();
        rest.take_while(|z| z.starts_with(' ')).collect()
    };
    let ausloeser = [
        "  workflow_dispatch:",
        "  push:",
        "    tags: [\"v[0-9]+.[0-9]+.[0-9]+\"]",
    ];
    assert_eq!(block("on:"), ausloeser);
    assert_eq!(block("permissions:"), ["  contents: read"]);
    assert_eq!(text.matches(": write").count(), 1);
    let besitzer = "github.actor == github.repository_owner";
    let jobs = zeilen
        .iter()
        .filter(|z| z.starts_with("    runs-on:"))
        .count();
    assert_eq!((jobs, text.matches(besitzer).count()), (2, jobs));
    let (_, veroeffentlichen) = text.split_once("  veroeffentlichen:\n").unwrap();
    let nur = "if: github.event_name == 'push' && github.ref_type == 'tag' && ";
    assert!(veroeffentlichen.contains(nur) && veroeffentlichen.contains("contents: write"));
    assert!(!veroeffentlichen.contains("actions/checkout"));
    assert!(text.contains(&format!("  DATEI: {}\n", update::DATEI)));
    let fremd = |z: &&&str| z.contains("uses: ") && !z.contains("uses: actions/");
    assert_eq!(zeilen.iter().filter(fremd).count(), 0);
}
