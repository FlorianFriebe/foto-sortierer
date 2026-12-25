//! Jede Handlung als Befehl, dazu Aufträge an die Arbeiter und Meldungen von dort.

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::auswahl::{
    AblageEinst, Ablauf, Auswahl, AuswahlId, Datumsformat, Entscheidung, Farbe, FotoId, Hilfslinie,
    Lage, Licht, Rahmen, Rand, Sammeln, TextStil, TextTeil, Zeitraum,
};
use crate::einstellungen::{BenannterStil, Einstellungen, Fenstergroesse};
use crate::kontrolle::Grund;
use crate::version::Version;
use crate::zustand::{Ansicht, Bereich, Filter, FotoInfo, Werkzeug};

/// Alles, was man im Programm tun kann. Knopf, Taste und Geste erzeugen denselben Befehl.
/// In Klammern steht die Zeile der Funktionsliste.
#[derive(Clone, Debug, PartialEq)]
pub enum Befehl {
    // ---- Start und Weitermachen ----
    /// Neue Auswahl anfangen (G1, N27)
    NeueAuswahl,
    /// Haus: pausieren und zur Startseite (S11)
    Startseite,
    /// Karte antippen (S12)
    Weitermachen(AuswahlId),
    /// (S13)
    Umbenennen(AuswahlId, String),
    /// Aus der Liste nehmen, fertige Bilder bleiben (S13)
    AuswahlEntfernen(AuswahlId),
    /// „Ordner suchen“ auf der Karte: Windows-Dialog für den neuen Ort des Quellordners `alt`.
    /// `alt` ist sein Pfad, wie er in der Auswahl steht.
    OrdnerErsetzenSuchen {
        auswahl: AuswahlId,
        alt: String,
    },
    /// Der Quellordner `alt` liegt jetzt in `neu`. Ersetzt wird er erst, wenn dort mindestens ein
    /// entschiedenes Foto wiedergefunden ist.
    OrdnerErsetzen {
        auswahl: AuswahlId,
        alt: String,
        neu: PathBuf,
    },
    /// Einen der drei Schritte oben öffnen (S46)
    AnsichtOeffnen(Ansicht),
    /// Stand des Bilderrahmen-Swipers (N10)
    VorgaengerUebernehmen,

    // ---- Ordner ----
    /// Windows-Dialog zum Aussuchen eines Ordners (S1)
    OrdnerSuchen,
    /// auch durch Ziehen aus dem Explorer (S1)
    OrdnerHinzufuegen(Vec<PathBuf>),
    /// (S3)
    OrdnerUmschalten(String),
    /// (S4)
    NurDiesenStarten(String),
    /// Foto eines Ordners groß ansehen, ohne es auszuwählen (S5)
    OrdnerFotoZeigen {
        ordner: String,
        foto: FotoId,
    },
    /// (S6)
    OrdnerExportieren(String),
    /// (S7)
    NeinsNochmal(String),
    /// (S8)
    GanzVonVorn(String),
    /// (S9)
    OrdnerEntfernen(String),
    /// (S10)
    Starten,

    // ---- Angaben zur Auswahl ----
    NameSetzen(String),
    /// (N1)
    ZeitraumSetzen(Zeitraum),
    /// (N2)
    SammelnSetzen(Sammeln),
    /// (N3)
    RahmenSetzen(Rahmen),
    RahmenMerken(Rahmen),
    /// Nummer in den eigenen Rahmen
    RahmenEntfernen(usize),
    VolleAufloesung(bool),
    /// (N4)
    ZielmengeAn(bool),
    ZielmengeSetzen(u32),
    /// (N5)
    AblaufSetzen(Ablauf),
    /// (N6)
    ZielordnerSuchen,
    ZielordnerSetzen(String),
    /// Nach einem vollen oder gesperrten Zielordner: ablegen, was noch aussteht
    NochEinmalAblegen,
    /// Zielordner, Dateiname, Qualität (N6 bis N8)
    AblageSetzen(AblageEinst),
    /// (N9). `None` nimmt die aktive Auswahl, `Some` eine bestimmte von der Startseite.
    VorlageMerken(Option<AuswahlId>, String),
    VorlageAnwenden(usize),
    VorlageEntfernen(usize),

