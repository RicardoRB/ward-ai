//! Java types as the source writes them, and their API form.

use std::collections::HashMap;
use ward_analysis_api::domain::api::{ApiTypeParameter, ApiTypeRef};

const OBJECT: &str = "java.lang.Object";

/// A written type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum JType {
    Primitive(String),
    Class {
        name: String,
        arguments: Vec<JType>,
    },
    Array(Box<JType>),
    Variable(String),
    Wildcard {
        bound: Option<Box<JType>>,
        upper: bool,
    },
}

impl JType {
    pub(super) fn class(name: &str) -> Self {
        Self::Class {
            name: name.to_owned(),
            arguments: Vec::new(),
        }
    }

    pub(super) fn array_of(component: Self, dimensions: usize) -> Self {
        (0..dimensions).fold(component, |type_, _| Self::Array(Box::new(type_)))
    }
}

/// A declared type parameter.
#[derive(Debug, Clone)]
pub(super) struct TypeParameter {
    pub name: String,
    pub bounds: Vec<JType>,
}

/// The source form of a binary name.
pub(super) fn source(binary: &str) -> String {
    binary.replace('$', ".")
}

/// Turns types into API references. A type variable is keyed by its position, so renaming it does
/// not change the key.
#[derive(Debug, Clone, Default)]
pub(super) struct TypeRefs {
    keys: HashMap<String, String>,
    erasures: HashMap<String, String>,
}

impl TypeRefs {
    /// Declares `parameters` as the variables of `scope`, a prefix such as `C`.
    pub(super) fn with(&self, scope: &str, parameters: &[TypeParameter]) -> Self {
        let mut next = self.clone();
        for (index, parameter) in parameters.iter().enumerate() {
            next.keys
                .insert(parameter.name.clone(), format!("#{scope}{index}"));
            next.erasures
                .insert(parameter.name.clone(), OBJECT.to_owned());
        }
        for parameter in parameters {
            if let Some(first) = parameter.bounds.first() {
                let erasure = next.of(first).erasure;
                next.erasures.insert(parameter.name.clone(), erasure);
            }
        }
        next
    }

    pub(super) fn parameters_of(&self, parameters: &[TypeParameter]) -> Vec<ApiTypeParameter> {
        parameters
            .iter()
            .map(|parameter| ApiTypeParameter {
                name: parameter.name.clone(),
                bounds: parameter.bounds.iter().map(|b| self.of(b)).collect(),
                variance: String::new(),
            })
            .collect()
    }

    pub(super) fn of(&self, type_: &JType) -> ApiTypeRef {
        ApiTypeRef {
            text: self.render(type_, Form::Text),
            key: self.render(type_, Form::Key),
            erasure: self.render(type_, Form::Erasure),
            nullable: false,
        }
    }

    fn render(&self, type_: &JType, form: Form) -> String {
        match type_ {
            JType::Primitive(name) => name.clone(),
            JType::Class { name, arguments } => {
                let args = if form == Form::Erasure {
                    String::new()
                } else {
                    self.arguments(arguments, form)
                };
                format!("{}{args}", source(name))
            }
            JType::Array(component) => format!("{}[]", self.render(component, form)),
            JType::Variable(name) => self.variable(name, form),
            JType::Wildcard { bound, upper } => self.wildcard(bound.as_deref(), *upper, form),
        }
    }

    fn variable(&self, name: &str, form: Form) -> String {
        match form {
            Form::Text => name.to_owned(),
            Form::Key => self.keys.get(name).map_or(name, String::as_str).to_owned(),
            Form::Erasure => self
                .erasures
                .get(name)
                .map_or(OBJECT, String::as_str)
                .to_owned(),
        }
    }

    fn wildcard(&self, bound: Option<&JType>, upper: bool, form: Form) -> String {
        if form == Form::Erasure {
            return OBJECT.to_owned();
        }
        match bound {
            None => "?".to_owned(),
            Some(bound) => {
                let word = if upper { "? extends " } else { "? super " };
                format!("{word}{}", self.render(bound, form))
            }
        }
    }

    fn arguments(&self, arguments: &[JType], form: Form) -> String {
        if arguments.is_empty() {
            return String::new();
        }
        let texts: Vec<String> = arguments.iter().map(|a| self.render(a, form)).collect();
        format!("<{}>", texts.join(", "))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    Text,
    Key,
    Erasure,
}
