//! The declarations and types the native TypeScript facts read, as 0.12.x `TsType`, `Sig`,
//! `Param`, `Member`, `Decl` and `FileDecls` hold them.

use super::program::NameRef;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The type names that are primitives.
pub const PRIMITIVES: [&str; 8] = ["number", "string", "boolean", "bigint", "symbol", "void", "null", "undefined"];

/// A TypeScript type as far as the facts read it.
#[derive(Clone, Debug, PartialEq)]
pub enum TsType {
    /// A named type with its arguments, and where its name resolves when it is known.
    Named(String, Vec<TsType>, Option<Arc<NameRef>>),
    /// `A | B`.
    Union(Vec<TsType>),
    /// `A & B`.
    Inter(Vec<TsType>),
    /// `T[]`.
    Arr(Box<TsType>),
    /// `[A, B]`.
    Tuple(Vec<TsType>),
    /// A function type.
    Fn(Box<Sig>),
    /// An object type literal.
    Obj(Vec<Member>),
    /// `typeof name`, and where the name resolves.
    Typeof(String, Option<Arc<NameRef>>),
    /// A type the facts do not know.
    Unknown,
}

impl TsType {
    /// A named type without arguments.
    pub fn named(name: impl Into<String>) -> Self {
        Self::Named(name.into(), Vec::new(), None)
    }

    /// A named type with `args`.
    pub fn named_with(name: impl Into<String>, args: Vec<TsType>) -> Self {
        Self::Named(name.into(), args, None)
    }

    /// `element[]`.
    pub fn array_of(element: TsType) -> Self {
        Self::Arr(Box::new(element))
    }

    /// Whether every part of the type is known.
    pub fn is_known(&self) -> bool {
        match self {
            Self::Unknown => false,
            Self::Named(_, args, _) => args.iter().all(Self::is_known),
            Self::Union(parts) | Self::Inter(parts) | Self::Tuple(parts) => parts.iter().all(Self::is_known),
            Self::Arr(element) => element.is_known(),
            Self::Fn(sig) => sig.returns.is_known(),
            Self::Obj(members) => members.iter().all(|member| member.ty.is_known()),
            Self::Typeof(_, reference) => reference.is_some(),
        }
    }

    /// Whether the type is one of [`PRIMITIVES`] without arguments.
    pub fn is_primitive(&self) -> bool {
        matches!(self, Self::Named(name, args, _) if args.is_empty() && PRIMITIVES.contains(&name.as_str()))
    }

    /// The type as TypeScript writes it.
    pub fn print(&self) -> String {
        match self {
            Self::Unknown => "unknown".to_owned(),
            Self::Named(name, args, _) => {
                if args.is_empty() {
                    name.clone()
                } else {
                    format!("{name}<{}>", join(args, ", "))
                }
            }
            Self::Union(parts) => join(parts, " | "),
            Self::Inter(parts) => join(parts, " & "),
            Self::Arr(element) => format!("{}[]", wrap(element)),
            Self::Tuple(elements) => format!("[{}]", join(elements, ", ")),
            Self::Fn(sig) => print_sig(sig, " => "),
            Self::Obj(members) => print_object(members),
            Self::Typeof(name, _) => format!("typeof {name}"),
        }
    }

    /// The name of a named type.
    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Named(name, _, _) => Some(name),
            _ => None,
        }
    }
}

fn join(types: &[TsType], separator: &str) -> String {
    types
        .iter()
        .map(|ty| if matches!(ty, TsType::Fn(_)) && separator.trim() != "," { format!("({})", ty.print()) } else { ty.print() })
        .collect::<Vec<_>>()
        .join(separator)
}

/// Whether an array of `element` prints it in parentheses.
pub fn needs_parentheses(element: &TsType) -> bool {
    matches!(element, TsType::Union(_) | TsType::Inter(_) | TsType::Fn(_))
}

fn wrap(element: &TsType) -> String {
    if needs_parentheses(element) { format!("({})", element.print()) } else { element.print() }
}

/// A signature as TypeScript writes it, with `arrow` before its return type.
pub fn print_sig(sig: &Sig, arrow: &str) -> String {
    let generics = if sig.type_params.is_empty() { String::new() } else { format!("<{}>", sig.type_params.join(", ")) };
    let params: Vec<String> = sig.params.iter().map(print_param).collect();
    format!("{generics}({}){arrow}{}", params.join(", "), sig.returns.print())
}

fn print_param(param: &Param) -> String {
    format!("{}{}{}: {}", if param.rest { "..." } else { "" }, param.name, if param.optional { "?" } else { "" }, param.ty.print())
}

fn print_object(members: &[Member]) -> String {
    if members.is_empty() {
        return "{}".to_owned();
    }
    let printed: Vec<String> = members.iter().map(|member| format!("{};", print_member(member))).collect();
    format!("{{ {} }}", printed.join(" "))
}

