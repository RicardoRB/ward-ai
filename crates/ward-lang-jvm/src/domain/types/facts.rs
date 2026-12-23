//! Reads what typing a unit found as the facts asked for, span by span.
use super::classes::Classes;
use super::equals_facts::equals_body;
use super::jtype::{Bindings, JType, OBJECT};
use super::model::{JvmClass, JvmMethod, PRIVATE, PROTECTED, PUBLIC, STATIC};
use super::refs::{class_ref, display, display_all, field_ref, kind_of, reference, shape, target, visible};
use super::typer::{DeclInfo, Key, Typed, Typer, key};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::sync::Arc;
use ward_analysis_api::domain::ir::Span;
use ward_analysis_api::domain::types::{CallTarget, FactKind, FieldRef, Nullness, SpanFacts, TypeComponent, TypeKind, TypeMembers, TypeRef, UnitTypeFacts};

const KOTLIN_NON_NULL: &str = "dev.ward.kotlin.NonNull";
const KOTLIN_NULLABLE: &str = "dev.ward.kotlin.Nullable";
const ARRAY_SUPERTYPES: [&str; 3] = [OBJECT, "java.lang.Cloneable", "java.io.Serializable"];

/// The answers for a typed unit.
pub(super) struct FactTable<'a> {
    pub typer: &'a Typer,
    /// Whether a class declaration's own span answers `type_of` with the class (Java does, as
    /// the Java typer records a type for it; 0.12.4's Kotlin facts leave it without a type).
    pub class_declaration_types: bool,
    /// The members of each class asked for so far, by name: every expression of one type reads
    /// the same members, so they are collected once per answer, not once per span.
    pub members: RefCell<HashMap<String, Arc<TypeMembers>>>,
    /// The members of each type with arguments and of each array asked for so far, which hold a
    /// copy of the members of the class.
    pub generic_members: RefCell<HashMap<JType, Arc<TypeMembers>>>,
}

/// The facts of a class.
impl FactTable<'_> {
    fn classes(&self) -> &Classes {
        &self.typer.classes
    }

    pub(super) fn answer(&self, spans: &[Span], kinds: &BTreeSet<FactKind>) -> UnitTypeFacts {
        let mut facts = std::collections::BTreeMap::new();
        for span in spans {
            let found = self.facts_at(span, kinds);
            if found != SpanFacts::default() {
                facts.insert(UnitTypeFacts::key(span), found);
            }
        }
        UnitTypeFacts::new(facts)
    }

    fn facts_at(&self, span: &Span, kinds: &BTreeSet<FactKind>) -> SpanFacts {
        let untyped = Typed::default();
        let typed = containing(&self.typer.expressions, span).unwrap_or(&untyped);
        let declaration = self.typer.declarations.get(&key(span));
        let wants = |kind| kinds.contains(&kind);
        let mut facts = SpanFacts::default();
        if wants(FactKind::Type) {
            facts.function_result = typed.result.as_ref().and_then(|ty| reference(ty, &Bindings::new()));
            facts.ty = typed
                .ty
                .as_ref()
                .and_then(|ty| reference(ty, &Bindings::new()))
                .or_else(|| self.declared_class_type(declaration));
        }
        if wants(FactKind::Shape) {
            facts.shape = self.class_of(typed, declaration).map(|class| shape(&class));
        }
        if wants(FactKind::Call) {
            facts.call = typed.call.as_ref().and_then(|found| target(&found.owner, &found.member)).or_else(|| declared_target(declaration));
            facts.varargs_array_needed = typed.varargs_array_needed;
        }
        if wants(FactKind::Annotations) {
            facts.annotations = declaration.map(declared_annotations).unwrap_or_default();
            facts.annotations.extend(self.nullness_marker(span, typed));
            facts.scopes = declaration.map(|info| display_all(&info.scopes)).unwrap_or_default();
        }
        if wants(FactKind::Overrides) {
            facts.overrides = self.overrides(declaration);
        }
        if wants(FactKind::Throws) {
            facts.thrown = self.thrown(typed, declaration);
            facts.thrown_complete = self.thrown_complete(typed, declaration);
        }
        if wants(FactKind::Constant) {
            facts.constant = typed.constant.clone();
        }
        if wants(FactKind::Members) {
            facts.members = self.members(typed, declaration);
            facts.field = self.field_at(span);
        }
        facts
    }

    /// The field read by the expression of exactly `span`, not by one around it.
    fn field_at(&self, span: &Span) -> Option<FieldRef> {
        let typed = self.typer.expressions.get(&key(span))?;
        typed.field.as_deref().cloned()
    }

    fn declared_class_type(&self, declaration: Option<&DeclInfo>) -> Option<TypeRef> {
        let class = declaration.and_then(|info| info.class.as_ref())?;
        self.class_declaration_types.then(|| class_ref(&class.name))
    }

    /// The marker of the nullness the Kotlin typer found for the expression of exactly `span`. A
    /// span no expression was recorded for, such as a name inside a string template, would else
    /// take the nullness of the enclosing expression, which says nothing about the name.
    fn nullness_marker(&self, span: &Span, typed: &Typed) -> Option<String> {
        if !self.typer.expressions.contains_key(&key(span)) {
            return None;
        }
        match typed.nullness? {
            Nullness::NonNull => Some(KOTLIN_NON_NULL.to_owned()),
            Nullness::Nullable => Some(KOTLIN_NULLABLE.to_owned()),
            Nullness::Unknown => None,
        }
    }

    fn class_of(&self, typed: &Typed, declaration: Option<&DeclInfo>) -> Option<Arc<JvmClass>> {
        if let Some(declared) = declaration.and_then(|info| info.class.clone()) {
            return Some(declared);
        }
        match &typed.ty {
            Some(JType::Class { name, .. }) => self.classes().find(name),
            _ => None,
        }
    }
}

