//! What a body loses when it names a type the analyzer cannot resolve (#1284). Such a name stands
//! for a type variable that the analyzer fills in from the way the value is used, so a type read
//! from the places that touch the value says nothing about the code. A `let` or a parameter that
//! writes the type taints the names it binds, and the statements that use a tainted name taint the
//! other names they use, until nothing more is reached: the statements outside that group keep their
//! types. A type written anywhere else (a cast, a turbofish, a return type) taints its whole body.
use super::{Body, Reader, body_of};
use ra_ap_hir::{self as hir, PathResolution};
use ra_ap_syntax::{AstNode, SyntaxKind, SyntaxNode, TextRange, ast};
use std::collections::{HashMap, HashSet};
use ward_analysis_api::domain::ir::Span;

/// A statement, or the value a block ends with: the place that holds the names it uses.
struct Unit<'db> {
    range: TextRange,
    names: HashSet<hir::Local<'db>>,
    tainted: bool,
}

impl Reader<'_> {
    /// Records a pattern whose names have an unresolved type, when the type is the one a `let` or a
    /// parameter writes; any other place taints the whole body.
    pub(super) fn taint_names(&mut self, written: &ast::Type, node: &SyntaxNode) {
        let Some(body) = body_of(node) else { return };
        let site = written.syntax().parent().and_then(|parent| match_site(&parent, written));
        match site {
            Some(pattern) => self.narrow.entry(body).or_default().push(pattern),
            None => {
                self.tainted.insert(body);
            }
        }
    }

    /// Removes the types and notes read in the statements that depend on an unresolved type.
    pub(super) fn drop_dependent(&mut self) {
        let narrowed: Vec<(Body, Vec<SyntaxNode>)> = self.narrow.iter().filter(|(body, _)| !self.tainted.contains(body)).map(|(body, sites)| (*body, sites.clone())).collect();
        for (body, sites) in narrowed {
            let Some(owner) = sites.first().and_then(|site| site.ancestors().find(|up| matches!(up.kind(), SyntaxKind::FN | SyntaxKind::CONST | SyntaxKind::STATIC))) else { continue };
            let units = self.tainted_units(&owner, &sites);
            let spans: Vec<(Span, bool, u32)> = units.iter().filter_map(|unit| self.span_of(unit.range).map(|span| (span, unit.tainted, u32::from(unit.range.len())))).collect();
            let keys: Vec<String> = self.owners.iter().filter(|(_, owned)| **owned == body).map(|(key, _)| key.clone()).collect();
            for key in keys {
                let Some((start, end)) = parse_key(&key) else { continue };
                let inside = |span: &Span| start >= (span.start_line(), span.start_column()) && end <= (span.end_line(), span.end_column());
                let smallest = spans.iter().filter(|(span, _, _)| inside(span)).min_by_key(|(_, _, length)| *length);
                if let (Some((_, true, _)), Some(facts)) = (smallest, self.facts.get_mut(&key)) {
                    facts.ty = None;
                    facts.annotations.clear();
                }
            }
        }
    }

    fn span_of(&self, range: TextRange) -> Option<Span> {
        Span::from_byte_range(self.text, usize::from(range.start())..usize::from(range.end())).ok()
    }

    /// The units of a body, each told whether it uses a name that depends on an unresolved type.
    fn tainted_units(&self, owner: &SyntaxNode, sites: &[SyntaxNode]) -> Vec<Unit<'_>> {
        let mut tainted: HashSet<hir::Local<'_>> = sites.iter().flat_map(|site| self.locals_of(site)).collect();
        let mut units: HashMap<TextRange, Unit<'_>> = HashMap::new();
        for node in owner.descendants() {
            let Some(local) = self.local_at(&node) else { continue };
            let Some(unit) = unit_of(&node, owner) else { continue };
            let range = unit.text_range();
            units.entry(range).or_insert_with(|| Unit { range, names: HashSet::new(), tainted: false }).names.insert(local);
        }
        for statement in owner.descendants().filter(|node| node != owner).filter_map(|node| unit_of(&node, owner)) {
            let range = statement.text_range();
            units.entry(range).or_insert_with(|| Unit { range, names: HashSet::new(), tainted: false });
        }
        loop {
            let mut changed = false;
            for unit in units.values_mut() {
                if unit.tainted || !unit.names.iter().any(|name| tainted.contains(name)) {
                    continue;
                }
                unit.tainted = true;
                changed = true;
                tainted.extend(unit.names.iter().copied());
            }
            if !changed {
                break;
            }
        }
        units.into_values().collect()
    }

    /// The local a path expression or a binding names.
    fn local_at(&self, node: &SyntaxNode) -> Option<hir::Local<'_>> {
        if let Some(path) = ast::PathExpr::cast(node.clone()) {
            return match self.sema.resolve_path(&path.path()?)? {
                PathResolution::Local(local) => Some(local),
                _ => None,
            };
        }
        self.sema.to_def(&ast::IdentPat::cast(node.clone())?)
    }

    fn locals_of(&self, pattern: &SyntaxNode) -> Vec<hir::Local<'_>> {
        pattern.descendants().filter_map(|node| ast::IdentPat::cast(node).and_then(|binding| self.sema.to_def(&binding))).collect()
    }
}

/// The pattern that the type `written` types, when `parent` is a `let` or a parameter.
fn match_site(parent: &SyntaxNode, written: &ast::Type) -> Option<SyntaxNode> {
    let same = |other: Option<ast::Type>| other.is_some_and(|ty| ty.syntax() == written.syntax());
    if let Some(statement) = ast::LetStmt::cast(parent.clone()) {
        return same(statement.ty()).then(|| statement.pat()).flatten().map(|pattern| pattern.syntax().clone());
    }
    let parameter = ast::Param::cast(parent.clone())?;
    same(parameter.ty()).then(|| parameter.pat()).flatten().map(|pattern| pattern.syntax().clone())
}

/// The statement, or the value a block ends with, that holds `node`.
fn unit_of(node: &SyntaxNode, owner: &SyntaxNode) -> Option<SyntaxNode> {
    node.ancestors().take_while(|up| up != owner).find(|up| matches!(up.kind(), SyntaxKind::LET_STMT | SyntaxKind::EXPR_STMT) || up.parent().is_some_and(|parent| parent.kind() == SyntaxKind::STMT_LIST))
}

/// The start and the end, as line and column, of the range a key names.
fn parse_key(key: &str) -> Option<((usize, usize), (usize, usize))> {
    let (start, end) = key.split_once('-')?;
    let place = |text: &str| text.split_once(':').and_then(|(line, column)| Some((line.parse().ok()?, column.parse().ok()?)));
    Some((place(start)?, place(end)?))
}
