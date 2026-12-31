//! The checks whose rule body carries a parameter besides the message.
use super::{with_body, with_limit};
use crate::domain::checks as c;
use crate::domain::checks::support::FindCheck;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::regex::JavaRegex;

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("statement-list".to_owned(), with_body(statement_list)),
        // Takes the body for its `certainty`: a callee may be known to be immutable elsewhere.
        ("call-in-dataclass-default".to_owned(), with_body(call_in_dataclass_default)),
        ("function-name".to_owned(), with_body(function_name)),
        ("declared-name".to_owned(), with_body(declared_name)),
        ("parameter-name".to_owned(), with_body(parameter_name)),
        ("local-variable-name".to_owned(), with_body(local_variable_name)),
        ("aliased-text".to_owned(), with_body(aliased_text)),
        ("loop-variable".to_owned(), with_body(loop_variable)),
        ("dunder-return".to_owned(), with_body(dunder_return)),
        ("percent-format".to_owned(), with_body(percent_format)),
        ("dot-format".to_owned(), with_body(dot_format)),
        ("ancestor-check".to_owned(), with_body(ancestor_check)),
        ("class-protocol".to_owned(), with_body(class_protocol)),
        ("same-module-call".to_owned(), with_body(same_module_call)),
        ("class-override".to_owned(), with_body(class_override)),
        ("docstring".to_owned(), with_body(docstring)),
        ("handler-body".to_owned(), handler_body_factory()),
        (
            "comparison-operator".to_owned(),
            with_body(comparison_operator),
        ),
        ("call-signature".to_owned(), with_body(call_signature)),
        ("class-hierarchy".to_owned(), with_body(class_hierarchy)),
        ("method-body".to_owned(), with_body(method_body)),
        ("class-limit".to_owned(), class_limit_factory()),
        ("strict-call".to_owned(), with_body(strict_call)),
        ("call-to".to_owned(), with_body(call_to)),
        ("module-order".to_owned(), with_body(module_order)),
        ("min-max-builtin".to_owned(), with_body(min_max_builtin)),
        ("logging-format".to_owned(), with_body(logging_format)),
        ("logging-args".to_owned(), with_body(logging_args)),
        ("unused-name".to_owned(), with_body(unused_name)),
        ("python-source-check".to_owned(), with_body(source_check)),
        ("unpacking-count".to_owned(), with_body(unpacking_count)),
        (
            "consecutive-statements".to_owned(),
            with_body(consecutive_statements),
        ),
        (
            "metaclass-argument".to_owned(),
            with_body(metaclass_argument),
        ),
        ("else-after-jump".to_owned(), with_body(else_after_jump)),
        (
            "try-body-length".to_owned(),
            with_limit("max-try-statements", c::try_body_length),
        ),
        (
            "modified-iteration".to_owned(),
            with_body(modified_iteration),
        ),
        ("python-import-order".to_owned(), import_order_factory()),
        ("python-mutable-class-default".to_owned(), mutable_class_default_factory()),
        ("python-import-sections".to_owned(), import_sections_factory()),
        (
            "too-many-locals".to_owned(),
            with_limit("max-locals", c::too_many_locals),
        ),
        (
            "positional-parameter-count".to_owned(),
            with_limit("max-positional-arguments", c::positional_parameter_count),
        ),
        (
            "python-doc-line-too-long".to_owned(),
            with_limit("max-doc-length", c::doc_line_too_long),
        ),
        ("python-illegal-import".to_owned(), with_body(illegal_import)),
        ("python-banned-import-from".to_owned(), with_body(banned_import_from)),
        ("python-banned-import-alias".to_owned(), with_body(banned_import_alias)),
        ("python-banned-module-level-import".to_owned(), with_body(banned_module_level_import)),
        ("python-missing-required-import".to_owned(), with_body(missing_required_import)),
        ("python-npath".to_owned(), with_limit("max", c::npath)),
        ("python-method-count".to_owned(), with_limit("max-total", c::method_count)),
        (
            "too-many-public-methods".to_owned(),
            with_limit("max-public-methods", c::too_many_public_methods),
        ),
    ])
}

fn call_in_dataclass_default(_: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    Ok(Box::new(c::call_in_dataclass_default))
}

fn name_pattern(body: &RuleBody) -> Result<JavaRegex, BodyError> {
    JavaRegex::new(&body.required("pattern")?).map_err(|e| BodyError::Invalid(e.to_string()))
}

fn function_name(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    Ok(c::function_name(name_pattern(body)?))
}

fn declared_name(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    Ok(c::declared_name(name_pattern(body)?))
}

fn parameter_name(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    Ok(c::parameter_name(name_pattern(body)?))
}

