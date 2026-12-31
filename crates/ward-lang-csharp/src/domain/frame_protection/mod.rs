//! A web application that shows pages and never sends the header that stops other sites framing
//! them (`missing-frame-protection`). The startup file is reported when its project, with the
//! projects and files it builds from, serves a page: a call that serves pages, HTML it writes, or a
//! page file with a call that sends files. It is reported with low certainty when the project may
//! serve one in a way the check cannot read, or when another file of it names the header, since that
//! does not show that every response gets it. It is not reported when nothing in it can serve a page,
//! or when every page is a view of a controller that carries an attribute of the project which sends
//! the header with it.
//!
//! The check reads a [`Summary`] of each file, which the engine keeps in the cache, and joins them.

mod chain;
mod content;
mod declared;
mod development;
mod evidence;
mod guard;
mod header;
mod literal;
mod objects;
mod pipeline;
mod project;
mod response;
mod sources;
mod summary;
mod tables;
mod test_server;
mod values;
mod xml;

use chain::{Chain, Link};
use objects::Objects;
use project::{Closure, Projects};
use std::collections::{BTreeMap, BTreeSet};
use summary::{Serving, Summary};
use values::Values;
use ward_analysis_api::domain::ir::{Certainty, SyntaxNode};
use ward_analysis_engine::domain::check::{FileSummaries, ProjectCheck};
use ward_analysis_engine::domain::rule::{ProjectFiles, ProjectMatch};

/// The frame protection of each web application of the project.
pub struct FrameProtectionCheck {
    message: String,
}

impl FrameProtectionCheck {
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn report(&self, files: &BTreeMap<&str, Summary>, project: &ProjectFiles) -> Vec<(ProjectMatch, Certainty)> {
        let projects = Projects::of(project);
        let mut found = Vec::new();
        for (path, file) in files {
            let Some(span) = file.startup else { continue };
            let closure = projects.closure(path);
            let Some(certainty) = verdict(&projects, &closure, project, files) else { continue };
            found.push((ProjectMatch { path: (*path).to_owned(), span: Some(span), message: self.message.clone() }, certainty));
        }
        log::debug!(
            "rule=missing-frame-protection files={} startups={} reported={} low={}",
            files.len(),
            files.values().filter(|f| f.startup.is_some()).count(),
            found.len(),
            found.iter().filter(|(_, c)| *c == Certainty::Low).count()
        );
        found
    }
}

/// How sure the check is that the closure serves a page; none when it cannot.
fn verdict(projects: &Projects, closure: &Closure, project: &ProjectFiles, files: &BTreeMap<&str, Summary>) -> Option<Certainty> {
    let members: Vec<&Summary> = files.iter().filter(|(path, _)| projects.holds(closure, path)).map(|(_, summary)| summary).collect();
    let serving = members.iter().map(|file| file.serving).max().unwrap_or_default();
    let page_files = sources::has_page_file(projects, closure, project);
    // a page file may be a mail template; it is served only where something sends files
    if serving == Serving::Page || page_files && serving == Serving::Files {
        if guarded(projects, closure, project, files, &members) {
            return None;
        }
        // a filter or middleware elsewhere may send the header, though perhaps not on every response
        let named = members.iter().any(|file| file.header);
        return Some(if named { Certainty::Low } else { Certainty::High });
    }
    let doubt = page_files || closure.doubt || serving >= Serving::Doubt || has_unresolved(&members, &[]) || sources::has_unread_source(projects, closure, project, files);
    doubt.then_some(Certainty::Low)
}

/// Whether the header is proven to go with every page: all pages are views, every class that may
/// render one carries an attribute that sends it, no other file names it and nothing is in doubt.
fn guarded(projects: &Projects, closure: &Closure, project: &ProjectFiles, files: &BTreeMap<&str, Summary>, members: &[&Summary]) -> bool {
    let guards: BTreeSet<&String> = members.iter().flat_map(|file| &file.guards).collect();
    !guards.is_empty()
        && !closure.doubt
        && !members.iter().any(|file| file.other_page || file.doubted || file.header && file.guards.is_empty())
        && !members.iter().any(|file| file.writes.weak || file.writes.strips || file.writes.replaces)
        && members.iter().map(|file| file.writes.frame_options).sum::<usize>() <= 1
        && members.iter().map(|file| file.writes.policy).sum::<usize>() <= 1
        && all_covered(members, &guards)
        && !has_unresolved(members, tables::NO_PROJECT_PAGE_CALLS)
        && sources::pages_are_views(projects, closure, project)
        && !sources::has_unread_source(projects, closure, project, files)
}

