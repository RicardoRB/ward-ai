//! The facts a type resolver can give about a span.

use super::refs::{TypeKind, TypeRef, TypeShape};
use std::collections::BTreeMap;
use std::sync::Arc;

/// A kind of fact to ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FactKind {
    /// The type of an expression.
    Type,
    /// The shape of a declared type.
    Shape,
    /// The target of a call.
    Call,
    /// Annotations.
    Annotations,
    /// The methods a method overrides.
    Overrides,
    /// The exceptions a call may throw.
    Throws,
    /// The value of a constant expression.
    Constant,
    /// The members of a type.
    Members,
    /// What the compiler's name resolution and types say about a span: [`Resolved`].
    Resolution,
}

/// What a compiler's resolution of names and types says about a place, for the languages whose
/// facts come from one (#1248). A place the compiler could not resolve has none of these, and a
/// rule that reads them reports nothing there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Resolved {
    /// An import that nothing in its module or the modules below uses.
    UnusedImport,
    /// An item private to its crate that nothing but itself names.
    UnusedItem,
    /// A `clone` call whose receiver is a `Copy` type.
    CloneOnCopy,
}

/// The value of a constant expression.
#[derive(Debug, Clone, PartialEq)]
pub enum ConstantValue {
    /// A string.
    Text(String),
    /// A boolean.
    Bool(bool),
    /// An integer.
    Long(i64),
    /// A floating point number.
    Double(f64),
}

/// What the project of a source file says it is built for: the target frameworks and the language
/// version, read from its `.csproj` and the files MSBuild imports around it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BuildTargets {
    /// The target framework monikers; none when they are not known.
    pub target_frameworks: Vec<String>,
    /// The language version, as written; one that is not known holds `$(`.
    pub lang_version: Option<String>,
}

/// What the project file that builds a source file says about how it is built; a value the
/// project does not write is none.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProjectProperties {
    /// The target framework monikers.
    pub target_frameworks: Vec<String>,
    /// The language version, as written.
    pub lang_version: Option<String>,
    /// The nullable context (`enable`, `disable`, `warnings`, `annotations`), as written.
    pub nullable: Option<String>,
    /// The root namespace: the one the project writes, else its file name.
    pub root_namespace: Option<String>,
    /// The output type (`Exe`, `Library`, `WinExe`), as written.
    pub output_type: Option<String>,
    /// The folder of the project relative to the analysed root, with `/`; empty for the root.
    pub directory: String,
    /// The assembly attributes (by simple name) the assembly lacks, given only to the one file that
    /// carries the finding about the whole assembly; empty for every other file and where unknown.
    pub assembly_gaps: Vec<String>,
    /// Whether some file of the project adds an antiforgery validation filter to the filters of the
    /// whole application.
    pub antiforgery_filter: bool,
}

/// Who can see a member, as C# declares it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Accessibility {
    /// `public`.
    Public,
    /// `protected`.
    Protected,
    /// `internal`.
    Internal,
    /// `protected internal`.
    ProtectedInternal,
    /// `private protected`.
    PrivateProtected,
    /// `private`.
    Private,
}

/// How a parameter is passed, when it is not by value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ParameterModifier {
    /// `ref`.
    Ref,
    /// `out`.
    Out,
    /// `in`.
    In,
    /// `params`.
    Params,
}

/// A field of a type.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[derive(Default)]
pub struct FieldRef {
    /// The name.
    pub name: String,
    /// The type, when known.
    pub ty: Option<TypeRef>,
    /// Whether the field is static.
    pub is_static: bool,
    /// Whether the field is final, so it always holds the value it was initialised with; false
    /// where the language does not give it.
    pub is_final: bool,
    /// The annotations.
    pub annotations: Vec<String>,
    /// Who can see the field, when the language has the notion and it is known.
    pub accessibility: Option<Accessibility>,
}

/// What the result of a call, or the object a constructor builds, holds, as far as the bodies of
/// the project's methods show it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultHolds {
    /// A stream or writer over memory only, which holds nothing to release.
    Memory,
    /// What the argument at this place holds: the method returns it, or wraps it.
    Parameter(usize),
    /// A field the called object keeps, which its owner releases.
    Owner,
}

