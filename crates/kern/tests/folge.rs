//! Jeder geänderte Stand ist neuer als der davor, auch wenn die Uhr zurückgestellt wird. Öffnen
//! und Ablegen zählen nicht.
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use chrono::{Duration, NaiveDate, NaiveDateTime};
use kern::anwenden;
use kern::auswahl::{Auswahl, AuswahlId, Entscheidung, FotoId, FotoStand, OrdnerWahl};
use kern::befehl::{Auftrag, Befehl, Hinweis, Meldung};
use kern::zustand::{Ansicht, Zeit, Zustand};

fn uhr() -> NaiveDateTime {
    let tag = NaiveDate::from_ymd_opt(2026, 10, 25).unwrap();
    tag.and_hms_opt(2, 59, 0).unwrap()
}

fn foto(nr: u32) -> FotoId {
    FotoId::neu(&format!("C:\\Fotos\\{nr}.jpg"), 1, i64::from(nr))
}

fn stand(entscheidung: Entscheidung) -> FotoStand {
    FotoStand {
        entscheidung: Some(entscheidung),
        ..FotoStand::default()
    }
}

fn auswahl() -> Auswahl {
    let mut a = Auswahl::neu(AuswahlId("a".into()), uhr());
    a.ordner = vec![OrdnerWahl::neu("Fotos")];
    a.fotos.insert(foto(1), stand(Entscheidung::Ja));
    a
}

/// Ein Programmlauf mit diesem Stand.
fn lauf(a: &Auswahl) -> Zustand {
    let jetzt = Zeit { ms: 0, uhr: uhr() };
    Zustand::neu(Default::default(), vec![a.clone()], jetzt)
}

fn los(z: &mut Zustand, befehl: Befehl) -> Vec<Auftrag> {
    let jetzt = z.jetzt;
    anwenden(z, befehl, jetzt)
}

fn umbenannt(a: &Auswahl, name: &str) -> Auswahl {
    let mut z = lauf(a);
    los(&mut z, Befehl::Umbenennen(a.id.clone(), name.into()));
    z.auswahlen.remove(0)
}

#[test]
fn jede_aenderung_macht_den_stand_neuer_oeffnen_nicht() {
    let a = auswahl();
    let id = a.id.clone();
    let b = Auswahl::neu(AuswahlId("b".into()), uhr());
    let mut z = Zustand::neu(Default::default(), vec![a, b], Zeit { ms: 0, uhr: uhr() });
    let andere = z.auswahlen[1].clone();
    let abgelegt = Meldung::Abgelegt {
        auswahl: id.clone(),
        foto: foto(1),
        datei: Some("1.jpg".into()),
    };
    let befehle = [
        (Befehl::Umbenennen(id.clone(), "Flur".into()), true),
        (Befehl::Rueckgaengig, true),
        (Befehl::Umbenennen(id.clone(), "Küche".into()), true),
        (Befehl::AuswahlEntfernen(id.clone()), false),
        (Befehl::Rueckgaengig, true),
        (Befehl::Gemeldet(abgelegt), false),
        (Befehl::Weitermachen(id.clone()), false),
        (Befehl::AnsichtOeffnen(Ansicht::Ordner), false),
        (Befehl::Startseite, false),
    ];
    let hier = |z: &Zustand| z.auswahlen.iter().find(|a| a.id == id).cloned();
    let mut zuletzt = hier(&z).unwrap();
    for (nr, (befehl, neuer)) in befehle.into_iter().enumerate() {
        // Die Uhr geht rückwärts.
        let ms = nr as u64 * 1000;
        let uhr = uhr() - Duration::minutes(nr as i64);
        let was = format!("{befehl:?}");
        anwenden(&mut z, befehl, Zeit { ms, uhr });
        let Some(jetzt) = hier(&z) else {
            continue;
        };
        assert!(jetzt.enthaelt(&zuletzt), "{was}");
        assert_eq!(!zuletzt.enthaelt(&jetzt), neuer, "{was}");
        assert_eq!(jetzt.neuer_als(&zuletzt), neuer, "{was}");
        zuletzt = jetzt;
    }
    let danach = z.auswahlen.iter().find(|a| a.id == andere.id);
    assert_eq!(danach, Some(&andere), "nur die geänderte zählt");
}

