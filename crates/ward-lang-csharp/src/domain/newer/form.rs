//! The table of the newer forms that rules propose: for each, the first C# version that has the
//! syntax and the first version of each runtime family that has the API.

use super::target::{Target, padded};

/// The first runtime of each family that has an API; none for a family that never has it.
#[derive(Debug, Clone, Copy)]
struct Runtime {
    /// The digits of the .NET Framework moniker.
    framework: Option<u32>,
    standard: Option<(u32, u32)>,
    core_app: Option<(u32, u32)>,
    net: u32,
}

impl Runtime {
    fn has(self, target: Target) -> bool {
        match target {
            Target::Framework(digits) => self.framework.is_some_and(|since| padded(digits) >= padded(since)),
            Target::Standard(major, minor) => self.standard.is_some_and(|since| (major, minor) >= since),
            Target::CoreApp(major, minor) => self.core_app.is_some_and(|since| (major, minor) >= since),
            Target::Net(major) => major >= self.net,
        }
    }
}

const FIRST_NET: u32 = 5;
/// The first C# version with `u8` literals.
const UTF8_LITERAL_LANGUAGE: u32 = 11;
/// The first C# version with the `^` index.
const INDEX_LANGUAGE: u32 = 8;
/// The first C# version with file-scoped namespaces.
const FILE_SCOPED_LANGUAGE: u32 = 10;

/// `System.ReadOnlySpan<byte>`, the type of a `u8` literal.
const SPAN: Runtime = Runtime { framework: None, standard: Some((2, 1)), core_app: Some((2, 1)), net: FIRST_NET };
/// `System.Index`.
const INDEX: Runtime = Runtime { framework: None, standard: Some((2, 1)), core_app: Some((3, 0)), net: FIRST_NET };
/// `Array.Empty<T>()`.
const ARRAY_EMPTY: Runtime = Runtime { framework: Some(46), standard: Some((1, 3)), core_app: Some((1, 0)), net: FIRST_NET };
/// `ArgumentOutOfRangeException.ThrowIfNegative` and the other throw helpers.
const RANGE_GUARDS: Runtime = Runtime { framework: None, standard: None, core_app: None, net: 8 };
/// `Enum.Parse<TEnum>`.
const ENUM_PARSE: Runtime = Runtime { framework: None, standard: Some((2, 1)), core_app: Some((2, 0)), net: FIRST_NET };
/// `Enum.GetValues<TEnum>`, `GetNames`, `GetName` and `IsDefined`.
const ENUM_QUERIES: Runtime = Runtime { framework: None, standard: None, core_app: None, net: FIRST_NET };

/// A newer form that a rule proposes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Utf8Literal,
    FileScopedNamespace,
    IndexFromEnd,
    ArrayEmpty,
    RangeGuard,
    EnumGeneric,
}

impl Form {
    /// The form a rule body names.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "utf8-literal" => Self::Utf8Literal,
            "file-scoped-namespace" => Self::FileScopedNamespace,
            "index-from-end" => Self::IndexFromEnd,
            "array-empty" => Self::ArrayEmpty,
            "range-guard" => Self::RangeGuard,
            "enum-generic" => Self::EnumGeneric,
            _ => return None,
        })
    }

    /// The first major version of C# with the syntax; none for a form that every version writes.
    pub(super) const fn language(self) -> Option<u32> {
        match self {
            Self::Utf8Literal => Some(UTF8_LITERAL_LANGUAGE),
            Self::FileScopedNamespace => Some(FILE_SCOPED_LANGUAGE),
            Self::IndexFromEnd => Some(INDEX_LANGUAGE),
            Self::ArrayEmpty | Self::RangeGuard | Self::EnumGeneric => None,
        }
    }

    /// Whether the form can be written for the code `reported`, where `declared` says whether a
    /// variable is written with a type: there is no empty array of pointers
    /// to ask for, and the generic `GetName` and `IsDefined` take a value of the enum, which is
    /// known only where the code names a member of it, casts to it or passes a variable of its type.
    pub(super) fn fits(self, reported: &str, declared: &dyn Fn(&str, &str) -> bool) -> bool {
        match self {
            Self::ArrayEmpty => !reported.contains('*'),
            Self::EnumGeneric if matches!(method_of(reported), "GetName" | "IsDefined") => passes_the_enum(reported, declared),
            _ => true,
        }
    }

    /// Whether `target` has the API of the form where `reported` is the code the rule reports.
    pub(super) fn in_runtime(self, target: Target, reported: &str) -> bool {
        let runtime = match self {
            Self::FileScopedNamespace => return true,
            Self::Utf8Literal => SPAN,
            Self::IndexFromEnd => INDEX,
            Self::ArrayEmpty => ARRAY_EMPTY,
            Self::RangeGuard => RANGE_GUARDS,
            Self::EnumGeneric if method_of(reported) == "Parse" => ENUM_PARSE,
            Self::EnumGeneric => ENUM_QUERIES,
        };
        runtime.has(target)
    }
}

