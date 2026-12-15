//! Members of an API type: fields, methods and constructors.

use super::types::{ApiLocation, ApiTypeParameter, ApiTypeRef, ApiVisibility};

/// What a member is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiMemberKind {
    /// A method.
    Method,
    /// A constructor.
    Constructor,
    /// A field.
    Field,
}

/// A modifier of a member.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiModifier {
    /// Static.
    Static = 1,
    /// Final.
    Final = 2,
    /// Abstract.
    Abstract = 4,
    /// A default method of an interface.
    Default = 8,
    /// The last parameter is variadic.
    Varargs = 16,
}

/// The set of modifiers of a member.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ApiModifiers(u8);

impl ApiModifiers {
    /// The set with `modifier` added when `on` holds.
    #[must_use]
    pub const fn with(self, modifier: ApiModifier, on: bool) -> Self {
        if on { Self(self.0 | modifier as u8) } else { self }
    }

    /// Whether `modifier` is in the set.
    #[must_use]
    pub const fn has(self, modifier: ApiModifier) -> bool {
        self.0 & modifier as u8 != 0
    }
}

/// A parameter of a method or constructor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiParameter {
    /// The type.
    pub type_ref: ApiTypeRef,
    /// Whether the parameter has a default value.
    pub has_default: bool,
}

/// A member of an API type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiMember {
    /// What the member is.
    pub kind: ApiMemberKind,
    /// The name; [`ApiMember::CONSTRUCTOR`] for a constructor.
    pub name: String,
    /// The visibility.
    pub visibility: ApiVisibility,
    /// The modifiers the member has.
    pub modifiers: ApiModifiers,
    /// The type parameters of a method.
    pub type_parameters: Vec<ApiTypeParameter>,
    /// The parameters.
    pub parameters: Vec<ApiParameter>,
    /// The type of a field, or the return type of a method.
    pub type_ref: ApiTypeRef,
    /// Where the declaration starts.
    pub location: ApiLocation,
}

impl ApiMember {
    /// The name of a constructor.
    pub const CONSTRUCTOR: &'static str = "<init>";

    /// The identity of the member in its type: a field by name, a callable by name and the
    /// erasures of its parameters.
    #[must_use]
    pub fn id(&self) -> String {
        if self.kind == ApiMemberKind::Field {
            return self.name.clone();
        }
        let erasures: Vec<&str> = self
            .parameters
            .iter()
            .map(|parameter| parameter.type_ref.erasure.as_str())
            .collect();
        format!("{}({})", self.name, erasures.join(","))
    }

    /// The signature as a message shows it.
    #[must_use]
    pub fn signature(&self) -> String {
        let mut text = self.visibility.name().to_owned();
        for modifier in self.modifiers() {
            text.push(' ');
            text.push_str(modifier);
        }
        if self.kind == ApiMemberKind::Field {
            return format!("{text} {} {}", self.type_ref.text, self.name);
        }
        if !self.type_parameters.is_empty() {
            text.push(' ');
            text.push_str(&self.type_parameter_list());
        }
        if self.kind != ApiMemberKind::Constructor {
            text.push(' ');
            text.push_str(&self.type_ref.text);
        }
        format!("{text} {}({})", self.name, self.arguments())
    }

    fn type_parameter_list(&self) -> String {
        let texts: Vec<String> = self
            .type_parameters
            .iter()
            .map(|parameter| {
                let bounds: Vec<&str> = parameter.bounds.iter().map(|b| b.text.as_str()).collect();
                if bounds.is_empty() {
                    parameter.name.clone()
                } else {
                    format!("{} extends {}", parameter.name, bounds.join(" & "))
                }
            })
            .collect();
        format!("<{}>", texts.join(", "))
    }

    fn modifiers(&self) -> Vec<&'static str> {
        [
            (ApiModifier::Static, "static"),
            (ApiModifier::Final, "final"),
            (ApiModifier::Abstract, "abstract"),
            (ApiModifier::Default, "default"),
        ]
        .into_iter()
        .filter_map(|(modifier, word)| self.modifiers.has(modifier).then_some(word))
        .collect()
    }

    fn arguments(&self) -> String {
        let mut texts: Vec<String> = self
            .parameters
            .iter()
            .map(|parameter| {
                let default = if parameter.has_default { " = ..." } else { "" };
                format!("{}{default}", parameter.type_ref.text)
            })
            .collect();
        if self.modifiers.has(ApiModifier::Varargs)
            && let Some(last) = texts.last_mut()
            && let Some(base) = last.strip_suffix("[]")
        {
            *last = format!("{base}...");
        }
        texts.join(", ")
    }
}
