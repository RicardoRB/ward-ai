//! The control-flow dumps equal the Java `ControlFlowDump` text of the same scripts.

mod common;

use std::collections::HashMap;
use ward_analysis_api::domain::ir::{
    AccessKind, ControlFlowBuilder, FlowEdgeKind, FlowSite, FlowSiteKind, Span, SyntaxNode,
    VariableAccess, render_control_flow,
};

fn span(line: usize) -> Span {
    Span::new(line, 1, line, 2, 0, 1).unwrap()
}

fn label(word: &str) -> Option<&str> {
    (word != "-").then_some(word)
}

fn kind(word: &str) -> FlowEdgeKind {
    match word {
        "normal" => FlowEdgeKind::Normal,
        "true" => FlowEdgeKind::True,
        "false" => FlowEdgeKind::False,
        _ => FlowEdgeKind::Exception,
    }
}

fn access_kind(word: &str) -> AccessKind {
    match word {
        "declare" => AccessKind::Declare,
        "write" => AccessKind::Write,
        "parameter" => AccessKind::Parameter,
        "read" => AccessKind::Read,
        _ => AccessKind::Capture,
    }
}

fn site_kind(word: &str) -> FlowSiteKind {
    match word {
        "call" => FlowSiteKind::Call,
        "member" => FlowSiteKind::MemberRead,
        "write" => FlowSiteKind::MemberWrite,
        "param" => FlowSiteKind::Parameter,
        "string" => FlowSiteKind::StringBuild,
        "literal" => FlowSiteKind::Literal,
        "query" => FlowSiteKind::QueryPart,
        "content-type" => FlowSiteKind::ContentType,
        _ => FlowSiteKind::Validated,
    }
}

fn site(w: &[&str]) -> FlowSite {
    FlowSite {
        kind: site_kind(w[1]),
        name: w[2].to_owned(),
        qualifier: label(w[3]).unwrap_or_default().to_owned(),
        receiver_type: label(w[4]).map(str::to_owned),
        annotations: label(w[6])
            .map(|list| list.split(',').map(str::to_owned).collect())
            .unwrap_or_default(),
        arguments: vec![span(1); w[5].parse().unwrap()],
        span: span(1),
    }
}

struct Script {
    builder: ControlFlowBuilder,
    blocks: HashMap<String, usize>,
}

impl Script {
    fn block(&self, name: &str) -> usize {
        if name == "cur" { self.builder.current() } else { self.blocks[name] }
    }

    fn frames(&mut self, w: &[&str]) {
        match w[0] {
            "push-try" => self.builder.tries().push_try(w[1] == "true", w[2] == "true"),
            "end-try-body" => self.builder.tries().end_try_body(),
            "begin-catch" => self.builder.tries().begin_catch(),
            "end-catch" => self.builder.tries().end_catch(),
            "begin-finally" => self.builder.tries().begin_finally(),
            "pop-try" => self.builder.tries().pop_try(),
            "return" => self.builder.tries().return_from(),
            _ => self.builder.tries().throw_out(),
        }
    }

    fn jumps(&mut self, w: &[&str]) {
        match w[0] {
            "push-loop" => {
                let (after, header) = (self.block(w[2]), self.block(w[3]));
                self.builder.jumps().push_loop(label(w[1]), after, header);
            }
            "push-switch" => {
                let after = self.block(w[1]);
                self.builder.jumps().push_switch(after);
            }
            "push-label" => {
                let after = self.block(w[2]);
                self.builder.jumps().push_label(w[1], after);
            }
            "pop-frame" => self.builder.jumps().pop_frame(),
            "break" => self.builder.jumps().break_to(label(w[1])),
            "continue" => self.builder.jumps().continue_to(label(w[1])),
            _ => self.builder.jumps().yield_to().unwrap(),
        }
    }

    fn flow(&mut self, w: &[&str]) {
        match w[0] {
            "new" => {
                let id = self.builder.new_block();
                self.blocks.insert(w[1].to_owned(), id);
            }
            "move" => {
                let to = self.block(w[1]);
                self.builder.move_to(to);
            }
            "edge" => {
                let (from, to) = (self.block(w[1]), self.block(w[2]));
                self.builder.edge(from, to, kind(w[3]));
            }
            "branch" => {
                let (yes, no) = (self.block(w[1]), self.block(w[2]));
                self.builder.branch(yes, no);
            }
            "add" => {
                let node = SyntaxNode::leaf(w[1].to_owned(), span(w[2].parse().unwrap()));
                self.builder.add(node, w[3] == "true");
            }
            "access" => {
                let access = VariableAccess {
                    name: w[2].to_owned(),
                    kind: access_kind(w[1]),
                    span: span(1),
                    declaration: span(1),
                };
                self.builder.record(vec![access], Vec::new());
            }
            _ => self.builder.record(Vec::new(), vec![site(w)]),
        }
    }
}

fn run(lines: &[String]) -> String {
    let mut script = Script { builder: ControlFlowBuilder::new(), blocks: HashMap::new() };
    let (last, steps) = lines.split_last().unwrap();
    for line in steps {
        let words: Vec<&str> = line.split(' ').collect();
        match words[0] {
            "new" | "move" | "edge" | "branch" | "add" | "access" | "site" => script.flow(&words),
            "push-try" | "end-try-body" | "begin-catch" | "end-catch" | "begin-finally"
            | "pop-try" | "return" | "throw" => script.frames(&words),
            _ => script.jumps(&words),
        }
    }
    // A scenario ends with `build <body>`.
    let body = last.strip_prefix("build ").unwrap();
    render_control_flow(&script.builder.build(body, span(1)).unwrap())
}

#[test]
fn control_flow_dumps_equal_the_java_dumps() {
    common::check("controlflow", run);
}