#[test]
fn getrennt_geaenderte_staende_enthalten_einander_nicht() {
    let a = umbenannt(&auswahl(), "Flur");
    let (links, rechts) = (umbenannt(&a, "links"), umbenannt(&a, "rechts"));
    assert_eq!(links.folge, rechts.folge);
    assert!(links.enthaelt(&a) && rechts.enthaelt(&a));
    assert!(!links.enthaelt(&rechts) && !rechts.enthaelt(&links));

    // auch nach vielen Programmläufen, ohne dass die Liste immer länger wird
    let mut spaet = links.clone();
    for nr in 0..80 {
        spaet = umbenannt(&spaet, &format!("Nr. {nr}"));
    }
    assert!(spaet.enthaelt(&links) || spaet.herkunft.len() == 50);
    assert!(!spaet.enthaelt(&rechts));
    assert_eq!(spaet.herkunft.len(), 50);
}

fn gemeldet(z: &mut Zustand, dort: &Auswahl, abweichend: bool) -> String {
    let meldung = Meldung::StandImZiel {
        stand: Box::new(dort.clone()),
        sicherung: PathBuf::from("a.sicherung-1.json"),
        abweichend,
    };
    let auftraege = los(z, Befehl::Gemeldet(meldung));
    let id = dort.id.clone();
    assert!(auftraege.contains(&Auftrag::StandSofortSichern(id.clone())));
    assert!(auftraege.contains(&Auftrag::Abgleichen(id)));
    let mut texte = auftraege.into_iter().filter_map(|a| match a {
        Auftrag::Hinweis(Hinweis::Fehler(text)) => Some(text),
        _ => None,
    });
    texte.next().unwrap_or_default()
}

#[test]
fn abweichender_stand_laesst_eigenes_gelten_und_fremde_bilder_liegen() {
    let basis = umbenannt(&auswahl(), "Flur");
    let mut dort = umbenannt(&basis, "dort");
    dort.fotos.insert(foto(1), stand(Entscheidung::Nein));
    dort.fotos.insert(foto(2), stand(Entscheidung::Ja));
    dort.fotos.get_mut(&foto(2)).unwrap().datei = Some("Quer/2.jpg".into());
    dort.fotos.insert(foto(3), stand(Entscheidung::Nein));
    let mut z = lauf(&umbenannt(&basis, "hier"));

    let text = gemeldet(&mut z, &dort, true);
    assert!(text.contains("sicherung-1"), "{text}");
    let a = z.auswahlen[0].clone();
    assert_eq!(a.name, "hier");
    assert_eq!(a.entscheidung(&foto(1)), Some(Entscheidung::Ja));
    let zwei = &a.fotos[&foto(2)];
    assert_eq!((zwei.entscheidung, zwei.bleibt), (None, true));
    assert_eq!(zwei.datei.as_deref(), Some("Quer/2.jpg"));
    assert!(!a.fotos.contains_key(&foto(3)));
    assert!(a.enthaelt(&dort) && !dort.enthaelt(&a));

    // Dieselbe Nachricht noch einmal ändert nichts mehr.
    assert_eq!(gemeldet(&mut z, &dort, true), "");
    assert_eq!(z.auswahlen[0], a);
}

#[test]
fn neuerer_stand_gilt_nur_wenn_hier_nichts_dazukam() {
    let basis = umbenannt(&auswahl(), "Flur");
    let dort = umbenannt(&basis, "dort");
    let mut z = lauf(&basis);
    gemeldet(&mut z, &dort, false);
    assert_eq!(z.auswahlen, std::slice::from_ref(&dort));

    // Hier wurde entschieden, während die Nachricht unterwegs war.
    let hier = umbenannt(&basis, "hier");
    let mut z = lauf(&hier);
    assert_eq!(gemeldet(&mut z, &dort, false), "");
    assert_eq!(z.auswahlen, [hier]);
}
