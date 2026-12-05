//! Marks the returns of a body for the analysis of its callers, as `NodeReturnMarks` does. A body
//! with a `return` inside `if (C.has(p))` marks each of its returns with a site named `<returned>`:
//! `member`, `null`, `collection` or `other`. The marks are recorded only when one of them is a
//! fact.

use super::guards::conjuncts;
use super::listings::Listings;
use super::shapes::plain_site;
use crate::domain::syntax::text;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{
    ControlFlowBuilder, FlowSite, FlowSiteKind, SyntaxNode, VariableAccess,
};
use ward_analysis_engine::domain::regex::JavaRegex;

const RETURNED: &str = "<returned>";
const NAME: &str = "([A-Za-z_$][\\w$]*)";

static MEMBER_TEST: LazyLock<JavaRegex> = LazyLock::new(|| {
    JavaRegex::new(&format!("^{NAME}\\.has\\({NAME}\\)$")).expect("the member test pattern")
});
static RETURN_NAME: LazyLock<JavaRegex> = LazyLock::new(|| {
    JavaRegex::new(&format!("^return{NAME};?$")).expect("the return name pattern")
});
static RETURN_NULL: LazyLock<JavaRegex> = LazyLock::new(|| {
    JavaRegex::new("^return(?:null|undefined)?;?$").expect("the return null pattern")
});

/// The return marks of one body.
pub(super) struct ReturnMarks {
    collections: HashSet<String>,
    members: Vec<Option<(String, String)>>,
    returns: Vec<FlowSite>,
    listings: Listings,
    parameters: Vec<String>,
    returns_members: bool,
}

impl ReturnMarks {
    /// The marks of a body in a file with these collections and caches.
    pub(super) fn new(collections: HashSet<String>, caches: HashMap<String, Vec<i64>>) -> Self {
        Self {
            collections,
            members: Vec::new(),
            returns: Vec::new(),
            listings: Listings::new(caches),
            parameters: Vec::new(),
            returns_members: false,
        }
    }

    /// Records the parameters of the body and notes them for the listing mark.
    pub(super) fn entry(
        &mut self,
        flow: &mut ControlFlowBuilder,
        entries: Vec<VariableAccess>,
        sites: Vec<FlowSite>,
    ) {
        self.parameters = entries.iter().map(|access| access.name.clone()).collect();
        flow.record(entries, sites);
    }

    /// Enters an `if`: the returns inside are members when the condition is `C.has(p)`.
    pub(super) fn enter(&mut self, condition: &SyntaxNode) {
        let member = conjuncts(condition).into_iter().find_map(|part| {
            MEMBER_TEST
                .whole_captures(&text(part))
                .map(|found| (found.text(1).to_owned(), found.text(2).to_owned()))
        });
        self.members.push(member);
    }

    /// Leaves the branch that [`Self::enter`] entered.
    pub(super) fn leave(&mut self) {
        self.members.pop();
    }

    /// Marks a return statement.
    pub(super) fn returned(&mut self, statement: &SyntaxNode) {
        let written = text(statement);
        let named = RETURN_NAME
            .whole_captures(&written)
            .map(|found| found.text(1).to_owned())
            .filter(|name| self.collections.contains(name));
        let member = self.members.iter().rev().flatten().next().cloned();
        let site = if let Some(name) = named {
            self.returns_members = true;
            mark(&name, statement, &["collection"])
        } else if RETURN_NULL.is_whole_match(&written) {
            mark("", statement, &["null"])
        } else if let Some((owner, key)) = member {
            self.returns_members = true;
            mark(&key, statement, &["member", &owner])
        } else {
            mark("", statement, &["other"])
        };
        self.returns.push(site);
    }

    /// Records the marks in the entry block when one of them is a fact.
    pub(super) fn finish(&self, function: Option<&SyntaxNode>, flow: &mut ControlFlowBuilder) {
        self.listings.mark(function, &self.parameters, flow);
        if self.returns_members {
            let last = flow.current();
            flow.move_to(ControlFlowBuilder::ENTRY);
            flow.record(Vec::new(), self.returns.clone());
            flow.move_to(last);
        }
    }
}

fn mark(qualifier: &str, statement: &SyntaxNode, annotations: &[&str]) -> FlowSite {
    let mut site = plain_site(
        FlowSiteKind::Call,
        RETURNED,
        qualifier,
        Vec::new(),
        statement.span,
    );
    site.annotations = annotations.iter().map(|&note| note.to_owned()).collect();
    site
}
