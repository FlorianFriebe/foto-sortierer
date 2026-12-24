//! Textstile als Datei ausgeben und einlesen (C34).

use std::fs::File;
use std::io::Read;
use std::path::Path;

use ablage::stand::datei::schreiben;
use kern::befehl::{Befehl, Meldung};
use kern::einstellungen::BenannterStil;
use kern::namen::bereinigt;
use kern::textstil::{self, ENDUNG};
use rfd::FileDialog;

use super::Werkzeug;
use super::ordner::{DIALOG, Offen};

/// Ein Textstil ist unter einem Kilobyte groß. Was viel größer ist, wird nicht erst geladen.
const HOECHSTENS: u64 = 1024 * 1024;

pub fn ausfuehren(befehl: Befehl, w: &mut Werkzeug<'_>) {
    let stil = match befehl {
        Befehl::StilAusgeben(nr) => match w.z.einstellungen.stile.get(nr) {
            Some(stil) => Some(stil.clone()),
            None => return,
        },
        _ => None,
    };
    let Some(offen) = Offen::neu(&DIALOG) else {
        return;
    };
    w.rueckweg.im_hintergrund(move |weg| {
        let _offen = offen;
        let dialog = FileDialog::new().add_filter("Textstil", &[ENDUNG]);
        if let Some(stil) = stil {
            let dialog = dialog
                .set_title("Textstil ausgeben")
                .set_file_name(vorschlag(&stil.name));
            if let Some(pfad) = dialog.save_file() {
                weg.befehl(ausgeben(&pfad, &stil));
            }
        } else if let Some(pfade) = dialog.set_title("Textstile einlesen").pick_files() {
            for pfad in pfade {
                weg.befehl(einlesen(&pfad));
            }
        }
    });
}

/// Dateiname, den der Dialog vorschlägt.
fn vorschlag(name: &str) -> String {
    let name = bereinigt(name);
    let name = if name.is_empty() { "Textstil" } else { &name };
    format!("{name}.{ENDUNG}")
}

fn ausgeben(pfad: &Path, stil: &BenannterStil) -> Befehl {
    let ergebnis = textstil::schreiben(stil)
        .and_then(|text| schreiben(pfad, text.as_bytes()).map_err(|fehler| fehler.to_string()));
    Befehl::Gemeldet(match ergebnis {
        Ok(()) => Meldung::StilAusgegeben(stil.name.clone()),
        Err(grund) => Meldung::Fehler(format!("{}: {grund}", dateiname(pfad))),
    })
}

fn einlesen(pfad: &Path) -> Befehl {
    let name = pfad.file_stem().unwrap_or_default().to_string_lossy();
    let inhalt = lesen(pfad).map_err(|fehler| fehler.to_string());
    match inhalt.and_then(|inhalt| textstil::lesen(&inhalt, &name)) {
        Ok(stil) => Befehl::StilEingelesen(Box::new(stil)),
        Err(grund) => Befehl::Gemeldet(Meldung::Fehler(format!("{}: {grund}", dateiname(pfad)))),
    }
}

/// Der Anfang reicht: Abgeschnitten ist eine zu große Datei kein gültiger Stil mehr.
fn lesen(pfad: &Path) -> std::io::Result<Vec<u8>> {
    let mut inhalt = Vec::new();
    File::open(pfad)?
        .take(HOECHSTENS)
        .read_to_end(&mut inhalt)?;
    Ok(inhalt)
}

fn dateiname(pfad: &Path) -> String {
    let name = pfad.file_name().unwrap_or(pfad.as_os_str());
    name.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use kern::einstellungen::mitgelieferte_stile;

    #[test]
    fn hinaus_und_wieder_herein() {
        let ordner = tempfile::tempdir().unwrap();
        for stil in mitgelieferte_stile() {
            let pfad = ordner.path().join(vorschlag(&stil.name));
            let gemeldet = Befehl::Gemeldet(Meldung::StilAusgegeben(stil.name.clone()));
            assert_eq!(ausgeben(&pfad, &stil), gemeldet);
            assert_eq!(einlesen(&pfad), Befehl::StilEingelesen(Box::new(stil)));
        }
    }

    #[test]
    fn eine_vorhandene_datei_geht_nicht_verloren() {
        let ordner = tempfile::tempdir().unwrap();
        let pfad = ordner.path().join("Meer.textstil");
        std::fs::write(&pfad, "alt").unwrap();
        ausgeben(&pfad, &mitgelieferte_stile()[0]);
        let dateien = std::fs::read_dir(ordner.path()).unwrap();
        let mut inhalte = dateien.map(|d| std::fs::read(d.unwrap().path()).unwrap());
        assert!(inhalte.any(|inhalt| inhalt == b"alt"));
    }

    #[test]
    fn aus_dem_vorgaenger() {
        let ordner = tempfile::tempdir().unwrap();
        let pfad = ordner.path().join("Urlaub.textstil");
        std::fs::write(
            &pfad,
            r#"{"font": 2, "size_pct": 4.4, "bg": 0, "upper": true}"#,
        )
        .unwrap();
        let Befehl::StilEingelesen(stil) = einlesen(&pfad) else {
            panic!("nicht gelesen");
        };
        assert_eq!(stil.name, "Urlaub");
        assert_eq!(stil.stil.groesse, 100);
        assert!(stil.stil.grossbuchstaben);
    }

    #[test]
    fn kaputte_werden_mit_grund_abgelehnt() {
        let ordner = tempfile::tempdir().unwrap();
        let gross = vec![b' '; HOECHSTENS as usize + 10];
        let faelle: [(&str, &[u8]); 4] = [
            ("leer.textstil", b""),
            ("bild.textstil", b"\xff\xd8\xff\xe0"),
            ("fremd.textstil", b"{\"a\": 1}"),
            ("gross.textstil", &gross),
        ];
        for (name, inhalt) in faelle {
            let pfad = ordner.path().join(name);
            std::fs::write(&pfad, inhalt).unwrap();
            let Befehl::Gemeldet(Meldung::Fehler(text)) = einlesen(&pfad) else {
                panic!("{name} wurde gelesen");
            };
            assert!(text.starts_with(&format!("{name}: ")) && text.len() > name.len() + 10);
        }
        assert!(matches!(
            einlesen(&ordner.path().join("fehlt.textstil")),
            Befehl::Gemeldet(Meldung::Fehler(_))
        ));
    }

    #[test]
    fn vorschlag_ist_ein_gueltiger_dateiname() {
        for name in ["Meer: blau/grün?", "", "...", "CON"] {
            let datei = vorschlag(name);
            assert!(!datei.contains([':', '/', '?']), "{datei}");
            assert!(datei.ends_with(".textstil") && datei.len() > ".textstil".len());
        }
    }
}
