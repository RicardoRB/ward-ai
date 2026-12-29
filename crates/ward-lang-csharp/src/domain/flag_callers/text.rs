//! The text of a [`Summary`], which the engine keeps in the cache: JSON arrays with a format number
//! first. [`Summary::decode`] reads only what [`Summary::encode`] writes.

use super::summary::{Call, Flag, Method, Summary, Target, Type};
use crate::domain::smells::{Arguments, Parameter};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::Span;

/// The number of this form of the text; another one is read as no summary.
const FORMAT: u32 = 1;

const BARE: u8 = 0;
const CREATION: u8 = 1;
const RECEIVER: u8 = 2;
const THIS: u8 = 3;
const CONSTRUCT: u8 = 4;

/// Name, optional, variadic and whether it takes a `bool`.
type ParameterRow = (String, bool, bool, bool);
/// Name, constructor, static and parameters.
type MethodRow = (String, bool, bool, Vec<ParameterRow>);
/// Name, namespace, partial, bases and methods.
type TypeRow = (String, String, bool, Vec<String>, Vec<MethodRow>);
/// The six numbers of a span.
type SpanRow = (usize, usize, usize, usize, usize, usize);
/// Method, constructor, index, name, span, whether its file flags it and its owner.
type FlagRow = (String, bool, usize, String, SpanRow, bool, Option<(usize, usize)>);
/// The kind of the target, its written name and the types of its declarations.
type TargetRow = (u8, Option<String>, Vec<String>);
/// Method, position, argument name, arguments, namespace, enclosing types and target.
type CallRow = (String, Option<usize>, Option<String>, usize, String, Vec<String>, TargetRow);
type Names = BTreeSet<String>;
/// The format, types, flags, calls, usings, global usings, statics, global statics and shadowed
/// names.
type Text = (u32, Vec<TypeRow>, Vec<FlagRow>, Vec<CallRow>, Names, Names, Names, Names, Names);

impl Summary {
    /// The text [`Self::decode`] reads.
    pub(super) fn encode(&self) -> String {
        let text: Text = (
            FORMAT,
            self.types.iter().map(type_row).collect(),
            self.flags.iter().map(flag_row).collect(),
            self.calls.iter().map(call_row).collect(),
            self.usings.clone(),
            self.global_usings.clone(),
            self.statics.clone(),
            self.global_statics.clone(),
            self.shadowed.clone(),
        );
        serde_json::to_string(&text).unwrap_or_default()
    }

    /// The summary that `text` holds, or none when it is not what [`Self::encode`] writes.
    pub(super) fn decode(text: &str) -> Option<Self> {
        let (format, types, flags, calls, usings, global_usings, statics, global_statics, shadowed): Text = serde_json::from_str(text).ok()?;
        if format != FORMAT {
            return None;
        }
        let types: Vec<Type> = types.into_iter().map(decode_type).collect();
        let flags = flags.into_iter().map(|row| decode_flag(row, &types)).collect::<Option<_>>()?;
        let calls = calls.into_iter().map(decode_call).collect::<Option<_>>()?;
        Some(Self { types, flags, calls, usings, global_usings, statics, global_statics, shadowed })
    }
}

fn type_row(declared: &Type) -> TypeRow {
    (declared.name.clone(), declared.namespace.clone(), declared.partial, declared.bases.clone(), declared.methods.iter().map(method_row).collect())
}

fn method_row(method: &Method) -> MethodRow {
    let parameters = method.parameters.iter().map(|p| (p.name.clone(), p.optional, p.variadic, p.takes_bool)).collect();
    (method.name.clone(), method.constructor, method.is_static, parameters)
}

fn flag_row(flag: &Flag) -> FlagRow {
    let span = &flag.span;
    let numbers = (span.start_line(), span.start_column(), span.end_line(), span.end_column(), span.start_offset(), span.end_offset());
    (flag.method.clone(), flag.constructor, flag.index, flag.name.clone(), numbers, flag.flags_itself, flag.owner)
}

fn call_row(call: &Call) -> CallRow {
    let Arguments { position, name, count } = call.arguments.clone();
    (call.method.clone(), position, name, count, call.namespace.clone(), call.enclosing.clone(), target_row(&call.target))
}

fn target_row(target: &Target) -> TargetRow {
    match target {
        Target::Bare => (BARE, None, Vec::new()),
        Target::Creation(created) => (CREATION, Some(created.clone()), Vec::new()),
        Target::Receiver { written, declared } => (RECEIVER, written.clone(), declared.clone()),
        Target::This => (THIS, None, Vec::new()),
        Target::Construct(written) => (CONSTRUCT, Some(written.clone()), Vec::new()),
    }
}

fn decode_type((name, namespace, partial, bases, methods): TypeRow) -> Type {
    let methods = methods.into_iter().map(decode_method).collect();
    Type { name, namespace, partial, bases, methods }
}

fn decode_method((name, constructor, is_static, parameters): MethodRow) -> Method {
    let parameters = parameters.into_iter().map(|(name, optional, variadic, takes_bool)| Parameter { name, optional, variadic, takes_bool }).collect();
    Method { name, constructor, is_static, parameters }
}