    // ---- Aussuchen ----
    /// (S15, S16)
    Entscheiden(Entscheidung),
    /// (S17)
    Rueckgaengig,
    /// Klick in der Vorschauleiste (S18, S19)
    FotoZeigen(FotoId),
    /// Foto kurz groß laden, ohne es auszuwählen oder zu öffnen (S20, S49). `None` lädt wieder das
    /// aktuelle Foto und seine Nachfolger.
    VorschauFotoZeigen(Option<FotoId>),
    /// Klick in der Ordnerliste (S21)
    ZuOrdnerSpringen(String),
    /// (S21, S41)
    OrtSetzen {
        ordner: String,
        ort: String,
    },
    /// (N12)
    Vollansicht(bool),
    /// Esc: schließt immer nur das Oberste
    Schliessen,

    // ---- Ähnliche vergleichen (S22) ----
    VergleichOeffnen,
    VergleichWaehlen(FotoId),
    VergleichGross(Option<FotoId>),
    VergleichBlaettern(i32),
    VergleichFertig,

    // ---- Zweiter Durchgang (S44, S45) ----
    ZweiterDurchgang,
    ZweiterDurchgangBeenden,

    // ---- Werkzeuge ----
    WerkzeugOeffnen(Werkzeug),
    /// noch einmal gedrückt schließt es wieder
    WerkzeugUmschalten(Werkzeug),
    WerkzeugSchliessen,
    /// Vierteldrehungen, positiv nach rechts (S26)
    Drehen(i8),
    /// Taste H (S27)
    LageWechseln,
    /// Taste F (S28)
    GanzUmschalten,
    LageSetzen(Lage),
    /// (N15)
    FormSetzen(Option<[f32; 2]>),
    FormMerken([f32; 2]),
    FormEntfernen(usize),
    /// Lage des Ausschnitts, 0 bis 1 (S29)
    MitteSetzen([f32; 2]),
    /// 1 bis 8 (S30)
    ZoomSetzen(f32),
    ZoomMal(f32),
    /// (S31, S38)
    Zuruecksetzen,
    /// (S33)
    RandSetzen(Rand),
    RandFuerNeue(Rand),
    /// Grad (S34)
    BegradigenSetzen(f32),
    /// (S35)
    HorizontFinden,
    /// Linie ziehen an oder aus (S36)
    HorizontZeichnen(bool),
    /// Die Linie ist gezogen: ihre Neigung in Grad, −45 bis 45 (S36)
    HorizontGezogen(f32),
    /// (S37)
    AutomatischUmschalten,
    /// (S38, N16)
    LichtSetzen(Licht),
    /// (S39)
    HilfslinieSetzen(Hilfslinie),
    HilfslinieWechseln,
    HilfslinieDrehen,
    /// (N17)
    VorherZeigen(bool),
    /// auf ähnliche Fotos (N18)
    AufAehnlicheUebertragen,
    /// Licht auf den ganzen Ordner (N18)
    LichtAufOrdner,

    // ---- Text ----
    /// Datum, Ort oder Notiz antippen (S40, S41)
    TextTeilTippen(TextTeil),
    DatumsformatSetzen(Datumsformat),
    /// (S41)
    NotizSetzen(String),
    /// Schrift, Hintergrund, Textbox (S42, N21, N22)
    StilSetzen(TextStil),
    /// wie `StilSetzen`, dazu eine Meldung mit dem Namen
    StilAnwenden(Box<BenannterStil>),
    StilMerken(String),
    StilUmbenennen(usize, String),
    /// Nummer in den gemerkten Stilen
    StilEntfernen(usize),
    /// eigener Stil für den Ordner des Fotos, `None` nimmt wieder den der Auswahl
    StilFuerOrdner(Option<TextStil>),
    StilAusgeben(usize),
    StilEinlesen,
    /// aus einer Datei, kommt zu den gemerkten dazu
    StilEingelesen(Box<BenannterStil>),
    /// (N20)
    TextplatzSetzen([f32; 2]),
    /// (N23)
    FarbeMerken(Farbe),