fn statement_list(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    match body.required("problem")?.as_str() {
        "unnecessary-pass" => Ok(c::statement_list(false)),
        "unnecessary-ellipsis" => Ok(c::statement_list(true)),
        other => Err(BodyError::Invalid(format!("unknown problem '{other}'"))),
    }
}

fn else_after_jump(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    Ok(c::else_after_jump(body.required("jump")?))
}

fn dunder_return(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let expected = body.required("returns")?;
    c::dunder_return(
        body.required("method")?,
        &expected,
        body.boolean_or("non-negative", false)?,
    )
    .ok_or_else(|| BodyError::Invalid(format!("unknown type '{expected}'")))
}

fn percent_format(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let problem = body.required("problem")?;
    c::percent_format(problem.clone())
        .ok_or_else(|| BodyError::Invalid(format!("unknown problem '{problem}'")))
}

fn dot_format(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let problem = body.required("problem")?;
    c::dot_format(problem.clone())
        .ok_or_else(|| BodyError::Invalid(format!("unknown problem '{problem}'")))
}

fn ancestor_check(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let inside = match body.required("mode")?.as_str() {
        "inside" => true,
        "outside" => false,
        other => return Err(BodyError::Invalid(format!("unknown mode '{other}'"))),
    };
    let pattern = body
        .string("text")?
        .map(|source| JavaRegex::new(&source).map_err(|e| BodyError::Invalid(e.to_string())))
        .transpose()?;
    let first_token = body.string("first-token")?;
    let boundary = c::Boundary {
        allowed: body.optional_strings("allowed")?,
        stop: body.optional_strings("stop")?,
    };
    Ok(c::ancestor_check(
        body.strings("kinds")?,
        boundary,
        inside,
        pattern,
        first_token,
    ))
}

fn class_protocol(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let problem = body.required("problem")?;
    c::class_protocol(&problem)
        .ok_or_else(|| BodyError::Invalid(format!("unknown problem '{problem}'")))
}

fn same_module_call(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let problem = body.required("problem")?;
    c::same_module_call(&problem)
        .ok_or_else(|| BodyError::Invalid(format!("unknown problem '{problem}'")))
}

fn class_override(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let problem = body.required("problem")?;
    c::class_override(&problem)
        .ok_or_else(|| BodyError::Invalid(format!("unknown problem '{problem}'")))
}

fn source_check(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let problem = body.required("problem")?;
    c::source_check(&problem)
        .ok_or_else(|| BodyError::Invalid(format!("unknown problem '{problem}'")))
}

fn docstring(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let problem = body.required("problem")?;
    c::docstring_check(&problem)
        .ok_or_else(|| BodyError::Invalid(format!("unknown problem '{problem}'")))
}

fn comparison_operator(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let problem = body.required("problem")?;
    c::comparison_operator(&problem)
        .ok_or_else(|| BodyError::Invalid(format!("unknown problem '{problem}'")))
}

fn handler_body_factory() -> CheckFactory {
    CheckFactory::new(|body: &RuleBody| {
        let pattern = JavaRegex::new(&body.required("body")?)
            .map_err(|e| BodyError::Invalid(e.to_string()))?;
        let check = c::HandlerBodyCheck::new(
            pattern,
            body.boolean_or("sole", false)?,
            body.boolean_or("unless-later", false)?,
            body.required("message")?,
        )
        .broad(body.boolean_or("broad", false)?);
        Ok(BuiltCheck::Unit(Box::new(check)))
    })
}

fn aliased_text(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let pattern =
        JavaRegex::new(&body.required("text")?).map_err(|e| BodyError::Invalid(e.to_string()))?;
    Ok(c::aliased_text(body.strings("kinds")?, pattern))
}

fn loop_variable(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let problem = body.required("problem")?;
    c::loop_variable(&problem)
        .ok_or_else(|| BodyError::Invalid(format!("unknown problem '{problem}'")))
}

fn call_signature(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let problem = body.required("problem")?;
    c::call_signature(&problem)
        .ok_or_else(|| BodyError::Invalid(format!("unknown problem '{problem}'")))
}

fn class_hierarchy(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let problem = body.required("problem")?;
    c::class_hierarchy(&problem)
        .ok_or_else(|| BodyError::Invalid(format!("unknown problem '{problem}'")))
}

fn method_body(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let problem = body.required("problem")?;
    c::method_body(&problem)
        .ok_or_else(|| BodyError::Invalid(format!("unknown problem '{problem}'")))
}

