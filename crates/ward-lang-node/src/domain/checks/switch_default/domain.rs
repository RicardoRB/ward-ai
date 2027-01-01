//! The values a switch subject can take, from its type.

use super::Context;
use super::labels::{literal, member};
use crate::domain::checks::type_text::split_outer;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::TypeKind;

/// The values `typeof` can give.
const TYPEOF_RESULTS: [&str; 8] = ["string", "number", "bigint", "boolean", "symbol", "undefined", "object", "function"];
/// The types no set of cases covers.
const OPEN: [&str; 10] = ["string", "number", "bigint", "symbol", "object", "any", "unknown", "String", "Number", "Object"];
/// The generic types whose values are objects.
const OPEN_GENERICS: [&str; 6] = ["Array<", "ReadonlyArray<", "Record<", "Map<", "Set<", "Promise<"];

/// The most strings a template literal type is read as.
const MAX_TEMPLATE_VALUES: usize = 64;

/// The values a type holds.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Domain {
    /// Every value, by the key a label of it has.
    Finite(BTreeSet<String>),
    /// More values than cases can name.
    Open,
    /// The type is not known.
    Unknown,
}

/// What the type of an expression at one switch is read with.
pub(super) struct Types<'a, 'u> {
    pub(super) context: &'a Context<'u>,
    pub(super) ancestors: &'a [&'a SyntaxNode],
    /// The keys of the case labels of the switch.
    pub(super) labels: &'a [Option<String>],
}

impl Types<'_, '_> {
    /// The values of `expression`, and whether they come from the written type rather than a fact.
    pub(super) fn of(&self, expression: &SyntaxNode) -> (Domain, bool) {
        let fact = self.fact(expression);
        if fact != Domain::Unknown {
            return (fact, false);
        }
        let file = self.context.written();
        let written = file.type_of(expression, self.ancestors).or_else(|| file.bound_type(expression));
        (written.map_or(Domain::Unknown, |ty| self.text(&ty)), true)
    }

    fn fact(&self, expression: &SyntaxNode) -> Domain {
        let types = self.context.types;
        let Some(ty) = types.type_of(&expression.span) else { return Domain::Unknown };
        if ty.array_depth > 0 {
            return Domain::Open;
        }
        match types.shape_of(&expression.span).map(|shape| shape.kind) {
            Some(TypeKind::Enum) => types.members_of(&expression.span).filter(|members| !members.fields.is_empty()).map_or(
                Domain::Unknown,
                |members| Domain::Finite(members.fields.iter().map(|field| member(&format!("{}.{}", ty.name, field.name))).collect()),
            ),
            Some(TypeKind::Class | TypeKind::Interface) => Domain::Open,
            _ => self.text(&ty.display()),
        }
    }

    /// The values of the union that `ty` writes. One open member makes the whole type open.
    fn text(&self, ty: &str) -> Domain {
        let mut values = BTreeSet::new();
        let mut unknown = false;
        for part in split_outer(ty, '|').into_iter().map(str::trim).filter(|part| !part.is_empty()) {
            match self.member(part) {
                Domain::Finite(found) => values.extend(found),
                Domain::Open => return Domain::Open,
                Domain::Unknown => unknown = true,
            }
        }
        if unknown { Domain::Unknown } else { Domain::Finite(values) }
    }

    fn member(&self, part: &str) -> Domain {
        let one = |key: &str| Domain::Finite(BTreeSet::from([key.to_owned()]));
        match part {
            "boolean" => Domain::Finite(BTreeSet::from(["b:true".to_owned(), "b:false".to_owned()])),
            "void" => one("undefined"),
            "never" => Domain::Finite(BTreeSet::new()),
            _ if part.starts_with('`') && part.contains("${") => self.template(part),
            _ if is_open(part) => Domain::Open,
            _ => literal(part).map_or_else(|| self.named(part), |key| one(&key)),
        }
    }