    // ---- Ansehen ----
    /// (S47)
    FilterSetzen(Filter),
    /// Strg+Klick (S48)
    Markieren(FotoId),
    /// Umschalt+Klick
    MarkierenBis(FotoId),
    AlleMarkieren,
    MarkierungAufheben,
    /// (S49)
    GrossZeigen(FotoId),
    GrossBlaettern(i32),
    /// (S50)
    Nachbearbeiten(FotoId, Werkzeug),
    /// (S51)
    BildEntfernen(FotoId),
    /// Markierte, sonst alle Gezeigten (S51)
    BilderEntfernen,
    /// Markierte, sonst alle Gezeigten (S52)
    Exportieren,
    /// Der Ordner dafür ist gewählt. Kopiert werden die fertigen Bilder dieser Fotos.
    ExportierenNach {
        auswahl: AuswahlId,
        fotos: Vec<FotoId>,
        ort: PathBuf,
    },
    /// Was schon kopiert ist, bleibt.
    ExportAbbrechen,
    /// Beginnt in der großen Ansicht mit dem Bild, das dort zu sehen ist (S53).
    Diashow(bool),
    DiashowAnhalten(bool),
    /// (S54)
    ZielordnerOeffnen,

    // ---- Rund ums Programm ----
    /// (G13, G5, G7, N26)
    EinstellungenOeffnen(Bereich),
    /// (G2, G3, G6, N14, N24, N25, N27)
    EinstellungenSetzen(Box<Einstellungen>),
    /// Schritte zu 10 %, 0 setzt zurück (G3)
    Schriftgroesse(i8),
    /// (S18)
    VorschauleisteUmschalten,
    /// (G4)
    VollbildUmschalten,
    /// für den nächsten Start
    FensterMerken(Fenstergroesse),
    /// (G7)
    EinfuehrungZeigen(bool),
    /// (G8)
    VerknuepfungAnlegen,
    /// (G9)
    UpdateSuchen,
    /// beim Start, höchstens einmal am Tag und ohne ein Wort, wenn es nicht geht
    UpdateTaeglichSuchen,
    UpdateLaden,
    /// Der Hinweis auf der Startseite verschwindet bis zum nächsten Start.
    UpdateSpaeter,
    /// Beendet das Programm und startet die neue Version.
    NeuStarten,
    /// Zeigt zuerst, was in der Meldung steht (G10)
    ProblemMelden,
    /// Öffnet genau den gezeigten Text auf GitHub. Absenden muss ihn der Mensch selbst.
    MeldungOeffnen(String),
    /// Der Hinweis auf den Absturz ist gelesen (G11)
    AbsturzGelesen,
    /// (G12)
    ProtokollOeffnen,
    /// (N28)
    AnCollageGeben,

    /// Ein Arbeiter ist fertig
    Gemeldet(Meldung),
}