/// What the body of a method shows, when it was read, and how its declaration stands to the ones
/// around it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BodyFacts {
    /// What the body of the method does, when it is the `equals(Object)` of a Java class whose body is known.
    pub equals: Option<Arc<EqualsBody>>,
    /// What the result holds; none when it is not known.
    pub result_holds: Option<ResultHolds>,
    /// Whether the project's sources declare the method, so they hold its body; false when unknown.
    /// A stored class of another file does not say everything its source does, such as which
    /// parameter of a Kotlin method is a `vararg`.
    pub declared_by_project: bool,
    /// For a method that a declaration overrides: whether the declaration has the same signature,
    /// also after erasure; false when it differs or is not known.
    pub same_signature: bool,
}

/// The method a call resolves to.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CallTarget {
    /// Whether no call of the method returns normally: no subclass can override it and its body
    /// ends in a `throw` without returning; false when unknown.
    pub never_returns: bool,
    /// The type that declares the method.
    pub declaring_type: Option<TypeRef>,
    /// The method name.
    pub name: String,
    /// The parameter types.
    pub parameters: Vec<TypeRef>,
    /// The return type, when known.
    pub return_type: Option<TypeRef>,
    /// Whether the method is static.
    pub is_static: bool,
    /// Whether the last parameter is variadic.
    pub is_varargs: bool,
    /// The annotations of the method.
    pub annotations: Vec<String>,
    /// The annotations of each parameter.
    pub parameter_annotations: Vec<Vec<String>>,
    /// The annotations of the declaring type.
    pub declaring_annotations: Vec<String>,
    /// Other methods this one is compatible with.
    pub compatible_with: Vec<String>,
    /// The type parameters of the method.
    pub type_parameters: Vec<String>,
    /// The type parameters of the declaring type.
    pub declaring_type_parameters: Vec<String>,
    /// Whether the method is final, when known.
    pub is_final: Option<bool>,
    /// The annotation values of the method, by annotation.
    pub annotation_values: BTreeMap<String, Vec<String>>,
    /// The annotation values of the declaring type, by annotation.
    pub declaring_annotation_values: BTreeMap<String, Vec<String>>,
    /// Whether the method is abstract, when known.
    pub is_abstract: Option<bool>,
    /// Who can see the method, when the language has the notion and it is known.
    pub accessibility: Option<Accessibility>,
    /// Whether the method is virtual, when known.
    pub is_virtual: Option<bool>,
    /// Whether the method overrides another, when known.
    pub is_override: Option<bool>,
    /// Whether the method is sealed, when known.
    pub is_sealed: Option<bool>,
    /// How each parameter is passed; empty when unknown or all by value.
    pub parameter_modifiers: Vec<Option<ParameterModifier>>,
    /// The name of each parameter, in the order of `parameters`; empty when the names are not known.
    pub parameter_names: Vec<String>,
    /// The parameter lists of the other methods that the declaring type itself declares with this
    /// name and this number of parameters, so a rule can see which overloads the call could have
    /// chosen; empty when there is none or the language does not give them.
    pub overloads: Vec<Vec<TypeRef>>,
    /// What the body of the method shows.
    pub body: BodyFacts,
}

/// What the body of an `equals(Object)` does, read from the source or from the class file, for the
/// rules that ask whether two values are compared by identity.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct EqualsBody {
    /// Whether it does nothing but compare the argument with `this`, or ask an `equals` that does only that.
    pub identity: bool,
    /// Whether it compares `getClass()` of the argument with the one of `this`, or asks the inherited
    /// `equals` for it, so an instance of another class is never equal.
    pub compares_class: bool,
    /// The binary names of the types it tests the argument with or casts it to, sorted, so a value
    /// of one of them can be equal; a type that does not resolve is its simple name after a `?`.
    /// Empty for a class read from a class file.
    pub accepts: Vec<String>,
    /// The names of the methods without parameters it calls on `this`, or on the argument seen as
    /// the class itself or a type above it, sorted.
    pub accessors: Vec<String>,
}

