//! Bringt, was das Programm mit `tracing` meldet, in sein Protokoll (G12).

use std::fmt::{Debug, Write as _};
use std::sync::Arc;

use system::absturz::Protokoll;
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::subscriber::{Interest, set_global_default};
use tracing::{Event, Level, Metadata, Subscriber};

/// Ab jetzt landen Fehler und Abstürze im Protokoll. Nur einmal je Programmlauf.
pub fn einrichten(protokoll: &Arc<Protokoll>) {
    protokoll.bei_absturz();
    // Gibt es schon einen Empfänger, bleibt es bei ihm
    let _ = set_global_default(Schreiber(protokoll.clone()));
}

struct Schreiber(Arc<Protokoll>);

/// Sammelt den Text einer Meldung.
struct Text(String);

impl Visit for Text {
    fn record_debug(&mut self, feld: &Field, wert: &dyn Debug) {
        if feld.name() == "message" {
            let _ = write!(self.0, "{wert:?}");
        }
    }
}

impl Subscriber for Schreiber {
    fn register_callsite(&self, art: &'static Metadata<'static>) -> Interest {
        if self.enabled(art) {
            Interest::always()
        } else {
            Interest::never()
        }
    }

    fn enabled(&self, art: &Metadata<'_>) -> bool {
        art.is_event() && *art.level() <= Level::WARN
    }

    fn event(&self, ereignis: &Event<'_>) {
        let mut text = Text(String::new());
        ereignis.record(&mut text);
        self.0.fehler(&text.0);
    }

    // Abschnitte gibt es im Protokoll nicht
    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }
    fn record(&self, _: &Id, _: &Record<'_>) {}
    fn record_follows_from(&self, _: &Id, _: &Id) {}
    fn enter(&self, _: &Id) {}
    fn exit(&self, _: &Id) {}
}
