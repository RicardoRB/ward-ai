//! What the check keeps of one file, and its text in the cache: a JSON array with a format number
//! first. [`Summary::decode`] reads only what [`Summary::encode`] writes.

use super::guard::{Controller, Row};
use super::header::Writes;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::Span;

/// The number of this form of the text; another one is read as no summary.
const FORMAT: u32 = 3;

type Names = BTreeSet<String>;
/// The six numbers of a span.
type SpanRow = (usize, usize, usize, usize, usize, usize);
/// Serves a page that is no view of a controller, does something that may serve one, and what it
/// does to the headers.
type Beyond = (bool, bool, usize, usize, bool, bool, bool);
/// The format, the startup span, names the header, serving, unknown calls, handed,
/// middleware, extensions, takers, types, what is beyond views, guards and controllers.
type Text = (u32, Option<SpanRow>, bool, u8, Names, Names, Names, Names, Names, Names, Beyond, Names, Vec<Row>, Names);

/// What a file shows about serving a page, from nothing to certain.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Serving {
    #[default]
    Nothing,
    /// It does something that may serve one.
    Doubt,
    /// It sends files, so a page file of the project is served.
    Files,
    Page,
}

/// What one file shows about the web application.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Summary {
    /// The span of the file when it starts a web application and never names the header.
    pub startup: Option<Span>,
    /// The file names the header or a way to send it.
    pub header: bool,
    /// What the file shows about serving a page.
    pub serving: Serving,
    /// Calls on the application object that the check does not know.
    pub unknown: Names,
    /// Methods the application object is given.
    pub handed: Names,
    /// Middleware and startup types the file adds.
    pub middleware: Names,
    /// Extension methods of an application object that the file declares.
    pub extensions: Names,
    /// Methods and constructors that take an application object.
    pub takers: Names,
    /// Types the file declares.
    pub types: Names,
    /// The file serves a page that is no view a controller renders.
    pub other_page: bool,
    /// The file does something that may serve a page, whatever else it shows.
    pub doubted: bool,
    /// The full names of the attributes declared here that send the header with each view.
    pub guards: Names,
    /// What the file does to the headers.
    pub writes: Writes,
    /// The namespaces the file imports for every file.
    pub global_usings: Names,
    /// Classes declared here that may render a view.
    pub controllers: Vec<Controller>,
}

impl Summary {
    /// Notes `serving` when `shown`, unless the file already showed more.
    pub fn serves(&mut self, serving: Serving, shown: bool) {
        if shown {
            self.doubted |= serving == Serving::Doubt;
            self.serving = self.serving.max(serving);
        }
    }

    /// Notes a page that no view of a controller accounts for, when `shown`.
    pub fn serves_other_page(&mut self, shown: bool) {
        self.serves(Serving::Page, shown);
        self.other_page |= shown;
    }

    pub(super) fn encode(&self) -> String {
        let span = self.startup.map(|s| (s.start_line(), s.start_column(), s.end_line(), s.end_column(), s.start_offset(), s.end_offset()));
        let text: Text = (
            FORMAT,
            span,
            self.header,
            self.serving as u8,
            self.unknown.clone(),
            self.handed.clone(),
            self.middleware.clone(),
            self.extensions.clone(),
            self.takers.clone(),
            self.types.clone(),
            (self.other_page, self.doubted, self.writes.frame_options, self.writes.policy, self.writes.weak, self.writes.strips, self.writes.replaces),
            self.guards.clone(),
            self.controllers.iter().map(Controller::row).collect(),
            self.global_usings.clone(),
        );
        serde_json::to_string(&text).unwrap_or_default()
    }

    /// The summary that `text` holds, or none when it is not what [`Self::encode`] writes.
    pub(super) fn decode(text: &str) -> Option<Self> {
        let (format, span, header, serving, unknown, handed, middleware, extensions, takers, types, beyond, guards, controllers, global_usings): Text = serde_json::from_str(text).ok()?;
        if format != FORMAT {
            return None;
        }
        let serving = [Serving::Nothing, Serving::Doubt, Serving::Files, Serving::Page].into_iter().find(|s| *s as u8 == serving)?;
        let startup = match span {
            Some((a, b, c, d, e, f)) => Some(Span::new(a, b, c, d, e, f).ok()?),
            None => None,
        };
        let (other_page, doubted, frame_options, policy, weak, strips, replaces) = beyond;
        let writes = Writes { frame_options, policy, weak, strips, replaces };
        Some(Self { startup, header, serving, unknown, handed, middleware, extensions, takers, types, other_page, doubted, guards, controllers: controllers.into_iter().map(Controller::of).collect(), writes, global_usings })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_summary_reads_back_what_it_writes_and_no_other_text() {
        let summary = Summary {
            startup: Span::new(1, 1, 2, 3, 0, 9).ok(),
            header: true,
            serving: Serving::Page,
            unknown: ["UseThing".to_owned()].into(),
            controllers: vec![Controller { name: "HomeController".to_owned(), ..Controller::default() }],
            ..Summary::default()
        };
        assert_eq!(Summary::decode(&summary.encode()), Some(summary.clone()));
        let text = summary.encode();
        assert_eq!(Summary::decode(&text[..text.len() - 1]), None);
        assert_eq!(Summary::decode(&text.replacen("[3,", "[2,", 1)), None);
        assert_eq!(Summary::decode("[]"), None);
    }
}