/// Ergebnis eines Arbeiters.
#[derive(Clone, Debug, PartialEq)]
pub enum Meldung {
    /// Zu jedem Pfad der Ordner, der gemeint ist: er selbst oder bei einer Datei der darum. Kommt
    /// auch, wenn erst das Lesen zeigt, dass ein gemerkter Pfad eine Datei ist.
    OrdnerGeklaert(Vec<(PathBuf, PathBuf)>),
    OrdnerGelesen {
        ordner: String,
        fotos: Vec<FotoInfo>,
        /// gerade hinzugefügt, für diese Auswahl
        neu_fuer: Option<AuswahlId>,
    },
    /// Ein Quellordner ließ sich nicht lesen. `fehlt` unterscheidet „nicht da“ von anderen Fehlern.
    OrdnerNichtErreichbar {
        ordner: String,
        fehlt: bool,
        grund: String,
    },
    /// Der Ordner, der in dieser Auswahl `alt` ersetzen soll, ist gelesen
    ErsatzGelesen {
        auswahl: AuswahlId,
        alt: String,
        ordner: String,
        fotos: Vec<FotoInfo>,
    },
    /// Aufnahmedaten, Ähnlichkeit oder Vorschlag sind da
    FotoAusgewertet(FotoInfo),
    /// Dasselbe für viele Fotos, danach wird nur einmal geordnet
    FotosAusgewertet(Vec<FotoInfo>),
    /// `None`: kein Horizont gefunden
    HorizontGefunden {
        foto: FotoId,
        grad: Option<f32>,
    },
    /// Fertiges Bild geschrieben oder umbenannt
    Abgelegt {
        auswahl: AuswahlId,
        foto: FotoId,
        datei: Option<String>,
    },
    /// Fertige Bilder wurden außerhalb des Programms gelöscht (S58)
    ImZielGeloescht {
        auswahl: AuswahlId,
        fotos: Vec<FotoId>,
    },
    /// Lässt sich im Zielordner gerade nichts ablegen? `None`: Es geht wieder.
    ZielGestoert {
        auswahl: AuswahlId,
        /// Gilt nur, solange das noch ihr Zielordner ist
        ort: String,
        grund: Option<String>,
    },
    /// Im Zielordner liegt ein Stand, der im eigenen nicht enthalten ist. Bis das geklärt ist,
    /// bleibt dort alles, wie es ist.
    StandImZiel {
        stand: Box<Auswahl>,
        /// Hier liegt der Stand, der nicht weiter gilt
        sicherung: PathBuf,
        /// `true`: Beide haben Eigenes, aufgehoben ist der aus dem Zielordner. `false`: Der eigene
        /// steckte ganz in ihm und ist aufgehoben.
        abweichend: bool,
    },
    /// Letzte Kontrolle (N13): alle Bilder mit Hinweis der offenen Auswahl
    BilderMitHinweis(BTreeMap<FotoId, Vec<Grund>>),
    /// Der Zielordner war noch in Arbeit. `bereit`: Jetzt liegt dort, was entschieden ist.
    ExportWartet {
        bereit: bool,
    },
    /// So viele Bilder sind durch
    ExportLaeuft(usize),
    ExportFertig {
        bilder: usize,
        /// im Zielordner nicht zu finden, etwa weil sie dort noch nicht fertig sind
        fehlend: usize,
        abgebrochen: bool,
        /// Hier ging es nicht weiter
        fehler: Option<String>,
    },
    /// Die Suche hat geantwortet. `None`: Es gibt nichts Neueres.
    UpdateGesucht(Option<Version>),
    /// so viel Prozent sind geladen
    UpdateLaedt(u8),
    /// Geprüft und eingesetzt
    UpdateBereit(Version),
    /// Suchen oder Laden ging nicht. Der Grund ist ein ganzer Satz.
    UpdateGescheitert(String),
    VerknuepfungAngelegt,
    /// Beim letzten Mal ist das Programm abgestürzt
    Abgestuerzt,
    /// So sähe die Meldung an uns aus
    BerichtFertig(String),
    /// Ein Stil liegt jetzt als Datei da
    StilAusgegeben(String),
    Fehler(String),
}

/// Arbeit, die außerhalb von `kern` zu tun ist.
#[derive(Clone, Debug, PartialEq)]
pub enum Auftrag {
    /// Foto zum Anzeigen laden, das sichtbare zuerst
    Laden(FotoId),
    /// Vorschau mit geänderter Bearbeitung neu rechnen
    Vorschau(FotoId),
    /// Zielordner an den Stand angleichen
    Abgleichen(AuswahlId),
    /// Wie `Abgleichen`, zählt dabei die Nummern in den Dateinamen neu durch
    Nummerieren(AuswahlId),
    /// Jeden Abgleich wiederholen, der zuletzt am Zielordner scheiterte
    NochEinmalAblegen,
    /// Schon vor dem ersten Bild sagen, ob der Zielordner taugt
    ZielPruefen {
        auswahl: AuswahlId,
        ort: String,
    },
    StandSichern(AuswahlId),
    /// Sofort sichern, ohne den 2-Sekunden-Takt abzuwarten (S11)
    StandSofortSichern(AuswahlId),
    /// Gespeicherten Stand in den Papierkorb legen
    StandAblegen(AuswahlId),
    EinstellungenSichern,
    /// Am Datenträger nachsehen, ob das Dateien oder Ordner sind. Der Name verrät es nicht.
    OrdnerKlaeren(Vec<PathBuf>),
    OrdnerLesen {
        pfad: PathBuf,
        neu_fuer: Option<AuswahlId>,
    },
    /// Liest den Ordner, der `alt` ersetzen soll. Bis dahin ändert sich nichts.
    OrdnerErsetzenLesen {
        pfad: PathBuf,
        auswahl: AuswahlId,
        alt: String,
    },
    /// Windows-Dialog für den neuen Ort eines Quellordners
    OrdnerErsetzenSuchen {
        auswahl: AuswahlId,
        alt: String,
    },
    /// Windows-Dialog für einen Fotoordner
    OrdnerSuchen,
    /// Windows-Dialog für den Zielordner
    ZielordnerSuchen,
    /// Aufnahmedaten, Ähnlichkeit, Vorschläge
    Auswerten(String),
    HorizontSuchen(FotoId),
    /// Windows-Dialog für den Ordner, in den diese Bilder sollen
    Exportieren(Vec<FotoId>),
    /// Fertige Bilder kopieren. `bereit`: Im Zielordner ist nichts mehr in Arbeit.
    ExportSchreiben {
        auswahl: AuswahlId,
        fotos: Vec<FotoId>,
        ort: PathBuf,
        bereit: bool,
    },
    ExportAbbrechen,
    /// im Explorer zeigen
    OrdnerOeffnen(String),
    Vollbild(bool),
    /// Handlung, die nur außerhalb von `kern` möglich ist, etwa ein Update. Unverändert weitergereicht
    Aussen(Box<Befehl>),
    Hinweis(Hinweis),
}

