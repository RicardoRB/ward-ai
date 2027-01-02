//! Whether a method the file declares has the signature of the one it overrides, from the written
//! types alone: the same number of type parameters with the same bounds, the same parameters and
//! return type, both as written and after erasure. A type that cannot be read, or two places that
//! give one name different meanings, is not the same.
use crate::domain::checks::file_types::{local_type, member_type};
use crate::domain::checks::jnodes::kids;
use std::collections::HashMap;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

/// The longest chain of bounds followed to an erasure, so that a cycle ends.
const MAX_BOUNDS: usize = 16;

/// What a written type names.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Head {
    Primitive(String),
    /// A type parameter of the method, by position: the two methods may name them differently.
    Method(usize),
    /// A type parameter of a declaration around the method.
    Class(String),
    /// A class by the written name, with the start of the declaration of the file it names.
    Named(String, Option<usize>),
    /// `?`, with `extends` when true; the bound is the only argument.
    Wildcard(bool),
}

/// A written type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Ty {
    head: Head,
    args: Vec<Ty>,
    dims: usize,
}

impl Ty {
    fn of(head: Head) -> Self {
        Self { head, args: Vec::new(), dims: 0 }
    }

    fn object() -> Self {
        Self::of(Head::Named("java.lang.Object".to_owned(), None))
    }

    /// `Object` written by its name is the `Object` of a parameter with no bound.
    fn plain_object(self) -> Self {
        match &self.head {
            Head::Named(name, None) if name == "Object" => Self { dims: self.dims, ..Self::object() },
            _ => self,
        }
    }
}

/// A declared type parameter with its `typeType` bounds.
#[derive(Clone)]
struct Parameter<'a> {
    name: String,
    bounds: Vec<&'a SyntaxNode>,
}

fn parameters(declaring: &SyntaxNode) -> Vec<Parameter<'_>> {
    let Some(list) = declaring.child("typeParameters") else {
        return Vec::new();
    };
    kids(list, "typeParameter")
        .into_iter()
        .map(|each| Parameter {
            name: each.child("identifier").map(text).unwrap_or_default(),
            bounds: each.child("typeBound").map_or_else(Vec::new, |b| kids(b, "typeType")),
        })
        .collect()
}

/// The names that mean something at a place: the type parameters of the method and of the
/// declarations around it, innermost first, and the types declared around it.
#[derive(Clone)]
pub(super) struct Scope<'a> {
    method: Vec<Parameter<'a>>,
    around: Vec<Vec<Parameter<'a>>>,
    ancestors: Vec<&'a SyntaxNode>,
}

