//! The scope dumps equal the Java `ScopeDump` text of the same scripts.

mod common;

use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::Span;
use ward_analysis_api::domain::scope::{
    BindingFlag, BindingKind, ClassScopes, ImportOrigin, ReferenceAccess, ScopeBuilder, ScopeKind,
    dump,
};

fn at(position: &str) -> Span {
    let parts: Vec<usize> = position.split(':').map(|p| p.parse().unwrap()).collect();
    let (line, offset) = if parts.len() == 2 { (parts[0], parts[1]) } else { (1, parts[0]) };
    Span::new(line, offset + 1, line, offset + 2, offset, offset + 1).unwrap()
}

fn flags(word: &str) -> BTreeSet<BindingFlag> {
    if word == "-" {
        return BTreeSet::new();
    }
    word.split(',')
        .map(|name| match name {
            "global" => BindingFlag::Global,
            "nonlocal" => BindingFlag::Nonlocal,
            "const" => BindingFlag::Const,
            "lexical" => BindingFlag::Lexical,
            "hoisted" => BindingFlag::Hoisted,
            "type-only" => BindingFlag::TypeOnly,
            "exported" => BindingFlag::Exported,
            "destructured" => BindingFlag::Destructured,
            "unpacked" => BindingFlag::Unpacked,
            _ => BindingFlag::ParameterProperty,
        })
        .collect()
}

fn binding_kind(word: &str) -> BindingKind {
    match word {
        "variable" => BindingKind::Variable,
        "parameter" => BindingKind::Parameter,
        "function" => BindingKind::Function,
        "class" => BindingKind::Class,
        "type" => BindingKind::Type,
        _ => BindingKind::Constant,
    }
}

fn scope_kind(word: &str) -> ScopeKind {
    match word {
        "class" => ScopeKind::Class,
        "function" => ScopeKind::Function,
        "block" => ScopeKind::Block,
        "comprehension" => ScopeKind::Comprehension,
        _ => ScopeKind::Lambda,
    }
}

fn access(word: &str) -> ReferenceAccess {
    match word {
        "read" => ReferenceAccess::Read,
        "write" => ReferenceAccess::Write,
        _ => ReferenceAccess::Delete,
    }
}

fn run(lines: &[String]) -> String {
    let head: Vec<&str> = lines[0].split(' ').collect();
    let classes = if head[3] == "visible" { ClassScopes::Visible } else { ClassScopes::Skipped };
    let unit = Span::new(1, 1, head[1].parse().unwrap(), 1, 0, head[2].parse().unwrap()).unwrap();
    let mut builder = ScopeBuilder::new(unit, classes);
    let mut builtins = BTreeSet::new();
    for line in &lines[1..] {
        let w: Vec<&str> = line.split(' ').collect();
        match w[0] {
            "open" => {
                builder.open(scope_kind(w[1]), at(w[2]));
            }
            "close" => builder.close(),
            "mark-open" => builder.mark_open(w[1].parse().unwrap()),
            "builtins" => builtins = w[1].split(',').map(str::to_owned).collect(),
            "declare" => {
                builder.declare(w[1], binding_kind(w[2]), at(w[3]), flags(w[4]));
            }
            "import" => {
                let member = if w[4] == "-" { "" } else { w[4] };
                let origin = ImportOrigin {
                    specifier: w[3].to_owned(),
                    member: member.to_owned(),
                    site: at(w[2]),
                };
                builder.declare_import(w[1], at(w[2]), origin, flags(w[5]));
            }
            _ => builder.reference(w[1], at(w[2]), access(w[3])),
        }
    }
    let built = builder.build();
    dump(&if builtins.is_empty() { built } else { built.with_builtins(&builtins) })
}

#[test]
fn scope_dumps_equal_the_java_dumps() {
    common::check("scopes", run);
}