fn print_member(member: &Member) -> String {
    if member.is_method() {
        return format!("{}{}", member.name, print_sig(&member.sigs[0], ": "));
    }
    let optional = if member.has(Member::OPTIONAL) { "?" } else { "" };
    let readonly = if member.has(Member::READONLY) { "readonly " } else { "" };
    format!("{readonly}{}{optional}: {}", member.name, member.ty.print())
}

/// A call signature.
#[derive(Clone, Debug, PartialEq)]
pub struct Sig {
    pub type_params: Vec<String>,
    pub params: Vec<Param>,
    pub returns: TsType,
    /// What the signature tells of an argument when it returns `true`, as `value is Stream` does.
    pub guard: Option<Box<Guard>>,
}

/// `param is ty`, the return type of a type predicate.
#[derive(Clone, Debug, PartialEq)]
pub struct Guard {
    pub param: String,
    pub ty: TsType,
}

impl Sig {
    /// Whether the last parameter is a rest parameter.
    pub fn is_varargs(&self) -> bool {
        self.params.last().is_some_and(|param| param.rest)
    }

    /// Whether a call with `count` arguments fits.
    pub fn accepts(&self, count: usize) -> bool {
        let required = self.params.iter().filter(|param| !param.optional && !param.rest).count();
        count >= required && (self.is_varargs() || count <= self.params.len())
    }
}

/// A parameter of a signature.
#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    pub name: String,
    pub ty: TsType,
    pub optional: bool,
    pub rest: bool,
}

/// A member of a class, interface, enum or object type.
#[derive(Clone, Debug, PartialEq)]
pub struct Member {
    pub name: String,
    pub ty: TsType,
    pub sigs: Vec<Sig>,
    pub flags: u32,
    pub decorators: Vec<String>,
}

impl Member {
    pub const OPTIONAL: u32 = 1;
    pub const STATIC: u32 = 2;
    pub const ABSTRACT: u32 = 4;
    pub const READONLY: u32 = 8;
    pub const HIDDEN: u32 = 16;
    /// A method written with `this: void`, which reads no receiver.
    pub const THIS_VOID: u32 = 32;

    pub fn new(name: impl Into<String>, ty: TsType, sigs: Vec<Sig>, flags: u32, decorators: Vec<String>) -> Self {
        Self { name: name.into(), ty, sigs, flags, decorators }
    }

    pub const fn has(&self, flag: u32) -> bool {
        self.flags & flag != 0
    }

    pub fn is_method(&self) -> bool {
        !self.sigs.is_empty()
    }
}

/// The kind of a declaration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeclKind {
    Interface,
    Class,
    Enum,
    Alias,
    Function,
    Variable,
    Namespace,
}

/// What a class, interface, alias or function declares besides its members.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Header {
    pub type_params: Vec<String>,
    pub extends_types: Vec<TsType>,
    pub implements_types: Vec<TsType>,
    pub calls: Vec<Sig>,
    pub constructs: Vec<Sig>,
    pub decorators: Vec<String>,
}

/// A declaration of a file, a namespace or a module.
#[derive(Clone, Debug, PartialEq)]
pub struct Decl {
    pub kind: DeclKind,
    pub name: String,
    pub header: Header,
    pub members: Vec<Member>,
    pub ty: TsType,
    pub body: Vec<Arc<Decl>>,
    pub flags: u32,
}

impl Decl {
    pub const EXPORTED: u32 = 1;
    pub const ABSTRACT: u32 = 2;
    pub const DEFAULT: u32 = 4;
    pub const CONST: u32 = 8;
    pub const MODULE: u32 = 16;
    /// A function declaration that has a body, which is not one of its overloads.
    pub const IMPLEMENTATION: u32 = 32;
    /// An alias of a type that the parser does not read and that is certainly neither `any` nor
    /// `unknown`.
    pub const NOT_ANY: u32 = 64;

    pub const fn has(&self, flag: u32) -> bool {
        self.flags & flag != 0
    }

    pub fn is_type(&self) -> bool {
        !matches!(self.kind, DeclKind::Function | DeclKind::Variable)
    }

    pub fn is_value(&self) -> bool {
        !matches!(self.kind, DeclKind::Interface | DeclKind::Alias)
    }

    /// A namespace named `name` holding `body`.
    pub fn namespace(name: impl Into<String>, body: Vec<Arc<Decl>>, flags: u32) -> Self {
        Self { kind: DeclKind::Namespace, name: name.into(), header: Header::default(), members: Vec::new(), ty: TsType::Unknown, body, flags }
    }
}

/// An imported name: the module and the member it names.
#[derive(Clone, Debug, PartialEq)]
pub struct Import {
    pub specifier: String,
    pub member: String,
}

/// An export clause: the name exported, the local or imported name, and the module, empty for a
/// local one.
#[derive(Clone, Debug, PartialEq)]
pub struct Export {
    pub exported: String,
    pub local: String,
    pub specifier: String,
}

/// What a file declares.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FileDecls {
    pub is_module: bool,
    pub imports: BTreeMap<String, Import>,
    pub decls: Vec<Arc<Decl>>,
    pub exports: Vec<Export>,
    pub modules: BTreeMap<String, Vec<Arc<Decl>>>,
    pub references: Vec<String>,
}