/// The class limits: `min` for public-methods, `max` for the others; the message names both.
fn class_limit_factory() -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        let problem = body.required("problem")?;
        let key = if problem == "public-methods" {
            "min"
        } else {
            "max"
        };
        let limit = body.integer(key)?;
        let message = body
            .required("message")?
            .replace("{min}", &limit.to_string())
            .replace("{max}", &limit.to_string());
        let find = c::class_limit(&problem, limit)
            .ok_or_else(|| BodyError::Invalid(format!("unknown problem '{problem}'")))?;
        Ok(BuiltCheck::Unit(Box::new(FindCheck::new(message, find))))
    })
}

fn local_variable_name(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let pattern = JavaRegex::new(&body.required("pattern")?).map_err(|e| BodyError::Invalid(e.to_string()))?;
    Ok(c::local_variable_name(pattern))
}

fn module_order(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let value = body.required("problem")?;
    c::module_order(&value).ok_or_else(|| BodyError::Invalid(format!("unknown problem '{value}'")))
}

fn logging_format(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let value = body.required("problem")?;
    c::logging_format(&value)
        .ok_or_else(|| BodyError::Invalid(format!("unknown problem '{value}'")))
}

fn logging_args(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let value = body.required("problem")?;
    c::logging_args(&value).ok_or_else(|| BodyError::Invalid(format!("unknown problem '{value}'")))
}

fn min_max_builtin(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let value = body.required("builtin")?;
    c::min_max_builtin(&value)
        .ok_or_else(|| BodyError::Invalid(format!("unknown builtin '{value}'")))
}

fn strict_call(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let call =
        JavaRegex::new(&body.required("call")?).map_err(|e| BodyError::Invalid(e.to_string()))?;
    let target = body.required("target")?;
    c::strict_call(
        call,
        body.integer("minimum-minor")?,
        body.integer("minimum-arguments")?,
        &target,
    )
    .ok_or_else(|| BodyError::Invalid(format!("target version {target} is not of the form py3NN")))
}

fn unused_name(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let problem = body.required("problem")?;
    c::unused_name(&problem)
        .ok_or_else(|| BodyError::Invalid(format!("unknown problem '{problem}'")))
}

fn unpacking_count(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let problem = body.required("problem")?;
    c::unpacking_count(&problem)
        .ok_or_else(|| BodyError::Invalid(format!("unknown problem '{problem}'")))
}

fn consecutive_statements(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let problem = body.required("problem")?;
    c::consecutive_statements(&problem)
        .ok_or_else(|| BodyError::Invalid(format!("unknown problem '{problem}'")))
}

fn metaclass_argument(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let problem = body.required("problem")?;
    c::metaclass_argument(&problem)
        .ok_or_else(|| BodyError::Invalid(format!("unknown problem '{problem}'")))
}

fn import_order_factory() -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        let check = c::ImportOrderCheck::new(body.required("message")?);
        Ok(BuiltCheck::Project(Box::new(check)))
    })
}

fn mutable_class_default_factory() -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        let check = c::MutableClassDefaultCheck::new(body.required("message")?);
        Ok(BuiltCheck::Project(Box::new(check)))
    })
}

fn import_sections_factory() -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        let check = c::ImportSectionsCheck::new(body.required("separator-message")?, body.required("message")?);
        Ok(BuiltCheck::Project(Box::new(check)))
    })
}

fn modified_iteration(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let kind = body.required("kind")?;
    c::modified_iteration(&kind).ok_or_else(|| BodyError::Invalid(format!("unknown kind '{kind}'")))
}

fn call_to(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let lacks = match (body.string("lacks")?, body.integer_or("lacks-in-argument", usize::MAX)?) {
        (Some(needle), index) if index != usize::MAX => Some((index, needle)),
        (None, usize::MAX) => None,
        _ => {
            return Err(BodyError::Invalid(
                "lacks and lacks-in-argument go together".to_owned(),
            ));
        }
    };
    let below = body.integer_or("positional-below", usize::MAX)?;
    Ok(c::call_to(c::CallSpec {
        callees: body.strings("callees")?,
        positional_below: (below != usize::MAX).then_some(below),
        keyword: body.string("keyword")?,
        first_argument: body.string("first-argument")?,
        lacks,
        exempt_chain: if body.contains("exempt-chain") {
            body.string_list("exempt-chain")?
        } else {
            Vec::new()
        },
        in_async: body.boolean_or("in-async", false)?,
        as_statement: body.boolean_or("as-statement", false)?,
        in_class_base: body.string("in-class-base")?,
    }))
}

fn illegal_import(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    Ok(c::illegal_import(body.string_list("modules")?))
}

fn banned_import_from(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    Ok(c::banned_import_from(body.string_list("modules")?))
}

fn banned_import_alias(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    Ok(c::banned_import_alias(body.string_list("aliases")?))
}

fn banned_module_level_import(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    Ok(c::banned_module_level_import(body.string_list("modules")?))
}

fn missing_required_import(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    Ok(c::missing_required_import(body.string_list("imports")?))
}