/// The members of a class.
impl FactTable<'_> {
    fn members(&self, typed: &Typed, declaration: Option<&DeclInfo>) -> Option<Arc<TypeMembers>> {
        let generic = typed.ty.as_ref().filter(|ty| match ty {
            JType::Class { args, .. } => !args.is_empty(),
            other => matches!(other, JType::Array(_)),
        });
        let Some(generic) = generic.filter(|_| declaration.is_none()) else {
            return self.collected_members(typed, declaration);
        };
        if let Some(known) = self.generic_members.borrow().get(generic) {
            return Some(Arc::clone(known));
        }
        let members = self.collected_members(typed, declaration)?;
        self.generic_members.borrow_mut().insert(generic.clone(), Arc::clone(&members));
        Some(members)
    }

    fn collected_members(&self, typed: &Typed, declaration: Option<&DeclInfo>) -> Option<Arc<TypeMembers>> {
        let members = match self.class_of(typed, declaration) {
            Some(class) => self.remembered_members(&class),
            None if declaration.is_none() && matches!(typed.ty, Some(JType::Array(_))) => {
                Arc::new(TypeMembers { ancestors: ARRAY_SUPERTYPES.iter().map(|name| class_ref(name)).collect(), ..TypeMembers::default() })
            }
            None => return None,
        };
        let parts = match (&typed.ty, declaration) {
            (_, Some(_)) | (None, _) => Vec::new(),
            (Some(JType::Class { args, .. }), None) => args.clone(),
            (Some(JType::Array(component)), None) => vec![component.as_ref().clone()],
            _ => Vec::new(),
        };
        if parts.is_empty() {
            return Some(members);
        }
        Some(Arc::new(TypeMembers { components: parts.iter().map(|part| self.component(part)).collect(), ..TypeMembers::clone(&members) }))
    }

    fn component(&self, part: &JType) -> TypeComponent {
        let Some(class) = (match part {
            JType::Class { name, .. } => self.classes().find(name),
            _ => None,
        }) else {
            return TypeComponent::default();
        };
        TypeComponent {
            ty: Some(class_ref(&class.name)),
            shape: Some(shape(&class)),
            members: Some(TypeMembers { ancestors: self.ancestors(&class), ..TypeMembers::default() }),
        }
    }

    fn remembered_members(&self, class: &JvmClass) -> Arc<TypeMembers> {
        if let Some(known) = self.members.borrow().get(&class.name) {
            return Arc::clone(known);
        }
        let members = Arc::new(self.members_of(class));
        self.members.borrow_mut().insert(class.name.clone(), Arc::clone(&members));
        members
    }

    /// The member `method` of `owner`, with what its body does when it is an `equals(Object)`.
    fn member_target(&self, owner: &JvmClass, method: &JvmMethod) -> Option<CallTarget> {
        let found = target(owner, method)?;
        Some(CallTarget { equals_body: equals_body(self.classes(), owner, method).map(Arc::new), ..found })
    }

    fn members_of(&self, class: &JvmClass) -> TypeMembers {
        let names = self.ancestor_names(class);
        let mut inherited_methods = Vec::new();
        let mut inherited_fields = Vec::new();
        for owner in names.iter().filter_map(|name| self.classes().find(name)) {
            let methods = owner.methods.iter().filter(|m| visible(m.access, &owner, class) && !m.name.starts_with('<'));
            inherited_methods.extend(methods.filter_map(|method| self.member_target(&owner, method)));
            inherited_fields.extend(owner.fields.iter().filter(|f| visible(f.access, &owner, class)).map(field_ref));
        }
        TypeMembers {
            methods: class.methods.iter().filter_map(|method| self.member_target(class, method)).collect(),
            unresolved_methods: class.unresolved_methods,
            unresolved_ancestors: self.unresolved_ancestors(class, &names),
            fields: class.fields.iter().map(field_ref).collect(),
            ancestors: names.iter().map(|name| class_ref(name)).collect(),
            // a supertype the typer cannot read is listed as a class, so no rule takes it for an interface
            ancestor_kinds: names.iter().map(|name| self.classes().find(name).map_or(TypeKind::Class, |found| kind_of(&found))).collect(),
            annotations: display_all(&class.annotations),
            annotation_values: class.annotation_values.clone(),
            inherited_methods: inherited_methods.into(),
            inherited_fields,
            own_data_methods: self.own_data_methods(class, &names),
            unreadable_ancestor: class.unresolved_supertype || names.iter().any(|name| self.classes().find(name).is_none_or(|found| found.unresolved_supertype)),
            generated_equals: generates_equals(&class.annotations) || names.iter().any(|name| self.classes().find(name).is_some_and(|found| generates_equals(&found.annotations))),
            ..TypeMembers::default()
        }
    }
}