/// The method that `reported`, such as `Enum.Parse(..)`, calls.
fn method_of(reported: &str) -> &str {
    let after = reported.split_once('.').map_or("", |(_, rest)| rest.trim_start());
    after.split(|c: char| !c.is_alphanumeric()).next().unwrap_or_default()
}

/// Whether the argument after `typeof(E)` of `reported` is `E.Member`, `(E)value` or a variable
/// declared as `E`.
fn passes_the_enum(reported: &str, declared: &dyn Fn(&str, &str) -> bool) -> bool {
    let Some((name, rest)) = reported.split_once("typeof").and_then(|(_, rest)| rest.split_once('(')).and_then(|(_, rest)| rest.split_once(')')) else { return false };
    let name = name.trim();
    let Some(value) = rest.trim_start().strip_prefix(',').and_then(|value| value.trim().strip_suffix(')')) else { return false };
    let value = value.trim();
    let member = value.strip_prefix(name).and_then(|member| member.strip_prefix('.'));
    let cast = value.strip_prefix('(').and_then(|cast| cast.strip_prefix(name)).and_then(|cast| cast.strip_prefix(')'));
    member.is_some_and(is_name) || cast.is_some_and(|operand| is_name(operand.trim())) || is_name(value) && declared(value, name)
}

fn is_name(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_alphanumeric() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn has(form: Form, moniker: &str, reported: &str) -> bool {
        form.in_runtime(Target::of(moniker).expect("moniker"), reported)
    }

    #[test]
    fn a_form_is_not_proposed_where_the_newer_call_does_not_take_the_code() {
        let fits = |reported: &str| Form::EnumGeneric.fits(reported, &|variable, written| variable == "mode" && written == "Mode");
        assert!(fits("Enum.IsDefined(typeof(Mode), mode)"));
        assert!(fits("Enum.IsDefined(typeof(Mode), Mode.A)") && fits("Enum.GetName(typeof(Mode), (Mode)value)"));
        assert!(fits("Enum.Parse(typeof(Mode), text, true)") && fits("Enum.GetValues(typeof(Mode))"));
        for argument in ["1", "\"A\"", "value", "Mode.A + 1", "Other.A", "(int)value"] {
            assert!(!fits(&format!("Enum.IsDefined(typeof(Mode), {argument})")), "{argument}");
        }
        let unknown = |_: &str, _: &str| false;
        assert!(!Form::ArrayEmpty.fits("new int*[0]", &unknown) && Form::ArrayEmpty.fits("new int[0]", &unknown));
    }

    #[test]
    fn each_form_starts_at_its_first_runtime() {
        let parse = "Enum.Parse(typeof(Mode), text)";
        let table = [
            (Form::Utf8Literal, "", ["netstandard2.1", "netcoreapp2.1", "net5.0"].as_slice(), ["netstandard2.0", "netcoreapp2.0", "net48"].as_slice()),
            (Form::FileScopedNamespace, "", ["net20", "netstandard1.0", "net8.0"].as_slice(), [].as_slice()),
            (Form::IndexFromEnd, "", ["netstandard2.1", "netcoreapp3.0", "net5.0"].as_slice(), ["netstandard2.0", "netcoreapp2.2", "net48"].as_slice()),
            (Form::ArrayEmpty, "", ["net46", "net48", "netstandard1.3", "netcoreapp1.0"].as_slice(), ["net452", "net45", "net40", "netstandard1.2"].as_slice()),
            (Form::RangeGuard, "", ["net8.0", "net9.0"].as_slice(), ["net7.0", "netstandard2.1", "net48"].as_slice()),
            (Form::EnumGeneric, parse, ["netcoreapp2.0", "netstandard2.1", "net5.0"].as_slice(), ["netstandard2.0", "netcoreapp1.1", "net48"].as_slice()),
            (Form::EnumGeneric, "Enum.GetValues(typeof(Mode))", ["net5.0"].as_slice(), ["netstandard2.1", "netcoreapp3.1", "net48"].as_slice()),
        ];
        for (form, reported, with, without) in table {
            assert!(with.iter().all(|moniker| has(form, moniker, reported)), "{form:?} {reported}");
            assert!(!without.iter().any(|moniker| has(form, moniker, reported)), "{form:?} {reported}");
        }
    }
}
