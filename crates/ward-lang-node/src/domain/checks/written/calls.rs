//! The type the file writes for the result of a call: of a function or method it declares, or of a
//! standard global it does not declare itself.

use super::Written;
use super::syntax::{arguments, child, joined, only_child_chain, unwrap};
use super::types::{array_of, element_of, members, union, widened};
use super::values::Trail;
use super::functions::annotation;
use crate::domain::checks::type_text::written_text;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::leaf_text;

const PROMISE_STATICS: [&str; 6] = ["all", "allSettled", "any", "race", "resolve", "reject"];
const PROMISE_METHODS: [&str; 3] = ["then", "catch", "finally"];
/// The methods that give the array they are called on.
const SAME_ARRAY: [&str; 2] = ["reverse", "sort"];
/// The methods that give a new array of the same elements.
const COPIES: [&str; 4] = ["slice", "filter", "toReversed", "toSorted"];

/// A call: the callee, its arguments and the nodes above.
#[derive(Clone, Copy)]
struct Call<'a, 'n> {
    arguments: &'a SyntaxNode,
    ancestors: &'n [&'a SyntaxNode],
}

impl Written<'_> {
    pub(super) fn call_type(
        &self,
        callee: &SyntaxNode,
        list: &SyntaxNode,
        ancestors: &[&SyntaxNode],
        trail: &mut Trail,
    ) -> Option<String> {
        let callee = unwrap(callee);
        if leaf_text(callee) == "import" {
            return Some("Promise<unknown>".to_owned());
        }
        let call = Call { arguments: list, ancestors };
        match callee.children.as_slice() {
            [] if callee.kind == "Identifier" => self.function_result(callee),
            [object, dot, member] if matches!(dot.kind.as_str(), "'.'" | "'?.'") => {
                self.method_result(object, &joined(member), call, trail)
            }
            _ => None,
        }
    }

    fn function_result(&self, callee: &SyntaxNode) -> Option<String> {
        if self.binding(callee).is_some() {
            return self.signature_of(callee)?.returns;
        }
        self.index.scopes?;
        match leaf_text(callee) {
            "String" => Some("string".to_owned()),
            "Number" | "parseInt" | "parseFloat" => Some("number".to_owned()),
            "Boolean" => Some("boolean".to_owned()),
            _ => None,
        }
    }

    fn method_result(&self, object: &SyntaxNode, method: &str, call: Call<'_, '_>, trail: &mut Trail) -> Option<String> {
        let target = unwrap(object);
        if joined(target) == "this" {
            return self.method_signature(method, call.ancestors)?.returns;
        }
        if let Some(found) = self.global_result(target, method, call, trail) {
            return Some(found);
        }
        let ty = self.value_type(object, call.ancestors, trail)?;
        if PROMISE_METHODS.contains(&method) {
            let [only] = members(&ty)[..] else { return None };
            let promise = only.starts_with("Promise<") && !self.index.declares_name("Promise");
            return promise.then(|| "Promise<unknown>".to_owned());
        }
        if method == "split" {
            let strings = members(&ty).iter().all(|member| widened(member) == "string");
            return strings.then(|| "string[]".to_owned());
        }
        self.array_result(&ty, method, call, trail)
    }

    /// `Object.keys(..)` and the like, of a global the file does not declare.
    fn global_result(&self, target: &SyntaxNode, method: &str, call: Call<'_, '_>, trail: &mut Trail) -> Option<String> {
        if target.kind != "Identifier" || self.binding(target).is_some() || self.index.scopes.is_none() {
            return None;
        }
        match (leaf_text(target), method) {
            ("Object", "keys" | "getOwnPropertyNames") => Some("string[]".to_owned()),
            ("JSON", "stringify") => Some("string".to_owned()),
            ("Promise", method) if PROMISE_STATICS.contains(&method) => Some("Promise<unknown>".to_owned()),
            ("Array", "from") => match arguments(call.arguments)[..] {
                [(value, false)] => Some(array_of(&self.spread_element(value, call.ancestors, trail)?)),
                _ => None,
            },
            _ => None,
        }
    }

    /// An array method that keeps the element type, and `map` of an arrow whose value is known.
    fn array_result(&self, ty: &str, method: &str, call: Call<'_, '_>, trail: &mut Trail) -> Option<String> {
        let element = element_of(ty)?;
        if SAME_ARRAY.contains(&method) {
            return Some(ty.to_owned());
        }
        if COPIES.contains(&method) {
            return Some(array_of(&element));
        }
        match method {
            "concat" => {
                let same = arguments(call.arguments).into_iter().all(|(value, spread)| {
                    !spread
                        && self.value_type(value, call.ancestors, trail).is_some_and(|added| {
                            added == element || element_of(&added).as_deref() == Some(element.as_str())
                        })
                });
                same.then(|| array_of(&element))
            }
            "map" => self.mapped(call, trail),
            _ => None,
        }
    }

    /// The array `map` makes of an arrow that writes its result type, or returns an expression.
    fn mapped(&self, call: Call<'_, '_>, trail: &mut Trail) -> Option<String> {
        let [(callback, false), ..] = arguments(call.arguments)[..] else { return None };
        let arrow = only_child_chain(callback);
        let body = child(arrow, "arrowFunctionBody")?;
        if let Some(written) = annotation(arrow) {
            let written = self.expanded(&written_text(written));
            return super::functions::type_parameter_names(arrow).is_empty().then(|| array_of(&written));
        }
        if child(arrow, "'async'").is_some() {
            return Some("Promise<unknown>[]".to_owned());
        }
        let value = child(body, "singleExpression")?;
        let mut ancestors = call.ancestors.to_vec();
        ancestors.extend([call.arguments, arrow, body]);
        let ty = self.value_type(value, &ancestors, trail)?;
        Some(array_of(&union(members(&ty).into_iter().map(widened))))
    }
}
