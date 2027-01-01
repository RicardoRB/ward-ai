//! The engine's view of a type, a member and a constant, as 0.12.x `TypeRefs`, `ShapeFacts`,
//! `MemberFacts` and `ConstantFacts` give it.

use super::instantiate::{Subst, apply};
use super::members::substitution;
use super::model::{Decl, DeclKind, Member, Sig, TsType, needs_parentheses};
use super::program::{Located, Lookup, Sym};
use ward_analysis_api::domain::types::{CallTarget, ConstantValue, FieldRef, TypeKind, TypeMembers, TypeRef, TypeShape};

/// The radix of hexadecimal digits.
const HEX_RADIX: u32 = 16;

const MAX_DEPTH: usize = 8;

/// The reference of a known type: an array prints its element and counts its depth.
pub fn type_ref(ty: &TsType) -> Option<TypeRef> {
    let settled = settle(ty, 0)?;
    let ty = &settled;
    if !ty.is_known() {
        return None;
    }
    let mut current = ty;
    let mut depth = 0;
    while let TsType::Arr(element) = current {
        if needs_parentheses(element) {
            break;
        }
        depth += 1;
        current = element;
    }
    Some(TypeRef { name: current.print(), arguments: Vec::new(), array_depth: depth, primitive: current.is_primitive() })
}

/// The type names that need no declaration.
const BUILT_IN_NAMES: [&str; 6] = ["any", "unknown", "never", "object", "true", "false"];

/// `ty` with each type alias replaced by the type it names, so that `type Family = 4 | 6` reads as
/// `4 | 6`; `None` when a name of it resolves to no declaration (an unresolved import, a package
/// without its types), which is a type the facts do not know, not a type called by that name.
fn settle(ty: &TsType, depth: usize) -> Option<TsType> {
    match ty {
        TsType::Named(name, args, Some(reference)) if !BUILT_IN_NAMES.contains(&name.as_str()) => {
            let Some(sym) = reference.sym() else {
                return reference.is_declared().then(|| ty.clone());
            };
            let mut generic = false;
            let named = sym.of(DeclKind::Alias).first().filter(|alias| depth < MAX_DEPTH && args.len() >= alias.decl.header.type_params.len()).and_then(|alias| {
                let params = &alias.decl.header.type_params;
                let named = apply(&alias.decl.ty, &substitution(params, args), Some(&alias.scope));
                // a generic alias of a union or an intersection, such as `L | (B & {})`, is what it
                // names; one of any other type, such as a mapped type, stays the name it is
                generic = !args.is_empty() || !params.is_empty();
                (!generic || matches!(named, TsType::Union(_) | TsType::Inter(_))).then_some(named)
            });
            let kept = || settled_all(args, depth).map(|args| TsType::Named(name.clone(), args, Some(reference.clone())));
            match named {
                // a generic alias with a part that is not read keeps its name
                Some(named) if generic => settle(&named, depth + 1).or_else(kept),
                Some(named) => settle(&named, depth + 1),
                None => kept(),
            }
        }
        TsType::Named(name, args, reference) => settled_all(args, depth).map(|args| TsType::Named(name.clone(), args, reference.clone())),
        TsType::Union(parts) => settled_all(parts, depth).map(TsType::Union),
        TsType::Inter(parts) => settled_all(parts, depth).map(TsType::Inter),
        TsType::Tuple(parts) => settled_all(parts, depth).map(TsType::Tuple),
        TsType::Arr(element) => settle(element, depth).map(|element| TsType::Arr(Box::new(element))),
        TsType::Fn(_) | TsType::Obj(_) | TsType::Typeof(..) | TsType::Unknown => Some(ty.clone()),
    }
}

fn settled_all(types: &[TsType], depth: usize) -> Option<Vec<TsType>> {
    types.iter().map(|ty| settle(ty, depth)).collect()
}

/// The call target of `name` on `owner` with `sig`; its parameters are left out when one is not
/// known.
pub fn target(owner: &str, name: &str, sig: &Sig, is_static: bool) -> CallTarget {
    let parameters: Option<Vec<TypeRef>> = sig.params.iter().map(|param| type_ref(&param.ty)).collect();
    CallTarget {
        declaring_type: TypeRef::of(owner).ok(),
        name: name.to_owned(),
        parameters: parameters.unwrap_or_default(),
        return_type: type_ref(&sig.returns),
        is_static,
        is_varargs: sig.is_varargs(),
        type_parameters: sig.type_params.clone(),
        ..CallTarget::default()
    }
}

/// The declarations of a named type.
pub fn sym_of_type(ty: &TsType) -> Option<Sym> {
    match ty {
        TsType::Named(_, _, Some(reference)) => reference.sym(),
        _ => None,
    }
}

