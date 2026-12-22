//! `ward telemetry`: shows and changes the answer, and sends the event another process handed over.

use super::args::TelemetryArgs;
use super::emit;
use crate::application::agent::Console;
use crate::application::telemetry::{Status, Telemetry, Unavailable};
use crate::domain::telemetry::Consent;
use std::io::Write;

const OK: i32 = 0;
const ERROR: i32 = 2;

pub fn run(command: TelemetryArgs, telemetry: &Telemetry, console: &dyn Console, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    match command {
        TelemetryArgs::Status => {
            emit(out, &status_text(telemetry.status()));
            OK
        }
        TelemetryArgs::On => changed(telemetry.answer(true), "Telemetry is on. `ward telemetry off` turns it off.\n", out, err),
        TelemetryArgs::Off => changed(telemetry.turn_off(), "Telemetry is off. The installation id is deleted.\n", out, err),
        TelemetryArgs::Send => {
            console.read_line().iter().for_each(|line| telemetry.forward(line));
            OK
        }
    }
}

fn changed(outcome: Result<(), String>, message: &str, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    match outcome {
        Ok(()) => {
            emit(out, message);
            OK
        }
        Err(why) => {
            emit(err, &format!("ward: {why}\n"));
            ERROR
        }
    }
}

fn status_text(status: Result<Status, Unavailable>) -> String {
    let status = match status {
        Ok(status) => status,
        Err(why) => return format!("{}\n", why.message()),
    };
    let mut text = match status.consent {
        Consent::Granted(id) => format!("Telemetry: on\nInstallation id: {id}\n"),
        Consent::Declined => "Telemetry: off\n".to_owned(),
        Consent::Unanswered => "Telemetry: off (never asked)\n".to_owned(),
    };
    status.turned_off_by.iter().for_each(|name| text.push_str(&format!("Nothing is sent now: {name} is set.\n")));
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::telemetry::{Host, Senders};
    use crate::domain::telemetry::{ConsentStore, Event, EventSink};
    use std::cell::RefCell;
    use std::collections::BTreeSet;
    use std::rc::Rc;

    const EVENT: &str = include_str!("../../../../../testdata/telemetry/examples/internal_error.json");
    /// The installation that wrote `EVENT`; an event of another one is not forwarded.
    const ID: &str = "3f2b8c1a-9d4e-4a7b-8c21-5e6f7a8b9c0d";
    const NO_SERVICE: &str = "This build has no telemetry: nothing is ever sent.";

    /// Keeps the answer; refuses to write it when `locked`.
    #[derive(Clone)]
    struct Stored {
        consent: Rc<RefCell<Consent>>,
        locked: bool,
    }

    impl ConsentStore for Stored {
        fn read(&self) -> Consent {
            self.consent.borrow().clone()
        }
        fn write(&self, consent: &Consent) -> Result<(), String> {
            if self.locked {
                return Err("the answer cannot be written".to_owned());
            }
            *self.consent.borrow_mut() = consent.clone();
            Ok(())
        }
    }

    #[derive(Clone, Default)]
    struct Sent(Rc<RefCell<Vec<Event>>>);

    impl EventSink for Sent {
        fn send(&self, event: &Event) {
            self.0.borrow_mut().push(event.clone());
        }
    }

    struct Input(Option<&'static str>);

    impl Console for Input {
        fn read_line(&self) -> Option<String> {
            self.0.map(str::to_owned)
        }
        fn read_payload(&self, _: usize) -> Vec<u8> {
            Vec::new()
        }
        fn interactive(&self) -> bool {
            false
        }
    }

    fn telemetry(store: &Stored, direct: &Sent) -> Telemetry {
        Telemetry {
            store: Some(Box::new(store.clone())),
            senders: Some(Senders { detached: Box::<Sent>::default(), direct: Box::new(direct.clone()) }),
            host: Host { version: "1.2.3".to_owned(), os: "linux", arch: "x86_64", ..Host::default() },
            known_rules: BTreeSet::new(),
            new_id: Box::new(|| "id-1".to_owned()),
        }
    }

    fn stored(consent: Consent) -> Stored {
        Stored { consent: Rc::new(RefCell::new(consent)), locked: false }
    }

    /// The exit code, the output and the errors of the command.
    fn ran(command: TelemetryArgs, telemetry: &Telemetry, input: Option<&'static str>) -> (i32, String, String) {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run(command, telemetry, &Input(input), &mut out, &mut err);
        (code, String::from_utf8(out).expect("text"), String::from_utf8(err).expect("text"))
    }

    fn printed(text: &str) -> (i32, String, String) {
        (OK, text.to_owned(), String::new())
    }

    #[test]
    fn status_shows_the_answer_and_what_turns_telemetry_off_now() {
        let status = |consent| ran(TelemetryArgs::Status, &telemetry(&stored(consent), &Sent::default()), None);
        assert_eq!(status(Consent::Unanswered), printed("Telemetry: off (never asked)\n"));
        assert_eq!(status(Consent::Declined), printed("Telemetry: off\n"));
        assert_eq!(status(Consent::Granted("id-7".to_owned())), printed("Telemetry: on\nInstallation id: id-7\n"));
        let mut quiet = telemetry(&stored(Consent::Declined), &Sent::default());
        quiet.host = Host { do_not_track: true, ci: true, ..Host::default() };
        assert_eq!(
            ran(TelemetryArgs::Status, &quiet, None),
            printed("Telemetry: off\nNothing is sent now: DO_NOT_TRACK is set.\nNothing is sent now: CI is set.\n")
        );
    }

    #[test]
    fn on_and_off_store_the_answer_and_say_so() {
        let store = stored(Consent::Unanswered);
        let telemetry = telemetry(&store, &Sent::default());
        assert_eq!(ran(TelemetryArgs::On, &telemetry, None), printed("Telemetry is on. `ward telemetry off` turns it off.\n"));
        assert_eq!(store.read(), Consent::Granted("id-1".to_owned()));
        assert_eq!(ran(TelemetryArgs::Off, &telemetry, None), printed("Telemetry is off. The installation id is deleted.\n"));
        assert_eq!(store.read(), Consent::Declined);
    }

    #[test]
    fn an_answer_that_cannot_be_stored_is_an_error() {
        let locked = Stored { locked: true, ..stored(Consent::Unanswered) };
        for command in [TelemetryArgs::On, TelemetryArgs::Off] {
            let (code, out, err) = ran(command, &telemetry(&locked, &Sent::default()), None);
            assert_eq!((code, out.as_str(), err.as_str()), (ERROR, "", "ward: the answer cannot be written\n"));
        }
    }

    #[test]
    fn a_build_without_a_service_says_so_and_cannot_be_turned_on() {
        let mut none = telemetry(&stored(Consent::Unanswered), &Sent::default());
        none.senders = None;
        assert_eq!(ran(TelemetryArgs::Status, &none, None), printed(&format!("{NO_SERVICE}\n")));
        assert_eq!(ran(TelemetryArgs::On, &none, None), (ERROR, String::new(), format!("ward: {NO_SERVICE}\n")));
    }

    #[test]
    fn send_forwards_the_event_it_reads_only_when_the_user_agreed() {
        let sent = |consent, input| {
            let direct = Sent::default();
            assert_eq!(ran(TelemetryArgs::Send, &telemetry(&stored(consent), &direct), input), printed(""));
            let count = direct.0.borrow().len();
            count
        };
        let granted = || Consent::Granted(ID.to_owned());
        assert_eq!(sent(granted(), Some(EVENT)), 1);
        assert_eq!(sent(Consent::Granted("id-7".to_owned()), Some(EVENT)), 0);
        assert_eq!(sent(granted(), Some("not an event")), 0);
        assert_eq!(sent(granted(), None), 0);
        assert_eq!(sent(Consent::Declined, Some(EVENT)), 0);
    }
}