/// Whether there are controllers and each one that is not abstract carries a guard, or has a base
/// among them that does.
fn all_covered(members: &[&Summary], guards: &BTreeSet<&String>) -> bool {
    let controllers: Vec<&guard::Controller> = members.iter().flat_map(|file| &file.controllers).collect();
    let global_usings: BTreeSet<String> = members.iter().flat_map(|file| file.global_usings.iter().cloned()).collect();
    let mut covered: BTreeSet<&str> = BTreeSet::new();
    let carries = |one: &guard::Controller, covered: &BTreeSet<&str>| {
        guards.iter().any(|full| one.carries(full, &global_usings)) || one.bases.iter().any(|base| covered.contains(base.as_str()))
    };
    loop {
        // A name is covered only when every class of that name is.
        let next: BTreeSet<&str> = controllers.iter().map(|one| one.name.as_str()).filter(|name| controllers.iter().filter(|one| one.name == *name).all(|one| carries(one, &covered))).collect();
        if next.len() == covered.len() {
            break;
        }
        covered = next;
    }
    !controllers.is_empty() && controllers.iter().all(|one| one.is_abstract || carries(one, &covered))
}

/// Whether a member does something with the application that no member declares and `known` does
/// not name.
fn has_unresolved(members: &[&Summary], known: &[&str]) -> bool {
    let declared = |of: fn(&Summary) -> &BTreeSet<String>| members.iter().flat_map(|file| of(file)).collect::<BTreeSet<_>>();
    let extensions = declared(|file| &file.extensions);
    let takers = declared(|file| &file.takers);
    let types = declared(|file| &file.types);
    members.iter().any(|file| {
        !file.unknown.iter().all(|name| extensions.contains(name) || known.contains(&name.as_str()))
            || !file.handed.iter().all(|name| takers.contains(name))
            || !file.middleware.iter().all(|name| types.contains(name))
    })
}

impl ProjectCheck for FrameProtectionCheck {
    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        let files: BTreeMap<&str, Summary> = trees.iter().map(|(path, root)| (path.as_str(), read(root))).collect();
        self.report(&files, &ProjectFiles::empty()).into_iter().map(|(found, _)| found).collect()
    }

    fn summaries(&self) -> Option<&dyn FileSummaries> {
        Some(self)
    }
}

impl FileSummaries for FrameProtectionCheck {
    fn summarize(&self, root: &SyntaxNode) -> String {
        read(root).encode()
    }

    fn is_readable(&self, summary: &str) -> bool {
        Summary::decode(summary).is_some()
    }

    fn join(&self, summaries: &BTreeMap<String, String>) -> Vec<ProjectMatch> {
        self.join_with_files(summaries, &ProjectFiles::empty())
    }

    fn join_with_files(&self, summaries: &BTreeMap<String, String>, files: &ProjectFiles) -> Vec<ProjectMatch> {
        self.join_certain(summaries, files).into_iter().map(|(found, _)| found).collect()
    }

    fn join_certain(&self, summaries: &BTreeMap<String, String>, files: &ProjectFiles) -> Vec<(ProjectMatch, Certainty)> {
        let read: BTreeMap<&str, Summary> = summaries.iter().filter_map(|(path, summary)| Some((path.as_str(), Summary::decode(summary)?))).collect();
        self.report(&read, files)
    }
}

/// The summary of the file whose tree is `root`.
fn read(root: &SyntaxNode) -> Summary {
    let header = has_header(root);
    let startup = !header && is_startup(root);
    let values = Values::of(root);
    let mut found = Summary { startup: startup.then_some(root.span), header, types: values.types.clone(), ..Summary::default() };
    declared::collect(root, &mut found);
    let literals = literal::Literals::of(root);
    guard::collect(root, &literals, &mut found);
    found.writes = header::Writes::of(root, &literals);
    evidence::read(root, &Objects::of(root, startup), &values, found)
}

/// Whether the file creates a web application that a browser can reach. One that also names the
/// header is none.
fn is_startup(root: &SyntaxNode) -> bool {
    any_node(root, |node| node.kind == "primary_expression" && node.children.len() >= 2 && creates_builder(node)) && !test_server::every_builder(root)
}

/// Whether a token of the file names the header.
fn has_header(root: &SyntaxNode) -> bool {
    any_node(root, |node| node.children.is_empty() && names_the_header(node))
}

fn any_node(root: &SyntaxNode, matches: impl Fn(&SyntaxNode) -> bool) -> bool {
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        if matches(node) {
            return true;
        }
        pending.extend(&node.children);
    }
    false
}

/// `WebApplication.CreateBuilder`, `WebHost.CreateDefaultBuilder` and their like.
fn creates_builder(node: &SyntaxNode) -> bool {
    let chain = Chain::of(node);
    let written = match chain.links.as_slice() {
        [.., Link::Member(receiver, _), Link::Member(factory, _)] => Some((receiver.clone(), factory.clone())),
        [Link::Member(factory, _)] => chain.root_name().map(|root| (root, factory.clone())),
        _ => None,
    };
    written.is_some_and(|(receiver, factory)| matches!(receiver.as_str(), "WebApplication" | "WebHost" | "Host") && matches!(factory.as_str(), "CreateBuilder" | "CreateDefaultBuilder"))
}

/// The header or a way to send it.
fn names_the_header(token: &SyntaxNode) -> bool {
    let Some(text) = token.fields.get("text") else { return false };
    if token.kind == "String_Literal" {
        let lower = text.to_ascii_lowercase();
        return lower.contains("x-frame-options") || lower.contains("frame-ancestors");
    }
    text == "UseXfo" || text == "XFrameOptions"
}