/// The shape of the first class, interface or enum of `sym`.
pub fn shape_of(sym: &Sym) -> Option<TypeShape> {
    sym.types().into_iter().find_map(|located| {
        let kind = match located.decl.kind {
            DeclKind::Class => TypeKind::Class,
            DeclKind::Interface => TypeKind::Interface,
            DeclKind::Enum => TypeKind::Enum,
            _ => return None,
        };
        let is_abstract = located.decl.has(Decl::ABSTRACT) || kind == TypeKind::Interface;
        Some(TypeShape { kind, is_abstract, is_final: false, is_sealed: false, supertypes: supertypes(&located.decl, &located.scope) })
    })
}

fn supertypes(decl: &Decl, scope: &Lookup) -> Vec<TypeRef> {
    bases(decl, scope).iter().filter(|base| sym_of_type(base).is_some()).filter_map(type_ref).collect()
}

/// The extended and implemented types of `decl`, bound to `scope`.
pub fn bases(decl: &Decl, scope: &Lookup) -> Vec<TsType> {
    decl.header.extends_types.iter().chain(&decl.header.implements_types).map(|base| apply(base, &Subst::new(), Some(scope))).collect()
}

/// The constant value of a literal type.
pub fn constant(ty: &TsType) -> Option<ConstantValue> {
    let TsType::Named(name, args, _) = ty else {
        return None;
    };
    if !args.is_empty() {
        return None;
    }
    if let Some(inner) = name.strip_prefix('"') {
        let mut chars = inner.chars();
        chars.next_back()?;
        return Some(ConstantValue::Text(chars.as_str().to_owned()));
    }
    match name.as_str() {
        "true" => Some(ConstantValue::Bool(true)),
        "false" => Some(ConstantValue::Bool(false)),
        _ => number(&name.replace('_', "")),
    }
}

fn number(cleaned: &str) -> Option<ConstantValue> {
    let (negative, digits) = cleaned.strip_prefix('-').map_or((false, cleaned), |rest| (true, rest));
    if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
        return cleaned.parse::<i64>().ok().map(ConstantValue::Long);
    }
    if let Some(hex) = digits.strip_prefix("0x").or_else(|| digits.strip_prefix("0X")) {
        if hex.is_empty() || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let magnitude = i64::from_str_radix(hex, HEX_RADIX).ok()?;
        return Some(ConstantValue::Long(if negative { -magnitude } else { magnitude }));
    }
    is_decimal(digits).then(|| cleaned.parse::<f64>().ok().map(ConstantValue::Double)).flatten()
}

/// `\d+\.?\d*|\.\d+` with an optional exponent.
fn is_decimal(text: &str) -> bool {
    let (mantissa, exponent) = match text.find(['e', 'E']) {
        Some(at) => (&text[..at], Some(&text[at + 1..])),
        None => (text, None),
    };
    let exponent_ok = exponent.is_none_or(|exponent| {
        let digits = exponent.strip_prefix(['+', '-']).unwrap_or(exponent);
        !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
    });
    let mantissa_ok = match mantissa.split_once('.') {
        Some((whole, fraction)) => (!whole.is_empty() || !fraction.is_empty()) && whole.bytes().all(|b| b.is_ascii_digit()) && fraction.bytes().all(|b| b.is_ascii_digit()),
        None => !mantissa.is_empty() && mantissa.bytes().all(|b| b.is_ascii_digit()),
    };
    exponent_ok && mantissa_ok
}

struct Own {
    methods: Vec<CallTarget>,
    fields: Vec<FieldRef>,
}

/// The members of an object type that is written in place, which has no bases.
pub fn object_members(ty: &TsType) -> Option<TypeMembers> {
    declared(ty).and_then(|own| with_inherited(own, Vec::new()))
}

/// The members of the type that `located` declares, whatever its type arguments: its own, and those
/// its bases add; none when a base is not known.
pub fn declared_members(located: &Located) -> Option<TypeMembers> {
    with_inherited(own(&located.decl.members, &located.decl.name), bases(&located.decl, &located.scope))
}

fn with_inherited(own: Own, bases: Vec<TsType>) -> Option<TypeMembers> {
    let mut ancestors = Vec::new();
    let mut methods = Vec::new();
    let mut fields = Vec::new();
    for base in bases {
        let inherited = flattened(&base, 1).or_else(|| builtin_error(&base))?;
        ancestors.extend(ancestor_ref(&base));
        collect_ancestors(&base, 1, &mut ancestors);
        methods.extend(inherited.methods);
        fields.extend(inherited.fields);
    }
    Some(TypeMembers { methods: own.methods.into(), fields: own.fields, ancestors, inherited_methods: methods.into(), inherited_fields: fields, ..TypeMembers::default() })
}