/// The members of a type and what it inherits.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TypeMembers {
    /// The methods the type declares, shared by the types that differ only in their arguments.
    pub methods: Arc<[CallTarget]>,
    /// How many declared methods are left out of `methods` because a type they name is unknown.
    pub unresolved_methods: usize,
    /// The names of the members of the type and its ancestors that are left out because a type
    /// they name is unknown; empty when the language does not give them.
    pub unresolved_names: Vec<String>,
    /// The fields the type declares.
    pub fields: Vec<FieldRef>,
    /// The supertypes, all the way up.
    pub ancestors: Vec<TypeRef>,
    /// The kind of each of `ancestors`, in the same order; empty when the language does not give them.
    pub ancestor_kinds: Vec<TypeKind>,
    /// The names of `ancestors` that the project's sources declare, not a library; empty when the
    /// language does not give them.
    pub project_ancestors: Vec<String>,
    /// The direct base class with its type arguments; none for an interface, for the root class,
    /// and where the language does not give it.
    pub base_class: Option<TypeRef>,
    /// The annotations of the type.
    pub annotations: Vec<String>,
    /// The methods the type inherits.
    pub inherited_methods: Arc<[CallTarget]>,
    /// The fields the type inherits.
    pub inherited_fields: Vec<FieldRef>,
    /// The annotation values of the type, by annotation.
    pub annotation_values: BTreeMap<String, Vec<String>>,
    /// The components of a record.
    pub components: Vec<TypeComponent>,
    /// The instance methods of the type and its supertypes, by name and parameter count, that
    /// hand out only what is the object's own: their source returns only its fields and objects
    /// they made, or they take nothing and are named and typed as a field of the declaring class.
    pub own_data_methods: Vec<(String, usize)>,
    /// Whether some supertype cannot be read, such as a class of a library that is not on the
    /// class path, so what the type inherits is not known.
    pub unreadable_ancestor: bool,
    /// Whether an annotation on the type or on a supertype generates its `equals`.
    pub generated_equals: bool,
    /// For an interface: the other interfaces that some concrete class of the project implements
    /// beside it, sorted; empty when the language does not give them.
    pub co_implemented: Vec<String>,
}

/// Whether the project derives from a type or makes instances of it. A fact that cannot be settled is
/// given as the answer that silences the rules that read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TypeInstances {
    /// Whether another type of the project derives from it, or may (a base it cannot resolve has its name).
    pub derived: bool,
    /// Whether the project names it where an instance can be made: `new`, `typeof`, a type
    /// argument, or a `new()` whose type the context does not say.
    pub constructed: bool,
}

/// What the whole project shows of a type it declares, which no single file shows. A fact that
/// cannot be settled is given as the answer that silences the rules that read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TypeReach {
    /// How the project derives from it and makes instances of it.
    pub instances: TypeInstances,
    /// Whether the assembly shows its internal types to another assembly.
    pub internals_visible: bool,
    /// Whether its simple name is the name of a namespace of the framework, ignoring case.
    pub named_like_framework_namespace: bool,
    /// Whether it is a concrete class or struct of the project that is provably not serializable:
    /// no part is marked `Serializable` and nothing up its chain is a type the project does not declare.
    /// Given for a type written where it is used, not only for the declaration.
    pub not_serializable: bool,
}

/// A component of a record, or any other part with a type, a shape and members.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TypeComponent {
    /// The type.
    pub ty: Option<TypeRef>,
    /// The shape.
    pub shape: Option<TypeShape>,
    /// The members.
    pub members: Option<TypeMembers>,
}

impl TypeComponent {
    /// Whether the type, the shape and the members are all known.
    #[must_use]
    pub const fn known(&self) -> bool {
        self.ty.is_some() && self.shape.is_some() && self.members.is_some()
    }
}