impl<'a> Scope<'a> {
    pub(super) fn at(ancestors: &[&'a SyntaxNode]) -> Self {
        let around = ancestors.iter().rev().map(|node| parameters(node)).filter(|p| !p.is_empty()).collect();
        Self { method: Vec::new(), around, ancestors: ancestors.to_vec() }
    }

    /// The type a `typeType` node writes.
    fn read(&self, node: &SyntaxNode) -> Option<Ty> {
        let dims = node.children.iter().filter(|c| c.kind == "'['").count();
        let mut read = match node.child("primitiveType") {
            Some(primitive) => Ty::of(Head::Primitive(text(primitive))),
            None => self.class_type(node.child("classOrInterfaceType")?.child("classType")?)?,
        };
        read.dims += dims;
        Some(read)
    }

    fn class_type(&self, node: &SyntaxNode) -> Option<Ty> {
        let last = node.children.iter().rposition(|c| c.kind == "typeIdentifier")?;
        // `Outer<A>.Inner` is not read.
        if node.children[..last].iter().any(|c| c.kind == "typeArguments") {
            return None;
        }
        let segments: Vec<String> = node.children.iter().flat_map(segments_of).collect();
        let args = match node.children[last..].iter().find(|c| c.kind == "typeArguments") {
            Some(list) => self.arguments(list)?,
            None => Vec::new(),
        };
        Some(Ty { head: self.head(&segments)?, args, dims: 0 })
    }

    fn head(&self, segments: &[String]) -> Option<Head> {
        let first = segments.first()?;
        if segments.len() == 1 {
            if let Some(at) = self.method.iter().position(|p| &p.name == first) {
                return Some(Head::Method(at));
            }
            if self.around.iter().flatten().any(|p| &p.name == first) {
                return Some(Head::Class(first.clone()));
            }
        }
        Some(Head::Named(segments.join("."), self.declaration_of(first)))
    }

    fn declaration_of(&self, wanted: &str) -> Option<usize> {
        self.ancestors.iter().rev().find_map(|node| {
            let found = if node.kind == "block" { local_type(node, wanted) } else { member_type(node, wanted) };
            found.map(|class| class.span.start_offset())
        })
    }

    /// The types of a `typeArguments` node.
    pub(super) fn arguments(&self, list: &SyntaxNode) -> Option<Vec<Ty>> {
        kids(list, "typeArgument").into_iter().map(|each| self.argument(each)).collect()
    }

    fn argument(&self, node: &SyntaxNode) -> Option<Ty> {
        let bound = node.child("typeType");
        if !node.children.iter().any(|c| c.kind == "'?'") {
            return self.read(bound?);
        }
        let upper = node.children.iter().all(|c| c.kind != "'super'");
        let args = match bound {
            Some(written) => vec![self.read(written)?],
            None => Vec::new(),
        };
        Some(Ty { head: Head::Wildcard(upper), args, dims: 0 })
    }

    /// The erasure of `ty`, which this scope reads.
    fn erased(&self, ty: &Ty, depth: usize) -> Option<Ty> {
        let erased = match &ty.head {
            Head::Method(at) => self.bound_of(self.method.get(*at)?, depth)?,
            Head::Class(name) => {
                let level = self.around.iter().position(|l| l.iter().any(|p| &p.name == name))?;
                let parameter = self.around[level].iter().find(|p| &p.name == name)?;
                self.from(level).bound_of(parameter, depth)?
            }
            head => Ty::of(head.clone()).plain_object(),
        };
        Some(Ty { dims: erased.dims + ty.dims, ..erased })
    }

    /// The erasure of the first bound of `parameter`, which this scope reads.
    fn bound_of(&self, parameter: &Parameter<'a>, depth: usize) -> Option<Ty> {
        if depth >= MAX_BOUNDS {
            return None;
        }
        match parameter.bounds.first() {
            Some(written) => self.erased(&self.read(written)?, depth + 1),
            None => Some(Ty::object()),
        }
    }

    /// The scope of the declaration at `level` around the method.
    fn from(&self, level: usize) -> Self {
        Self { method: Vec::new(), around: self.around[level..].to_vec(), ancestors: self.ancestors.clone() }
    }
}

fn segments_of(part: &SyntaxNode) -> Vec<String> {
    match part.kind.as_str() {
        "packageName" => kids(part, "identifier").into_iter().map(text).collect(),
        "typeIdentifier" => vec![text(part)],
        _ => Vec::new(),
    }
}

/// What the type parameters of a superclass stand for, in the terms of the class below it.
#[derive(Default)]
pub(super) struct Substitution(HashMap<String, Ty>);

impl Substitution {
    /// The substitution of `class`, which the class below names with `arguments`; none when `class`
    /// is generic and the arguments do not say what each parameter is.
    pub(super) fn of(&self, class: &SyntaxNode, arguments: Option<Vec<Ty>>) -> Option<Self> {
        let declared = parameters(class);
        let arguments = arguments?;
        (arguments.len() == declared.len()).then(|| {
            let bound = arguments.iter().map(|each| self.apply(each));
            Self(declared.into_iter().map(|p| p.name).zip(bound).collect())
        })
    }

