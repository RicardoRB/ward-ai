//! The factories of the checks of what a project lists in its own configuration.

use crate::domain::checks::component_exports::ComponentExportsCheck;
use crate::domain::checks::layout::SpanCheck;
use crate::domain::checks::react_native;
use crate::domain::checks::restricted::{
    PathScope, RestrictedElement, RestrictedElementsCheck, RestrictedImportsCheck, RestrictedModule,
    RestrictedProperty, RestrictedPropertiesCheck,
};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::exclude_glob;

type Entry = BTreeMap<String, Vec<String>>;

fn globs(entry: &Entry, key: &str) -> Result<Vec<JavaRegex>, BodyError> {
    entry
        .get(key)
        .into_iter()
        .flatten()
        .map(|glob| exclude_glob(glob).map_err(|_| BodyError::Invalid(format!("invalid glob \"{glob}\" in '{key}'"))))
        .collect()
}

fn scope(entry: &Entry) -> Result<PathScope, BodyError> {
    Ok(PathScope::new(globs(entry, "paths")?, globs(entry, "exclude-paths")?))
}

fn single(entry: &Entry, key: &str) -> Option<String> {
    entry.get(key).and_then(|values| (values.len() == 1).then(|| values[0].clone())).filter(|value| !value.is_empty())
}

fn list(entry: &Entry, key: &str) -> Vec<String> {
    entry.get(key).cloned().unwrap_or_default()
}

fn only_keys(entry: &Entry, option: &str, allowed: &[&str]) -> Result<(), BodyError> {
    match entry.keys().find(|key| !allowed.contains(&key.as_str())) {
        Some(key) => Err(BodyError::Invalid(format!("unknown key '{key}' in '{option}'; expected {}", allowed.join(", ")))),
        None => Ok(()),
    }
}

fn module(entry: &Entry) -> Result<RestrictedModule, BodyError> {
    only_keys(entry, "imports", &["name", "pattern", "import-names", "message", "paths", "exclude-paths"])?;
    let pattern = single(entry, "pattern")
        .map(|glob| exclude_glob(&glob).map_err(|_| BodyError::Invalid(format!("invalid glob \"{glob}\" in 'pattern'"))))
        .transpose()?;
    let name = single(entry, "name");
    if name.is_none() && pattern.is_none() {
        return Err(BodyError::Invalid("each entry of 'imports' needs a 'name' or a 'pattern' string".to_owned()));
    }
    Ok(RestrictedModule::new(name, pattern, list(entry, "import-names"), single(entry, "message"), scope(entry)?))
}

fn restricted_imports(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let modules = body.string_tables("imports")?.iter().map(module).collect::<Result<Vec<_>, _>>()?;
    Ok(BuiltCheck::Unit(Box::new(RestrictedImportsCheck::new(modules, body.required("message")?))))
}

fn element(entry: &Entry) -> Result<RestrictedElement, BodyError> {
    only_keys(entry, "elements", &["name", "message", "paths", "exclude-paths"])?;
    let name = single(entry, "name").ok_or_else(|| BodyError::Invalid("each entry of 'elements' needs a 'name' string".to_owned()))?;
    Ok(RestrictedElement::new(name, single(entry, "message"), scope(entry)?))
}

fn restricted_elements(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let elements = body.string_tables("elements")?.iter().map(element).collect::<Result<Vec<_>, _>>()?;
    Ok(BuiltCheck::Unit(Box::new(RestrictedElementsCheck::new(elements, body.required("message")?))))
}

fn property(entry: &Entry) -> Result<RestrictedProperty, BodyError> {
    only_keys(entry, "properties", &["object", "property", "allow-objects", "message", "paths", "exclude-paths"])?;
    let (object, property) = (single(entry, "object"), single(entry, "property"));
    if object.is_none() && property.is_none() {
        return Err(BodyError::Invalid("each entry of 'properties' needs an 'object' or a 'property' string".to_owned()));
    }
    Ok(RestrictedProperty::new(object, property, list(entry, "allow-objects"), single(entry, "message"), scope(entry)?))
}

fn restricted_properties(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let properties = body.string_tables("properties")?.iter().map(property).collect::<Result<Vec<_>, _>>()?;
    Ok(BuiltCheck::Unit(Box::new(RestrictedPropertiesCheck::new(properties, body.required("message")?))))
}

fn component_exports(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(ComponentExportsCheck {
        allow_constant_export: body.boolean_or("allow-constant-export", false)?,
        allow_export_names: body.optional_strings("allow-export-names")?,
        mixed_message: body.required("message")?,
        local_message: body.required("local-message")?,
        unexported_message: body.required("unexported-message")?,
    })))
}

/// The checks of this family by name.
pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("node-restricted-imports".to_owned(), CheckFactory::new(restricted_imports)),
        ("node-restricted-elements".to_owned(), CheckFactory::new(restricted_elements)),
        ("node-restricted-properties".to_owned(), CheckFactory::new(restricted_properties)),
        ("node-component-exports".to_owned(), CheckFactory::new(component_exports)),
        (
            "node-react-native-platform-components".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                Ok(BuiltCheck::Unit(Box::new(SpanCheck::new(react_native::platform_components, body.required("message")?))))
            }),
        ),
    ])
}
