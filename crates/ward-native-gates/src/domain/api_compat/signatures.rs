//! The text and the comparison keys of types and their parameters.

use ward_analysis_api::domain::api::{
    ApiParameter, ApiType, ApiTypeKind, ApiTypeParameter, ApiTypeRef,
};

fn join(refs: &[ApiTypeRef], separator: &str, text: bool) -> String {
    let parts: Vec<&str> = refs
        .iter()
        .map(|r| if text { r.text.as_str() } else { r.key.as_str() })
        .collect();
    parts.join(separator)
}

pub(super) fn of(type_: &ApiType) -> String {
    let mut text = format!("{} ", type_.visibility.name());
    if type_.is_final && !matches!(type_.kind, ApiTypeKind::Enum | ApiTypeKind::Record) {
        text.push_str("final ");
    }
    if type_.is_sealed {
        text.push_str("sealed ");
    }
    if type_.is_abstract && type_.kind == ApiTypeKind::Class {
        text.push_str("abstract ");
    }
    text.push_str(&format!("{} {}", type_.kind.name(), type_.name));
    if !type_.type_parameters.is_empty() {
        let parameters: Vec<String> = type_.type_parameters.iter().map(parameter).collect();
        text.push_str(&format!("<{}>", parameters.join(", ")));
    }
    text
}

fn parameter(parameter: &ApiTypeParameter) -> String {
    let variance = if parameter.variance.is_empty() {
        String::new()
    } else {
        format!("{} ", parameter.variance)
    };
    let bounds = if parameter.bounds.is_empty() {
        String::new()
    } else {
        format!(" extends {}", join(&parameter.bounds, " & ", true))
    };
    format!("{variance}{}{bounds}", parameter.name)
}

fn shape(parameters: &[ApiTypeParameter]) -> Vec<String> {
    parameters
        .iter()
        .map(|p| format!("{}:{}", p.variance, join(&p.bounds, "&", false)))
        .collect()
}

pub(super) fn type_parameters_differ(before: &[ApiTypeParameter], after: &[ApiTypeParameter]) -> bool {
    shape(before) != shape(after)
}

pub(super) fn parameter_keys(parameters: &[ApiParameter]) -> Vec<&str> {
    parameters.iter().map(|p| p.type_ref.key.as_str()).collect()
}

pub(super) fn bounds(parameters: &[ApiTypeParameter]) -> Vec<String> {
    parameters.iter().map(|p| join(&p.bounds, "&", false)).collect()
}