/// A flag whose span is one and whose owner is a method of `types`.
fn decode_flag((method, constructor, index, name, numbers, flags_itself, owner): FlagRow, types: &[Type]) -> Option<Flag> {
    let (start_line, start_column, end_line, end_column, start, end) = numbers;
    let span = Span::new(start_line, start_column, end_line, end_column, start, end).ok()?;
    if let Some((declared, held)) = owner {
        types.get(declared)?.methods.get(held)?;
    }
    Some(Flag { method, constructor, index, name, span, flags_itself, owner })
}

fn decode_call((method, position, name, count, namespace, enclosing, target): CallRow) -> Option<Call> {
    let target = decode_target(target)?;
    Some(Call { method, arguments: Arguments { position, name, count }, namespace, enclosing, target })
}

fn decode_target((kind, written, declared): TargetRow) -> Option<Target> {
    if kind == RECEIVER {
        return Some(Target::Receiver { written, declared });
    }
    if !declared.is_empty() {
        return None;
    }
    match (kind, written) {
        (BARE, None) => Some(Target::Bare),
        (CREATION, Some(created)) => Some(Target::Creation(created)),
        (THIS, None) => Some(Target::This),
        (CONSTRUCT, Some(written)) => Some(Target::Construct(written)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    fn call(target: Target, position: Option<usize>, name: Option<&str>) -> Call {
        let arguments = Arguments { position, name: name.map(str::to_owned), count: 2 };
        Call { method: "M".to_owned(), arguments, namespace: "App".to_owned(), enclosing: vec!["Outer".to_owned(), "A".to_owned()], target }
    }

    fn flag(owner: Option<(usize, usize)>) -> Flag {
        let span = Span::new(1, 2, 3, 4, 5, 9).expect("span");
        Flag { method: "M".to_owned(), constructor: owner.is_none(), index: 1, name: "loud".to_owned(), span, flags_itself: owner.is_some(), owner }
    }

    /// A partial type with an optional and a `params` parameter, a flag with and without a type,
    /// every target and every `using` form.
    fn every_shape() -> Summary {
        let parameters = vec![
            Parameter { name: "count".to_owned(), optional: false, variadic: false, takes_bool: false },
            Parameter { name: "loud".to_owned(), optional: true, variadic: false, takes_bool: true },
            Parameter { name: "rest".to_owned(), optional: false, variadic: true, takes_bool: false },
        ];
        let methods = vec![Method { name: "M".to_owned(), constructor: false, is_static: true, parameters }];
        let declared = Type { name: "A".to_owned(), namespace: "App".to_owned(), partial: true, bases: vec!["Base".to_owned()], methods };
        let calls = [
            call(Target::Bare, Some(0), None),
            call(Target::Creation("A".to_owned()), None, Some("loud")),
            call(Target::Receiver { written: Some("a.b".to_owned()), declared: Vec::new() }, Some(0), None),
            call(Target::Receiver { written: None, declared: vec!["A".to_owned()] }, Some(0), None),
            call(Target::This, Some(0), None),
            call(Target::Construct("A \"quoted\"\n".to_owned()), Some(0), None),
        ];
        Summary {
            types: vec![declared],
            flags: vec![flag(Some((0, 0))), flag(None)],
            calls: calls.into_iter().collect(),
            usings: names(&["App.Other"]),
            global_usings: names(&["System"]),
            statics: names(&["App.Helpers"]),
            global_statics: names(&["App.Tools"]),
            shadowed: names(&["Alias", "Local"]),
        }
    }

    #[test]
    fn a_summary_of_every_shape_reads_back_from_its_text() {
        let summary = every_shape();
        assert_eq!(Summary::decode(&summary.encode()), Some(summary));
    }

    #[test]
    fn an_empty_summary_reads_back_from_its_text() {
        let empty = Summary::default().encode();
        assert_eq!(empty, "[1,[],[],[],[],[],[],[],[]]");
        assert_eq!(Summary::decode(&empty), Some(Summary::default()));
    }

    #[test]
    fn a_text_that_encode_does_not_write_is_no_summary() {
        let written = every_shape().encode();
        let owner_of_no_type = r#"[1,[],[["M",false,0,"f",[1,1,1,2,0,1],false,[0,0]]],[],[],[],[],[],[]]"#;
        let owner_of_no_method = r#"[1,[["A","",false,[],[]]],[["M",false,0,"f",[1,1,1,2,0,1],false,[0,0]]],[],[],[],[],[],[]]"#;
        let no_span = r#"[1,[],[["M",false,0,"f",[0,0,0,0,1,0],false,null]],[],[],[],[],[],[]]"#;
        let call = |target: &str| format!(r#"[1,[],[],[["M",0,null,1,"",[],{target}]],[],[],[],[],[]]"#);
        assert!(Summary::decode(&call("[0,null,[]]")).is_some());
        for text in [
            "",
            "{}",
            "[2,[],[],[],[],[],[],[],[]]",
            "[1,[],[],[],[],[],[],[]]",
            "[1,[],[],[],[],[],[],[],[],[]]",
            &written[..written.len() - 1],
            owner_of_no_type,
            owner_of_no_method,
            no_span,
            &call("[9,null,[]]"),
            &call(r#"[0,"x",[]]"#),
            &call("[1,null,[]]"),
            &call(r#"[3,null,["A"]]"#),
        ] {
            assert!(Summary::decode(text).is_none(), "{text}");
        }
    }
}