/// Kurze Meldung für den Menschen. Den Text dazu kennt die Oberfläche.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hinweis {
    Pausiert(String),
    Umbenannt(String),
    AuswahlEntfernt(String),
    OrdnerDabei {
        name: String,
        fotos: usize,
    },
    OrdnerSchonDa(String),
    OrdnerOhneFotos(String),
    OrdnerErsetzt {
        name: String,
        /// entschiedene Fotos, die dort fehlen
        fehlend: usize,
        /// Fotos, zu denen es dort schon eine Entscheidung gab. Sie gilt weiter.
        schon_entschieden: usize,
    },
    /// Ein fehlender Ordner ohne Entscheidungen ist ersetzt
    OrdnerUmgestellt(String),
    /// Kein entschiedenes Foto darin, es blieb alles beim Alten
    OrdnerPasstNicht(String),
    OrdnerAusListe(String),
    KeineFotos,
    /// Kein fertiges Bild passt zu „Bilder“ in den Einstellungen der Diashow (S53).
    DiashowLeer,
    /// Kein behaltenes Bild dabei
    NichtsZuExportieren,
    /// Ohne Zielordner beginnt kein Aussuchen, es entstünden keine fertigen Bilder.
    ZielordnerFehlt,
    FotoNichtDa,
    /// Die Vollansicht ist offen: wie es zurückgeht
    Vollansicht,
    ZielErreicht(u32),
    WeiterMitOrdner(String),
    NichtsRueckgaengig,
    WiederDa(usize),
    WiederOffen(usize),
    VonVorn(String),
    Entfernt(usize),
    Exportiert {
        bilder: usize,
        fehlend: usize,
        abgebrochen: bool,
    },
    ExportGescheitert {
        grund: String,
        /// So viele sind trotzdem angekommen
        bilder: usize,
    },
    Uebertragen(usize),
    LichtFuerOrdner {
        fotos: usize,
        ordner: String,
    },
    KeineAehnlichen,
    /// „Automatisch“ mit der Taste ein- oder ausgeschaltet (S37)
    Automatisch(bool),
    KeinHorizont,
    /// Was beim Zeichnen zu tun ist
    HorizontZeichnen,
    /// Um so viele Zehntelgrad ist das Foto jetzt gedreht
    Begradigt(u16),
    SchonGerade,
    Gemerkt(String),
    StilUebernommen(String),
    StilUmbenannt(String),
    StilEntfernt(String),
    StilAusgegeben(String),
    /// Der Ordner hat jetzt einen eigenen Stil oder wieder den der Auswahl
    OrdnerStil {
        ordner: String,
        eigener: bool,
    },
    /// Eigener Bilderrahmen aus der Liste genommen
    RahmenEntfernt(String),
    FormUngueltig,
    /// Diese Version ist die neueste
    KeinUpdate(Version),
    UpdateGescheitert(String),
    VerknuepfungAngelegt,
    /// Es gab noch keinen Fehler zum Aufschreiben
    KeinProtokoll,
    Fehler(String),
    /// Diese Funktion bringt erst ein späteres Paket.
    NochNichtGebaut(&'static str),
}