    fn apply(&self, ty: &Ty) -> Ty {
        if let Head::Class(name) = &ty.head
            && let Some(bound) = self.0.get(name)
        {
            return Ty { dims: bound.dims + ty.dims, ..bound.clone() };
        }
        Ty { head: ty.head.clone(), args: ty.args.iter().map(|a| self.apply(a)).collect(), dims: ty.dims }
    }
}

/// The types of a method declaration.
#[derive(PartialEq, Eq)]
struct Types {
    /// The bounds of each type parameter; `Object` for none.
    bounds: Vec<Vec<Ty>>,
    parameters: Vec<Ty>,
    returns: Ty,
}

/// A method declaration of the file.
pub(super) struct Signature {
    written: Types,
    erased: Types,
    varargs: bool,
}

impl Signature {
    /// The signature of `method`, declared by the class body member `holder`, in `scope`, the one
    /// of the ancestors of the member.
    pub(super) fn read<'a>(mut scope: Scope<'a>, holder: &'a SyntaxNode, method: &'a SyntaxNode) -> Option<Self> {
        scope.method = holder.child("memberDeclaration")
            .and_then(|m| m.child("genericMethodDeclaration"))
            .map_or_else(Vec::new, parameters);
        let bounds = scope.method.iter().map(|p| declared_bounds(&scope, p)).collect::<Option<Vec<_>>>()?;
        let formals: Vec<&SyntaxNode> = visits(method.child("formalParameters")?, &|k| k == "formalParameter")
            .iter()
            .map(|v| v.node)
            .collect();
        let varargs = formals.last().is_some_and(|f| f.children.iter().any(|c| c.kind == "'...'"));
        let parameters = formals.iter().map(|f| formal(&scope, f)).collect::<Option<Vec<_>>>()?;
        let written = Types { bounds, parameters, returns: returned(&scope, method)? };
        let erased = erasure(&scope, &written)?;
        Some(Self { written, erased, varargs })
    }

    /// Whether this override has the signature of `inherited`, whose class parameters stand for
    /// what `substitution` says.
    pub(super) fn matches(&self, inherited: &Self, substitution: &Substitution) -> bool {
        let applied = |ty: &Ty| substitution.apply(ty);
        let theirs = &inherited.written;
        let generic = Types {
            bounds: theirs.bounds.iter().map(|each| each.iter().map(applied).collect()).collect(),
            parameters: theirs.parameters.iter().map(applied).collect(),
            returns: applied(&theirs.returns),
        };
        self.varargs == inherited.varargs && self.erased == inherited.erased && self.written == generic
    }
}

fn declared_bounds(scope: &Scope<'_>, parameter: &Parameter<'_>) -> Option<Vec<Ty>> {
    if parameter.bounds.is_empty() {
        return Some(vec![Ty::object()]);
    }
    parameter.bounds.iter().map(|b| scope.read(b).map(Ty::plain_object)).collect()
}

fn erasure(scope: &Scope<'_>, written: &Types) -> Option<Types> {
    let erase = |ty: &Ty| scope.erased(ty, 0);
    Some(Types {
        bounds: written.bounds.iter().map(|b| b.first().and_then(erase).map(|t| vec![t])).collect::<Option<_>>()?,
        parameters: written.parameters.iter().map(erase).collect::<Option<_>>()?,
        returns: erase(&written.returns)?,
    })
}

/// The type of a `formalParameter`, with the array levels of `...` and of the name.
fn formal(scope: &Scope<'_>, node: &SyntaxNode) -> Option<Ty> {
    let mut read = scope.read(node.child("typeType")?)?;
    let name = node.child("variableDeclaratorId")?;
    read.dims += name.children.iter().filter(|c| c.kind == "'['").count();
    read.dims += usize::from(node.children.iter().any(|c| c.kind == "'...'"));
    Some(read)
}

fn returned(scope: &Scope<'_>, method: &SyntaxNode) -> Option<Ty> {
    let written = method.child("typeTypeOrVoid")?;
    let mut read = match written.child("typeType") {
        Some(ty) => scope.read(ty)?,
        None => Ty::of(Head::Primitive("void".to_owned())),
    };
    read.dims += method.children.iter().filter(|c| c.kind == "'['").count();
    Some(read)
}