/// The methods that hand out only what is the object's own.
impl FactTable<'_> {
    /// Them by name and parameter count, over the class and its supertypes, where the nearest
    /// declaration decides and every overload of that count must qualify.
    fn own_data_methods(&self, class: &JvmClass, ancestors: &[String]) -> Vec<(String, usize)> {
        let mut decided: HashMap<(String, usize), bool> = HashMap::new();
        let inherited: Vec<Arc<JvmClass>> = ancestors.iter().filter_map(|name| self.classes().find(name)).collect();
        for owner in std::iter::once(class).chain(inherited.iter().map(Arc::as_ref)) {
            let mut here: HashMap<(String, usize), bool> = HashMap::new();
            for method in owner.methods.iter().filter(|m| m.access & STATIC == 0) {
                let own = method.hands_out_own || (method.params.is_empty() && (reads_its_field(owner, method) || has_setter_twin(owner, method)));
                *here.entry((method.name.clone(), method.params.len())).or_insert(true) &= own;
            }
            here.into_iter().for_each(|(key, own)| {
                decided.entry(key).or_insert(own);
            });
        }
        let mut found: Vec<(String, usize)> = decided.into_iter().filter_map(|(key, own)| own.then_some(key)).collect();
        found.sort();
        found
    }
}

/// Whether the class also declares a method of the same name that takes what this one returns and
/// gives the class back, by its name or by a type parameter bound to it: the two are the accessors
/// of a property written without `get` and `set`.
fn has_setter_twin(class: &JvmClass, method: &JvmMethod) -> bool {
    let own = |ty: &JType| super::hierarchy::erasure(ty);
    let gives_class = |ty: &JType| match ty {
        JType::Var(name) => class.type_params.iter().any(|param| param.name == *name && param.bounds.iter().any(|bound| own(bound) == class.name)),
        other => own(other) == class.name,
    };
    class.methods.iter().any(|twin| {
        twin.name == method.name && twin.params.len() == 1 && own(&twin.params[0]) == own(&method.returns) && gives_class(&twin.returns)
    })
}

/// Whether the method is named and typed as a field of the class that declares it, which is all a
/// class without source shows of an accessor.
fn reads_its_field(class: &JvmClass, method: &JvmMethod) -> bool {
    class.fields.iter().any(|field| field.name == method.name && field.access & STATIC == 0 && field.ty == method.returns)
}

