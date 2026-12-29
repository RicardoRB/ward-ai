//! The update notice that ends a command on stderr, as 0.12.x `UpdateNoticePrinter`: agent hooks,
//! help, version, usage errors, machine-readable output and `--offline` never trigger a lookup.

use super::args::{Action, Format, RulesArgs, TelemetryArgs};
use super::emit;
use crate::application::doctor::UpdateNotice;
use std::io::Write;

/// Why `action` never ends with the notice; none when it may.
pub fn skip_reason(action: &Action) -> Option<&'static str> {
    match action {
        Action::Usage(_) | Action::Error { .. } | Action::Hook(_) | Action::Silent(_) | Action::Other(_) | Action::Telemetry(TelemetryArgs::Send) => Some("command"),
        Action::Help(_) | Action::Version => Some("help"),
        Action::Check(check) if check.format != Format::Text => Some("machine-format"),
        Action::Format(args) if machine(&args.format) => Some("machine-format"),
        Action::Rules(RulesArgs::List { format, .. } | RulesArgs::Show { format, .. }) if machine(format) => Some("machine-format"),
        Action::Check(check) if check.offline => Some("offline"),
        _ => None,
    }
}

fn machine(format: &str) -> bool {
    ["json", "sarif"].iter().any(|name| format.eq_ignore_ascii_case(name))
}

/// Prints the notice after a command that `skip` does not exclude; it never changes the exit code.
pub fn print(skip: Option<&'static str>, notice: &UpdateNotice, err: &mut dyn Write) {
    if let Some(reason) = skip {
        log::debug!("event=update-notice status=skipped reason={reason}");
        return;
    }
    if let Some(line) = notice.automatic_notice() {
        emit(err, &format!("{line}\n"));
    }
}

#[cfg(test)]
mod tests {
    use super::super::args::parse;
    use super::*;
    use crate::application::doctor::UpdateHost;
    use crate::domain::doctor::{CachedCheck, Installation, InstallationInspection, ReleaseLookup, UpdateCheckCache};
    use std::cell::Cell;
    use std::rc::Rc;

    struct Newer(Rc<Cell<u32>>);

    impl ReleaseLookup for Newer {
        fn latest(&self) -> Option<String> {
            self.0.set(self.0.get() + 1);
            Some("v0.13.0".to_owned())
        }
    }

    struct Script;

    impl InstallationInspection for Script {
        fn installation(&self) -> Installation {
            Installation::UnixScript
        }
    }

    struct NoCache;

    impl UpdateCheckCache for NoCache {
        fn read(&self) -> Option<CachedCheck> {
            None
        }

        fn write(&self, _: &CachedCheck) {}
    }

    fn after(args: &[&str]) -> (String, u32) {
        let lookups = Rc::new(Cell::new(0));
        let host = UpdateHost { interactive: true, ..UpdateHost::default() };
        let notice = UpdateNotice::new("0.12.4", Box::new(Newer(Rc::clone(&lookups))), Box::new(NoCache), Box::new(|| 0), host, Box::new(Script));
        let argv: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        let mut err = Vec::new();
        print(skip_reason(&parse(&argv, None).action), &notice, &mut err);
        (String::from_utf8(err).unwrap(), lookups.get())
    }

    #[test]
    fn an_interactive_command_ends_with_the_notice() {
        for args in [&["check"][..], &["doctor"], &["rules", "list"], &["format", "--check"]] {
            let (err, lookups) = after(args);
            assert!(err.starts_with("ward: v0.13.0 is available (you have v0.12.4). Update: "), "{args:?}");
            assert_eq!(lookups, 1);
        }
    }

    #[test]
    fn hooks_help_machine_output_and_offline_never_look_up() {
        let quiet: [&[&str]; 10] = [&[], &["hook"], &["check", "--help"], &["--version"], &["check", "--format", "json"], &["check", "--format=SARIF"], &["rules", "list", "--format", "JSON"], &["check", "--offline"], &["nonsense"], &["check", "--bogus"]];
        for args in quiet {
            assert_eq!(after(args), (String::new(), 0), "{args:?}");
        }
    }
}
