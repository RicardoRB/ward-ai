//! The check of magic numbers.

use super::magic_roles::{Role, Roles, Usage};
use super::number::{Decimal, Natural};
use super::precision::NUMBERS;
use crate::domain::flags::Flags;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, text};
use ward_analysis_engine::domain::rule::RuleMatch;

/// The radix of hexadecimal and of octal literals.
const HEX_RADIX: u32 = 16;
const OCTAL_RADIX: u32 = 8;

const LEGACY_OCTAL: &str = "OctalIntegerLiteral2";
const PREFIX_LENGTH: usize = 2;
const MAX_INDEX: u64 = 4_294_967_294;
const BUILT_IN: [u64; 3] = [0, 1, 2];

/// The boolean options of [`MagicNumberCheck`], with the defaults of ESLint's `no-magic-numbers`.
#[derive(Debug, Clone, Copy, Default)]
pub struct MagicNumberFlags(Flags);

impl MagicNumberFlags {
    /// A number that is a property value or an assignment target of an object is reported.
    pub const DETECT_OBJECTS: u16 = 1;
    /// A number that indexes an array is left alone.
    pub const IGNORE_ARRAY_INDEXES: u16 = 2;
    /// A default value of a parameter or pattern is left alone.
    pub const IGNORE_DEFAULT_VALUES: u16 = 4;
    /// The initial value of a class field is left alone.
    pub const IGNORE_CLASS_FIELD_INITIAL_VALUES: u16 = 8;
    /// A number declared with `let` or `var` is reported; a `const` initializer is left alone.
    pub const ENFORCE_CONST: u16 = 16;

    /// The options that are on.
    #[must_use]
    pub const fn new(flags: Flags) -> Self {
        Self(flags)
    }

    const fn has(self, flag: u16) -> bool {
        self.0.has(flag)
    }
}

/// Reports each number literal that is a magic number, like ESLint's `no-magic-numbers`. The
/// radix of `parseInt` and the numbers that are JSX expressions are never reported. Property
/// values and assignments to members are left alone unless `detect_objects` is set. The
/// initializer of a declaration is left alone; with `enforce_const` only a number declared without
/// `const` is reported, with its own message. The numbers 0, 1 and 2 are never reported, and nor
/// are the numbers inside the callbacks of a test framework (`it`, `test`, `describe`, ...), which
/// are the data of the test. A number in a type, as in `type Code = 200 | 404`, is a literal type.
/// A `const`, a `readonly` class field and an enum member name a value computed from numbers alone.
#[derive(Debug, Clone)]
pub struct MagicNumberCheck {
    ignore: Vec<Decimal>,
    flags: MagicNumberFlags,
    message: String,
    const_message: String,
}

/// The value of a number written as a decimal, as Java's `BigDecimal` reads it, or `None` when it
/// is not a number; the parser of the `ignore-numbers` option.
#[must_use]
pub fn parse_number(text: &str) -> Option<MagicNumber> {
    Decimal::parse(text).map(MagicNumber)
}

/// A number of the `ignore-numbers` option.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MagicNumber(Decimal);

impl MagicNumberCheck {
    /// The check: `message` names the number as written as `{value}`, and `const_message` is
    /// that of a number declared with `let` or `var` when `enforce_const` is set.
    #[must_use]
    pub fn new(
        ignore: Vec<MagicNumber>,
        flags: MagicNumberFlags,
        message: String,
        const_message: String,
    ) -> Self {
        Self {
            ignore: ignore.into_iter().map(|number| number.0).collect(),
            flags,
            message,
            const_message,
        }
    }

    fn literal<'t>(&self, leaf: &'t SyntaxNode, roles: &Roles<'t>, found: &mut Vec<RuleMatch>) {
        let Some(value) = value(&leaf.kind, &text(leaf)) else {
            return;
        };
        if roles.in_test_case(leaf) || roles.in_type(leaf) {
            return;
        }
        let usage = roles.usage(leaf);
        if usage.role != Role::Declarator && roles.named_constant(leaf) {
            return;
        }
        let signed = if usage.negative {
            value.negate()
        } else {
            value
        };
        let span = if usage.negative {
            usage.node.span
        } else {
            leaf.span
        };
        if let Some(reported) = self.problem(&usage, &signed) {
            found.push(RuleMatch::at(span, reported));
        }
    }

    /// The message of the usage when it is reported, `None` when it is allowed.
    fn problem(&self, usage: &Usage<'_>, value: &Decimal) -> Option<String> {
        if self.ignored(value) || matches!(usage.role, Role::Radix | Role::Jsx) {
            return None;
        }
        if self.skipped_role(usage.role, value) {
            return None;
        }
        if usage.role == Role::Declarator {
            return (self.flags.has(MagicNumberFlags::ENFORCE_CONST) && !usage.constant)
                .then(|| self.const_message.clone());
        }
        let object_form = matches!(usage.role, Role::Property | Role::AssignedMember);
        (self.flags.has(MagicNumberFlags::DETECT_OBJECTS) || !object_form)
            .then(|| self.message.replace("{value}", &text(usage.node)))
    }

    fn skipped_role(&self, role: Role, value: &Decimal) -> bool {
        self.flags.has(MagicNumberFlags::IGNORE_DEFAULT_VALUES) && role == Role::Default
            || self.flags.has(MagicNumberFlags::IGNORE_CLASS_FIELD_INITIAL_VALUES) && role == Role::ClassField
            || self.flags.has(MagicNumberFlags::IGNORE_ARRAY_INDEXES)
            && role == Role::MemberIndex
            && value.is_index_up_to(MAX_INDEX)
    }

    fn ignored(&self, value: &Decimal) -> bool {
        let magnitude = value.abs();
        BUILT_IN
            .iter()
            .any(|number| Decimal::of_integer(*number) == magnitude)
            || self.ignore.contains(value)
    }
}

fn literals<'t>(node: &'t SyntaxNode, out: &mut Vec<&'t SyntaxNode>) {
    if NUMBERS.contains(&node.kind.as_str()) {
        out.push(node);
        return;
    }
    for child in &node.children {
        literals(child, out);
    }
}

/// The value of a literal as written, or `None` when it is not a number this rule reads.
fn value(kind: &str, written: &str) -> Option<Decimal> {
    let digits = written.replace('_', "");
    let mut chars = digits.chars();
    if digits.len() > PREFIX_LENGTH && chars.next() == Some('0') {
        let radix = match chars.next().map(|c| c.to_ascii_lowercase()) {
            Some('x') => Some(HEX_RADIX),
            Some('o') => Some(OCTAL_RADIX),
            Some('b') => Some(2),
            _ => None,
        };
        if let Some(radix) = radix {
            return integer(&digits[PREFIX_LENGTH..], radix);
        }
    }
    if kind == LEGACY_OCTAL {
        return integer(&digits, OCTAL_RADIX);
    }
    Decimal::parse(&digits)
}

fn integer(digits: &str, radix: u32) -> Option<Decimal> {
    Natural::parse(digits, radix).map(|natural| Decimal::of_natural(&natural))
}

impl RuleCheck for MagicNumberCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let roles = Roles::new(root);
        let mut leaves = Vec::new();
        literals(root, &mut leaves);
        let mut found = Vec::new();
        for leaf in leaves {
            self.literal(leaf, &roles, &mut found);
        }
        found
    }
}