/// The supertypes of `ty` above its direct bases, all the way up.
fn collect_ancestors(ty: &TsType, depth: usize, found: &mut Vec<TypeRef>) {
    if depth > MAX_DEPTH {
        return;
    }
    for base in type_bases(ty) {
        found.extend(ancestor_ref(&base));
        collect_ancestors(&base, depth + 1, found);
    }
}

/// The standard error classes, which no source declares: a class that extends one is known by its
/// ancestors, whose members are left out.
const ERROR_CLASSES: [&str; 8] = [
    "Error",
    "AggregateError",
    "EvalError",
    "RangeError",
    "ReferenceError",
    "SyntaxError",
    "TypeError",
    "URIError",
];

fn builtin_error_name(ty: &TsType) -> Option<&str> {
    match ty {
        TsType::Named(name, args, _) if args.is_empty() && ERROR_CLASSES.contains(&name.as_str()) => Some(name),
        _ => None,
    }
}

fn builtin_error(ty: &TsType) -> Option<Own> {
    builtin_error_name(ty).map(|_| Own { methods: Vec::new(), fields: Vec::new() })
}

/// The reference of a base type: a standard error class has one although no source declares it.
fn ancestor_ref(base: &TsType) -> Option<TypeRef> {
    type_ref(base).or_else(|| TypeRef::of(builtin_error_name(base)?).ok())
}

fn flattened(ty: &TsType, depth: usize) -> Option<Own> {
    if depth > MAX_DEPTH {
        return None;
    }
    let mut own = declared(ty)?;
    for base in type_bases(ty) {
        let inherited = flattened(&base, depth + 1).or_else(|| builtin_error(&base))?;
        own.methods.extend(inherited.methods);
        own.fields.extend(inherited.fields);
    }
    Some(own)
}

fn declared(ty: &TsType) -> Option<Own> {
    if let TsType::Obj(members) = ty {
        return type_ref(ty).map(|me| own(members, &me.name));
    }
    declaration_of(ty).map(|located| own(&located.decl.members, &located.decl.name))
}

fn own(members: &[Member], owner: &str) -> Own {
    let mut methods = Vec::new();
    let mut fields = Vec::new();
    for member in members {
        if member.is_method() {
            methods.push(target(owner, &member.name, &member.sigs[0], member.has(Member::STATIC)));
        }
        // a method that reads no receiver is also a value that can be handed on, as a field is
        if !member.is_method() || member.has(Member::THIS_VOID) {
            let annotations = if holds_no_function(&member.ty, 0) { vec![NO_FUNCTION.to_owned()] } else { Vec::new() };
            fields.push(FieldRef { name: member.name.clone(), ty: type_ref(&member.ty), is_static: member.has(Member::STATIC), is_final: false, annotations, accessibility: None });
        }
    }
    Own { methods, fields }
}

/// The mark of a field whose value is surely no function; no decorator is spelled so.
pub const NO_FUNCTION: &str = "#no-function";

/// Whether every value of `ty` is a primitive, a literal or a list.
fn holds_no_function(ty: &TsType, depth: usize) -> bool {
    match settle(ty, depth).as_ref().unwrap_or(ty) {
        TsType::Arr(_) | TsType::Tuple(_) => true,
        TsType::Union(parts) => depth <= MAX_DEPTH && parts.iter().all(|part| holds_no_function(part, depth + 1)),
        other => other.is_primitive() || constant(other).is_some(),
    }
}

fn type_bases(ty: &TsType) -> Vec<TsType> {
    declaration_of(ty).map(|located| bases(&located.decl, &located.scope)).unwrap_or_default()
}

/// The class, interface or enum that `ty` names.
pub fn declaration_of(ty: &TsType) -> Option<Located> {
    sym_of_type(ty)?.types().into_iter().find(|located| matches!(located.decl.kind, DeclKind::Class | DeclKind::Interface | DeclKind::Enum)).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_types_give_their_constant() {
        assert_eq!(constant(&TsType::named("\"a b\"")), Some(ConstantValue::Text("a b".to_owned())));
        assert_eq!(constant(&TsType::named("1_000")), Some(ConstantValue::Long(1000)));
        assert_eq!(constant(&TsType::named("-0x1F")), Some(ConstantValue::Long(-31)));
        assert_eq!(constant(&TsType::named("1.5e3")), Some(ConstantValue::Double(1500.0)));
        assert_eq!(constant(&TsType::named(".5")), Some(ConstantValue::Double(0.5)));
        assert_eq!(constant(&TsType::named("99999999999999999999")), None);
        assert_eq!(constant(&TsType::named("string")), None);
    }
}
