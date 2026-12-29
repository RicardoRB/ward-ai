//! The type the file writes for an expression.

use super::Written;
use super::syntax::{child, joined, unwrap};
use super::types::{array_of, argument_of, members, set_element_of, union, widened, without_nullish};
use crate::domain::checks::type_text::written_text;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::leaf_text;

/// How deep a value is followed.
const MAX_DEPTH: usize = 16;
/// How many expressions one question reads, so that arrays of arrays of names stay cheap.
const MAX_STEPS: usize = 512;
const COMPARISONS: [&str; 10] =
    ["'<'", "'>'", "'<='", "'>='", "'=='", "'!='", "'==='", "'!=='", "'instanceof'", "'in'"];

/// How far one question has gone.
#[derive(Default)]
pub(super) struct Trail {
    depth: usize,
    steps: usize,
}

impl Written<'_> {
    pub(super) fn value_type(&self, value: &SyntaxNode, ancestors: &[&SyntaxNode], trail: &mut Trail) -> Option<String> {
        if trail.depth >= MAX_DEPTH || trail.steps >= MAX_STEPS {
            return None;
        }
        trail.depth += 1;
        trail.steps += 1;
        let found = self.shape_type(unwrap(value), ancestors, trail);
        trail.depth -= 1;
        found
    }

    fn shape_type(&self, value: &SyntaxNode, ancestors: &[&SyntaxNode], trail: &mut Trail) -> Option<String> {
        if value.kind == "templateStringLiteral" {
            return Some("string".to_owned());
        }
        if value.kind == "arrayLiteral" {
            return self.array_type(value, ancestors, trail);
        }
        match value.children.as_slice() {
            [] => self.leaf_type(value, trail),
            [first, second] => self.pair_type(first, second, ancestors, trail),
            [first, second, third] => self.triple_type(value, [first, second, third], ancestors, trail),
            [object, dot, hash, member] if dot.kind == "'.'" && hash.kind == "'#'" => {
                self.field_type(object, &joined(member), ancestors, trail)
            }
            [_, mark, yes, colon, no] if mark.kind == "'?'" && colon.kind == "':'" => {
                let yes = self.branch_type(yes, ancestors, trail)?;
                let no = self.branch_type(no, ancestors, trail)?;
                Some(union([yes.as_str(), no.as_str()]))
            }
            [import, open, _, _] if import.kind == "'import'" && open.kind == "'('" => Some("Promise<unknown>".to_owned()),
            [new, ..] if new.kind == "'new'" => self.constructed(value),
            _ => None,
        }
    }

    fn leaf_type(&self, leaf: &SyntaxNode, trail: &mut Trail) -> Option<String> {
        let literal = literal_text(leaf);
        if let Some(literal) = literal {
            return Some(widened(&literal).to_owned());
        }
        match leaf_text(leaf) {
            "null" if leaf.kind != "Identifier" => Some("null".to_owned()),
            "undefined" if self.binding(leaf).is_none() => Some("undefined".to_owned()),
            _ if leaf.kind == "Identifier" => self.named(leaf, trail),
            _ => None,
        }
    }

    fn pair_type(&self, first: &SyntaxNode, second: &SyntaxNode, ancestors: &[&SyntaxNode], trail: &mut Trail) -> Option<String> {
        match (first.kind.as_str(), second.kind.as_str()) {
            (_, "arguments") => self.call_type(first, second, ancestors, trail),
            (_, "'!'") => without_nullish(&self.value_type(first, ancestors, trail)?),
            (_, "satisfiesClause") => self.value_type(first, ancestors, trail),
            ("'typeof'", _) => Some("string".to_owned()),
            ("'!'" | "'delete'", _) => Some("boolean".to_owned()),
            ("'void'", _) => Some("undefined".to_owned()),
            ("'-'" | "'+'", _) => {
                let ty = self.value_type(second, ancestors, trail)?;
                (ty == "number" || (first.kind == "'-'" && ty == "bigint")).then_some(ty)
            }
            ("'await'", _) => self.awaited(&self.value_type(second, ancestors, trail)?),
            ("'new'", _) => self.constructed_from(second, None),
            _ => None,
        }
    }

    fn triple_type(
        &self,
        value: &SyntaxNode,
        [first, second, third]: [&SyntaxNode; 3],
        ancestors: &[&SyntaxNode],
        trail: &mut Trail,
    ) -> Option<String> {
        if first.kind == "'new'" {
            return self.constructed(value);
        }
        match second.kind.as_str() {
            "'as'" => self.cast_type(first, third, ancestors, trail),
            "'.'" | "'?.'" => self.field_type(first, &joined(third), ancestors, trail),
            kind if COMPARISONS.contains(&kind) => Some("boolean".to_owned()),
            _ => None,
        }
    }

    /// `x as T` is a `T`; `x as const` keeps the type of `x`.
    fn cast_type(&self, inner: &SyntaxNode, target: &SyntaxNode, ancestors: &[&SyntaxNode], trail: &mut Trail) -> Option<String> {
        let text = written_text(target);
        if text == "const" {
            self.value_type(inner, ancestors, trail)
        } else {
            self.known_type(&self.expanded(&text), ancestors)
        }
    }

    /// A branch of a conditional keeps a literal as it is.
    fn branch_type(&self, branch: &SyntaxNode, ancestors: &[&SyntaxNode], trail: &mut Trail) -> Option<String> {
        match literal_text(unwrap(branch)) {
            Some(literal) if widened(&literal) != "boolean" => Some(literal),
            _ => self.value_type(branch, ancestors, trail),
        }
    }

    fn awaited(&self, ty: &str) -> Option<String> {
        let [only] = members(ty)[..] else { return None };
        if self.index.declares_name("Promise") {
            return None;
        }
        let inner = self.expanded(&argument_of(only, "Promise")?);
        (inner != "unknown").then_some(inner)
    }

    /// An array of the types of all its elements, when each is known.
    fn array_type(&self, literal: &SyntaxNode, ancestors: &[&SyntaxNode], trail: &mut Trail) -> Option<String> {
        let elements: Vec<&SyntaxNode> = child(literal, "elementList")?
            .children
            .iter()
            .filter(|part| part.kind == "arrayElement")
            .collect();
        let mut types = Vec::new();
        for element in &elements {
            let value = child(element, "singleExpression")?;
            if child(element, "'...'").is_some() {
                types.push(self.spread_element(value, ancestors, trail)?);
            } else {
                let ty = self.value_type(value, ancestors, trail)?;
                types.push(if is_written_literal(value) { union(members(&ty).into_iter().map(widened)) } else { ty });
            }
        }
        (!types.is_empty()).then(|| array_of(&union(types.iter().map(String::as_str))))
    }

    /// The type of what `...value` puts into an array.
    pub(super) fn spread_element(&self, value: &SyntaxNode, ancestors: &[&SyntaxNode], trail: &mut Trail) -> Option<String> {
        let ty = self.value_type(value, ancestors, trail)?;
        super::types::element_of(&ty)
            .or_else(|| set_element_of(&ty).filter(|_| !self.index.declares_name("Set") && !self.index.declares_name("ReadonlySet")))
            .map(|element| self.expanded(&element))
    }
}

/// The text of a literal token: a string, a number or `true` and `false`.
fn literal_text(leaf: &SyntaxNode) -> Option<String> {
    if !leaf.children.is_empty() || leaf.kind == "Identifier" {
        return None;
    }
    let text = leaf_text(leaf);
    let number = leaf.kind.ends_with("IntegerLiteral") || leaf.kind == "DecimalLiteral";
    (leaf.kind == "StringLiteral" || number || matches!(text, "true" | "false")).then(|| text.to_owned())
}

/// Whether the type of the expression comes from literals: one, or a conditional of them.
fn is_written_literal(value: &SyntaxNode) -> bool {
    let value = unwrap(value);
    match value.children.as_slice() {
        [_, mark, yes, _, no] if mark.kind == "'?'" => is_written_literal(yes) && is_written_literal(no),
        _ => literal_text(value).is_some(),
    }
}