    /// The strings of a template literal type whose every placeholder has a few literal values;
    /// open otherwise.
    fn template(&self, written: &str) -> Domain {
        let Some(mut rest) = written.strip_prefix('`').and_then(|rest| rest.strip_suffix('`')) else {
            return Domain::Open;
        };
        let mut values = vec![String::new()];
        while let Some((literal, tail)) = rest.split_once("${") {
            let Some((held, after)) = tail.split_once('}') else {
                return Domain::Open;
            };
            let Some(choices) = self.choices(&self.context.written().written_out(held)) else {
                return Domain::Open;
            };
            values = values.iter().flat_map(|value| choices.iter().map(move |choice| format!("{value}{literal}{choice}"))).collect();
            if values.len() > MAX_TEMPLATE_VALUES {
                return Domain::Open;
            }
            rest = after;
        }
        Domain::Finite(values.into_iter().map(|value| format!("s:{value}{rest}")).collect())
    }

    /// The texts that a placeholder of the type `held` can give.
    fn choices(&self, held: &str) -> Option<Vec<String>> {
        let Domain::Finite(found) = self.text(held) else {
            return None;
        };
        found.iter().map(|key| key.strip_prefix("s:").or_else(|| key.strip_prefix("n:")).or_else(|| key.strip_prefix("b:")).map(str::to_owned)).collect()
    }

    /// An enum, a member of one, a class or an interface.
    fn named(&self, part: &str) -> Domain {
        let written = self.context.written();
        if let Some(members) = written.enum_members(part) {
            return Domain::Finite(members.iter().map(|name| member(&format!("{part}.{name}"))).collect());
        }
        if written.is_declared_type(part.split('<').next().unwrap_or(part)) {
            return Domain::Open;
        }
        let Some((owner, _)) = part.rsplit_once('.') else { return Domain::Unknown };
        // `Owner.Name` is an enum member when the file declares the enum or a case names one of it
        let owner_key = member(&format!("{owner}."));
        let is_enum = written.enum_members(owner).is_some() || self.labels.iter().flatten().any(|label| label.starts_with(&owner_key));
        if is_enum { Domain::Finite(BTreeSet::from([member(part)])) } else { Domain::Unknown }
    }
}

/// Whether the text writes a type of more values than cases can name.
fn is_open(part: &str) -> bool {
    OPEN.contains(&part)
        || part.ends_with("[]")
        || part.starts_with(['{', '['])
        || part.starts_with("readonly ")
        || part.contains("=>")
        || OPEN_GENERICS.iter().any(|prefix| part.starts_with(prefix))
        || ["string&", "string &", "(string&", "(string &"].iter().any(|prefix| part.starts_with(prefix))
}

/// The results `typeof operand` can give: fewer than all when the type of the operand says so.
pub(super) fn typeof_results(context: &Context, operand: &SyntaxNode, ancestors: &[&SyntaxNode]) -> BTreeSet<String> {
    let all = || TYPEOF_RESULTS.iter().map(|result| format!("s:{result}")).collect();
    let types = Types { context, ancestors, labels: &[] };
    let ty = context
        .types
        .type_of(&operand.span)
        .map(|ty| ty.display())
        .or_else(|| (!context.javascript).then(|| context.written().type_of(operand, ancestors)).flatten());
    let Some(ty) = ty else { return all() };
    let results: Option<BTreeSet<String>> = split_outer(&ty, '|')
        .into_iter()
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| types.typeof_result(part).map(|result| format!("s:{result}")))
        .collect();
    results.unwrap_or_else(all)
}

impl Types<'_, '_> {
    /// The one `typeof` result of the values of a union member, when it has only one.
    fn typeof_result(&self, part: &str) -> Option<&'static str> {
        if let Some(named) = ["string", "number", "bigint", "boolean", "symbol", "undefined"].into_iter().find(|name| *name == part) {
            return Some(named);
        }
        if part.ends_with("[]") || part.starts_with(['{', '[']) || part == "null" {
            return Some("object");
        }
        if part.contains("=>") {
            return Some("function");
        }
        match literal(part)?.split_once(':')?.0 {
            "s" => Some("string"),
            "n" if part.ends_with('n') => Some("bigint"),
            "n" => Some("number"),
            "b" => Some("boolean"),
            _ => None,
        }
    }
}