/// The hierarchy of a class and what its methods throw.
impl FactTable<'_> {
    fn ancestors(&self, class: &JvmClass) -> Vec<TypeRef> {
        self.ancestor_names(class).iter().map(|name| class_ref(name)).collect()
    }

    fn ancestor_names(&self, class: &JvmClass) -> Vec<String> {
        let mut seen: Vec<String> = Vec::new();
        let mut pending: VecDeque<JType> = class.supertypes().into_iter().cloned().collect();
        let mut visited = HashSet::new();
        while let Some(next) = pending.pop_front() {
            if visited.insert(next.erased_name().to_owned()) {
                seen.push(next.erased_name().to_owned());
                pending.extend(self.classes().direct_supertypes(&next));
            }
        }
        if class.name != OBJECT && !seen.iter().any(|name| name == OBJECT) {
            seen.push(OBJECT.to_owned());
        }
        seen
    }

    /// The supertypes of `class` that are not read: named but not found, or not even named.
    fn unresolved_ancestors(&self, class: &JvmClass, names: &[String]) -> usize {
        let of_ancestors: usize = names
            .iter()
            .map(|name| self.classes().find(name).map_or(1, |found| found.unresolved_supertypes))
            .sum();
        class.unresolved_supertypes + of_ancestors
    }

    fn overrides(&self, declaration: Option<&DeclInfo>) -> Vec<CallTarget> {
        let Some((owner, method)) = declaration.and_then(|info| info.owner.as_ref().zip(info.method.as_ref())) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        let mut pending: VecDeque<JType> = self.classes().direct_supertypes(&self.classes().self_type(&owner.name)).into();
        let mut seen = HashSet::new();
        // The packages of this class and of the classes whose method it overrides so far.
        let mut packages: HashSet<String> = HashSet::from([owner.package().to_owned()]);
        while let Some(next) = pending.pop_front() {
            let JType::Class { name, args } = &next else { continue };
            let Some(parent) = self.classes().find(name) else { continue };
            if !seen.insert(name.clone()) {
                continue;
            }
            let bound = self.classes().bindings(&parent, args);
            let matching = parent.methods.iter().filter(|candidate| overrides(method, candidate, &bound) && reachable(candidate, &parent, &packages));
            let added: Vec<CallTarget> = matching.filter_map(|candidate| target(&parent, candidate)).collect();
            if !added.is_empty() {
                packages.insert(parent.package().to_owned());
                found.extend(added);
            }
            pending.extend(self.classes().direct_supertypes(&next));
        }
        found
    }

    fn thrown(&self, typed: &Typed, declaration: Option<&DeclInfo>) -> Vec<TypeRef> {
        let declared = declaration.and_then(|info| info.method.as_ref());
        let thrown = declared.map(|method| method.thrown.clone()).or_else(|| typed.call.as_ref().map(|found| found.member.thrown.clone()));
        thrown.unwrap_or_default().iter().filter_map(|ty| self.checked(ty)).collect()
    }

    /// Whether every exception the method declares is a class the typer knows.
    fn thrown_complete(&self, typed: &Typed, declaration: Option<&DeclInfo>) -> bool {
        let declared = declaration.and_then(|info| info.method.as_ref());
        let thrown = declared.map(|method| &method.thrown).or_else(|| typed.call.as_ref().map(|found| &found.member.thrown));
        thrown.is_some_and(|all| all.iter().all(|ty| matches!(ty, JType::Class { name, .. } if self.classes().find(name).is_some())))
    }

    fn checked(&self, ty: &JType) -> Option<TypeRef> {
        let JType::Class { name, .. } = ty else { return None };
        // A class Ward cannot find is not proven unchecked, so it stays in the list: a rule that
        // needs "throws nothing checked" must not read a missing class as nothing.
        let unchecked = self.classes().is_subclass(name, "java.lang.RuntimeException") || self.classes().is_subclass(name, "java.lang.Error");
        (!unchecked).then(|| class_ref(name))
    }
}

/// Whether one of `annotations` has Lombok write an `equals` for the class.
fn generates_equals(annotations: &[String]) -> bool {
    const LOMBOK: [&str; 3] = ["lombok.Data", "lombok.Value", "lombok.EqualsAndHashCode"];
    annotations.iter().any(|a| LOMBOK.contains(&display(a).as_str()))
}

fn declared_target(declaration: Option<&DeclInfo>) -> Option<CallTarget> {
    let info = declaration?;
    target(info.owner.as_ref()?, info.method.as_ref()?)
}

fn declared_annotations(info: &DeclInfo) -> Vec<String> {
    let names = info
        .class
        .as_ref()
        .map(|class| &class.annotations)
        .or_else(|| info.method.as_ref().map(|method| &method.annotations))
        .or_else(|| info.field.as_ref().map(|field| &field.annotations));
    names.map(|list| display_all(list)).unwrap_or_default()
}

fn overrides(method: &JvmMethod, candidate: &JvmMethod, bound: &Bindings) -> bool {
    if candidate.name != method.name || candidate.is_constructor() || candidate.access & (STATIC | PRIVATE) != 0 || candidate.params.len() != method.params.len() {
        return false;
    }
    method.params.iter().zip(&candidate.params).all(|(mine, theirs)| {
        super::hierarchy::erasure(mine) == super::hierarchy::erasure(&theirs.substitute(bound))
    })
}

/// Whether an overriding method can reach `candidate` (JLS 8.4.8.1): a package-private method is
/// overridden only from its own package, directly or through a method that already overrides it
/// there.
fn reachable(candidate: &JvmMethod, declaring: &JvmClass, packages: &HashSet<String>) -> bool {
    candidate.access & (PUBLIC | PROTECTED) != 0 || packages.contains(declaring.package())
}

/// The entry for a span: the exact one, else the narrowest that contains it.
fn containing<'a, T>(entries: &'a HashMap<Key, T>, span: &Span) -> Option<&'a T> {
    if let Some(exact) = entries.get(&key(span)) {
        return Some(exact);
    }
    entries
        .iter()
        .filter(|((start, end), _)| *start <= span.start_offset() && *end >= span.end_offset())
        .min_by_key(|((start, end), _)| end - start)
        .map(|(_, value)| value)
}