/// Every fact known about one span; an unknown one is empty.
///
/// A long file holds one of these for each of its hundred thousand spans, once for each set of
/// kinds its rules ask, and most hold only a type: the large and the rare facts lie elsewhere.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SpanFacts {
    /// The type of the expression.
    pub ty: Option<TypeRef>,
    /// The shape of the type.
    pub shape: Option<Box<TypeShape>>,
    /// The call target.
    pub call: Option<Box<CallTarget>>,
    /// The annotations.
    pub annotations: Vec<String>,
    /// The constant value.
    pub constant: Option<ConstantValue>,
    /// The members of the type, shared by every span of that type.
    pub members: Option<Arc<TypeMembers>>,
    /// The facts that few spans have.
    pub more: More,
}

/// What becomes of the code of a lambda given to a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lambdas {
    /// It is compiled and run.
    #[default]
    Run,
    /// A query provider translates it: the value is an `IQueryable` or a `DbSet` by the type
    /// written for it.
    Translated,
}

/// The facts that few spans have.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MoreFacts {
    /// What becomes of the code of a lambda that the expression takes.
    pub lambdas: Lambdas,
    /// What the compiler's resolution says about the span.
    pub resolved: Vec<Resolved>,
    /// The nullness scopes in force.
    pub scopes: Vec<String>,
    /// The overridden methods.
    pub overrides: Vec<CallTarget>,
    /// The exceptions thrown.
    pub thrown: Vec<TypeRef>,
    /// The field that a name or a field access reads.
    pub field: Option<FieldRef>,
    /// What the whole project shows of the type declared here, for a type the project declares.
    pub reach: Option<TypeReach>,
    /// For a lambda or a method reference: the type its function returns, when the typer found it.
    pub function_result: Option<TypeRef>,
    /// Whether `thrown` lists every exception the method declares: false when a declared type is
    /// not resolved, so a rule cannot tell "declares nothing" from "declares something unknown".
    pub thrown_complete: bool,
    /// For a cast: whether it converts through a user-defined explicit conversion to a base of
    /// the target type and then casts down, a second cast that the source does not write.
    pub hidden_cast: bool,
    /// For a call whose variadic argument is an array creation with an initializer: whether writing
    /// the elements out instead would not reach the same method the same way, because the call would
    /// be ambiguous, pick another overload, or take a `null` or an array element as the whole array.
    pub varargs_array_needed: bool,
}

/// The [`MoreFacts`] of a span, which takes the room of a pointer while there are none. Read its
/// facts through it; it is made from a whole [`MoreFacts`], so that none is stored as nothing and
/// two spans without rare facts are equal.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct More(Option<Box<MoreFacts>>);

static NONE: MoreFacts = MoreFacts {
    lambdas: Lambdas::Run,
    resolved: Vec::new(),
    scopes: Vec::new(),
    overrides: Vec::new(),
    thrown: Vec::new(),
    field: None,
    reach: None,
    function_result: None,
    thrown_complete: false,
    hidden_cast: false,
    varargs_array_needed: false,
};

impl More {
    /// No rare facts.
    pub const EMPTY: Self = Self(None);

    /// Adds what the compiler's resolution says.
    pub fn add_resolved(&mut self, resolved: Resolved) {
        self.0.get_or_insert_default().resolved.push(resolved);
    }
}

impl From<MoreFacts> for More {
    fn from(facts: MoreFacts) -> Self {
        Self((facts != NONE).then(|| Box::new(facts)))
    }
}

impl std::ops::Deref for More {
    type Target = MoreFacts;

    fn deref(&self) -> &MoreFacts {
        self.0.as_deref().unwrap_or(&NONE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_facts_of_a_span_are_small_and_hold_no_rare_fact_that_is_empty() {
        assert!(size_of::<SpanFacts>() <= 152, "{}", size_of::<SpanFacts>());
        assert_eq!(More::from(MoreFacts::default()), More::EMPTY);
        let mut more = More::EMPTY;
        more.add_resolved(Resolved::UnusedItem);
        assert_eq!(more.resolved, [Resolved::UnusedItem]);
        assert!(more.scopes.is_empty());
    }
}
