//! Jeder gesicherte Stand ist neuer als der davor, auch wenn die Uhr zurückgestellt wird.
#![allow(clippy::unwrap_used)]

use chrono::{Duration, NaiveDate, NaiveDateTime};
use kern::anwenden;
use kern::auswahl::{Auswahl, AuswahlId, OrdnerWahl};
use kern::befehl::{Auftrag, Befehl};
use kern::zustand::{Zeit, Zustand};

fn uhr() -> NaiveDateTime {
    let tag = NaiveDate::from_ymd_opt(2026, 10, 25).unwrap();
    tag.and_hms_opt(2, 59, 0).unwrap()
}

#[test]
fn jede_gesicherte_aenderung_macht_den_stand_neuer() {
    let id = AuswahlId("a".into());
    let mut a = Auswahl::neu(id.clone(), uhr());
    a.ordner = vec![OrdnerWahl::neu("Fotos")];
    let b = Auswahl::neu(AuswahlId("b".into()), uhr());
    let mut z = Zustand::neu(
        Default::default(),
        vec![a, b.clone()],
        Zeit { ms: 0, uhr: uhr() },
    );
    let befehle = [
        Befehl::Umbenennen(id.clone(), "Flur".into()),
        Befehl::Rueckgaengig,
        Befehl::Umbenennen(id.clone(), "Küche".into()),
        Befehl::AuswahlEntfernen(id.clone()),
        Befehl::Rueckgaengig,
        Befehl::Weitermachen(id.clone()),
        Befehl::Startseite,
    ];
    let hier = |z: &Zustand| z.auswahlen.iter().find(|a| a.id == id).cloned();
    let mut zuletzt = hier(&z).unwrap();
    for (nr, befehl) in befehle.into_iter().enumerate() {
        // Die Uhr geht rückwärts.
        let ms = nr as u64 * 1000;
        let uhr = uhr() - Duration::minutes(nr as i64);
        let was = format!("{befehl:?}");
        let auftraege = anwenden(&mut z, befehl, Zeit { ms, uhr });
        let gesichert = auftraege.iter().any(
            |a| matches!(a, Auftrag::StandSichern(i) | Auftrag::StandSofortSichern(i) if *i == id),
        );
        let Some(jetzt) = hier(&z) else {
            continue;
        };
        assert_eq!(jetzt.neuer_als(&zuletzt), gesichert, "{was}");
        assert!(jetzt == zuletzt || gesichert, "{was}");
        zuletzt = jetzt;
    }
    assert!(zuletzt.folge >= 5);
    let andere = z.auswahlen.iter().find(|a| a.id == b.id);
    assert_eq!(andere, Some(&b), "nur die geänderte zählt");
}
