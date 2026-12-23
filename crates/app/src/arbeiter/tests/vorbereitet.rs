//! Eine vorbereitete Auswahl übersteht das Beenden, auch vor „Aussuchen starten“.

use super::*;

fn vorbereiten(t: &mut Test) {
    t.los(Befehl::NeueAuswahl);
    t.ziel_waehlen();
    t.los(Befehl::NameSetzen("Oma".into()));
    let fotos = t.ordner.path().join("fotos");
    t.los(Befehl::OrdnerHinzufuegen(vec![fotos]));
}

fn beenden(mut t: Test) -> Test {
    t.beenden(Duration::from_secs(20));
    t.post.warte_ende();
    Test::in_ordner(t.ordner)
}

#[test]
fn beenden_behaelt_die_vorbereitete_auswahl() {
    for gelesen in [true, false] {
        let mut t = Test::neu(&namen(3));
        vorbereiten(&mut t);
        if gelesen {
            t.bis("Ordner lesen", |t| !t.a().ordner.is_empty());
        }
        let mut t = beenden(t);
        assert_eq!(t.z.auswahlen.len(), 1, "gelesen: {gelesen}");
        let a = &t.z.auswahlen[0];
        let id = a.id.clone();
        assert_eq!((a.name.as_str(), a.ordner.len()), ("Oma", 1));
        t.los(Befehl::Weitermachen(id));
        t.bis("erstes Foto", |t| {
            let aktuell = t.z.aktuell().and_then(|id| t.z.foto(id));
            aktuell.is_some_and(|f| f.name == "bild0000")
        });
    }
}

#[test]
fn beenden_ohne_ordner_merkt_sich_nichts() {
    let mut t = Test::neu(&[]);
    t.los(Befehl::NeueAuswahl);
    t.los(Befehl::NameSetzen("Oma".into()));
    let t = beenden(t);
    assert!(t.z.auswahlen.is_empty());
}
