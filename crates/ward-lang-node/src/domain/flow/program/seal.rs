//! Which bindings nothing can change, as 0.12.x's `NodeProgramSeal` and `NodeProgramUses` decide
//! it. A binding is sealed when every use of it only reads it: as a primitive value, or as an
//! array or object that is read, iterated, passed to a parameter that is sealed itself, or put
//! into a literal whose holder is read the same way. The bindings of a file are solved together:
//! all are assumed sealed, and a binding with a use that may change it is dropped until none is.

use super::super::syntax::{first_identifier, unwrap};
use super::bindings::{parameter_for, pure};
use super::files::FileId;
use super::roles::{Role, role_of};
use super::shapes::{self, Call, Member, PROPERTY, SINGLE};
use super::values::Values;
use super::{Program, Term};
use crate::domain::syntax::{first_of, parts, text};
use std::collections::HashSet;
use std::ptr;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::{Binding, NameReference, ReferenceAccess};

const MAX_DEPTH: usize = 24;
const NAME_LEVELS: usize = 4;
const LITERAL_LEVELS: usize = 3;
const SHORTHAND: &str = "identifierOrKeyWord";
const ANONYMOUS: &str = "anonymousFunction";
const ELEMENT_METHODS: [&str; 3] = ["find", "findLast", "at"];

fn key(binding: &Binding) -> String {
    format!("{}:{}", binding.declaration.start_offset(), binding.name)
}

impl<'a> Program<'a> {
    /// Whether nothing can change the value of the binding of `file`.
    pub(super) fn sealed(&self, file: FileId, binding: &Binding) -> bool {
        let known = self.solved.borrow().get(&file).map(|keys| keys.contains(&key(binding)));
        let Some(contains) = known else {
            self.solve(file);
            return self.solved.borrow().get(&file).is_some_and(|keys| keys.contains(&key(binding)));
        };
        let solving = self.solving.borrow();
        if solving.contains(&file) && solving.last() != Some(&file) {
            return false;
        }
        contains
    }

    fn solve(&self, file: FileId) {
        let bindings = self.files.bindings(file);
        let assumed: HashSet<String> = bindings.iter().map(key).collect();
        self.solved.borrow_mut().insert(file, assumed);
        self.solving.borrow_mut().push(file);
        let mut changed = true;
        while changed {
            changed = false;
            for binding in &bindings {
                let name = key(binding);
                let assumed = self.solved.borrow().get(&file).is_some_and(|keys| keys.contains(&name));
                if assumed && !self.uses_read(file, binding) {
                    if let Some(keys) = self.solved.borrow_mut().get_mut(&file) {
                        keys.remove(&name);
                    }
                    changed = true;
                }
            }
        }
        self.solving.borrow_mut().pop();
    }

    fn argument(&self, file: FileId, argument: &SyntaxNode) -> bool {
        let mut call = self.files.parent(file, argument);
        while let Some(current) = call.filter(|current| current.kind != SINGLE) {
            call = self.files.parent(file, current);
        }
        let Some(shape) = call.and_then(shapes::call) else {
            return false;
        };
        if pure(&self.files, file, &shape) {
            return true;
        }
        shape
            .arguments
            .iter()
            .position(|candidate| ptr::eq(*candidate, argument))
            .and_then(|index| parameter_for(&self.files, file, shape.callee, index))
            .is_some_and(|parameter| self.sealed(file, &parameter))
    }

    fn declared(&self, file: FileId, declaration: &SyntaxNode) -> bool {
        parts(declaration)
            .first()
            .filter(|name| name.kind == SHORTHAND)
            .and_then(|name| first_identifier(name))
            .and_then(|token| self.files.binding_of(file, token))
            .is_some_and(|binding| self.sealed(file, &binding))
    }

    fn loop_bound(&self, file: FileId, looping: &SyntaxNode) -> bool {
        first_of(&parts(looping), "singleVariableDeclaration")
            .and_then(|bound| first_of(&parts(bound), "variableDeclaration"))
            .is_some_and(|declaration| self.declared(file, declaration))
    }

    fn literal(&self, file: FileId, element: &SyntaxNode, onward: &dyn Fn(&SyntaxNode) -> bool) -> bool {
        let mut node = Some(element);
        for _ in 0..LITERAL_LEVELS {
            node = node.and_then(|current| self.files.parent(file, current));
            if let Some(holder) = node.filter(|current| current.kind == SINGLE) {
                return onward(holder);
            }
        }
        false
    }
}

/// Reads and the holders that consume a value.
impl<'a> Program<'a> {
    fn uses_read(&self, file: FileId, binding: &Binding) -> bool {
        let scopes = self.files.index(file).scopes.clone();
        scopes.uses_of(binding).into_iter().all(|use_site| self.reads(file, binding, use_site))
    }

    fn reads(&self, file: FileId, binding: &Binding, use_site: &NameReference) -> bool {
        if use_site.span.start_offset() == binding.declaration.start_offset() {
            return true;
        }
        if use_site.access != ReferenceAccess::Read {
            return false;
        }
        self.files
            .name_at(file, use_site.span)
            .and_then(|token| self.holder(file, token))
            .is_some_and(|holder| self.consumed(file, holder, 0))
    }

    /// The expression that is the name, or the shorthand property that holds it.
    fn holder(&self, file: FileId, token: &SyntaxNode) -> Option<&'a SyntaxNode> {
        let mut node = self.files.parent(file, token);
        for _ in 0..NAME_LEVELS {
            let current = node?;
            if shapes::name(current).is_some_and(|name| ptr::eq(name, token)) || current.kind == SHORTHAND {
                return Some(current);
            }
            node = self.files.parent(file, current);
        }
        None
    }

    fn consumed(&self, file: FileId, current: &SyntaxNode, depth: usize) -> bool {
        let parent = self.files.parent(file, current);
        let Some(parent) = parent.filter(|_| depth <= MAX_DEPTH && self.spend()) else {
            return false;
        };
        let role = role_of(parent, current);
        role != Role::Mutation && (self.primitive(file, current) || self.followed(file, current, parent, role, depth))
    }

    fn followed(&self, file: FileId, current: &SyntaxNode, parent: &SyntaxNode, role: Role, depth: usize) -> bool {
        let onward = |node: &SyntaxNode| self.consumed(file, node, depth + 1);
        match role {
            Role::Consumed => true,
            Role::Pass | Role::Member => onward(parent),
            Role::Callee => self.called(file, current, parent, &onward),
            Role::Argument => self.argument(file, parent),
            Role::Initializer => self.declared(file, parent),
            Role::Iterable => self.loop_bound(file, parent),
            Role::Element => self.literal(file, parent, &onward),
            Role::Mutation | Role::Reject => false,
        }
    }
}

/// Calls that seal or consume a value.
impl<'a> Program<'a> {
    fn primitive(&self, file: FileId, expression: &SyntaxNode) -> bool {
        let scratch = Values::new(self);
        let terms = scratch.of(file, expression, 0);
        scratch.reentries() == 0 && terms.is_some_and(|terms| !terms.iter().any(shapes::structure))
    }

    fn called(&self, file: FileId, callee: &SyntaxNode, call: &SyntaxNode, onward: &dyn Fn(&SyntaxNode) -> bool) -> bool {
        let (Some(member), Some(shape)) = (shapes::member(callee), shapes::call(call)) else {
            return false;
        };
        if ELEMENT_METHODS.contains(&member.name.as_str()) {
            return self.callback_sealed(file, &shape) && onward(call);
        }
        self.holds_functions(file, &member)
    }

    fn holds_functions(&self, file: FileId, member: &Member<'_>) -> bool {
        let scratch = Values::new(self);
        let properties = scratch.properties(file, member, 0);
        scratch.reentries() == 0 && properties.is_some_and(|found| found.iter().all(function))
    }

    /// Whether the callback of `find`, `findLast` or `at` cannot change the array it reads.
    pub(super) fn callback_sealed(&self, file: FileId, call: &Call<'_>) -> bool {
        if shapes::member(call.callee).is_some_and(|method| method.name == "at") {
            return true;
        }
        let Some(first) = call.arguments.first() else {
            return false;
        };
        let callback = unwrap(shapes::value_of(first));
        let inner = parts(callback);
        let arrow = (inner.len() == 1 && inner[0].kind == ANONYMOUS)
            .then(|| first_of(&parts(inner[0]), "arrowFunctionDeclaration"))
            .flatten();
        let Some(parameters) = arrow.and_then(|arrow| first_of(&parts(arrow), "arrowFunctionParameters")) else {
            return false;
        };
        self.files
            .bindings(file)
            .iter()
            .filter(|binding| {
                parameters.span.start_offset() <= binding.declaration.start_offset()
                    && binding.declaration.end_offset() <= parameters.span.end_offset()
            })
            .all(|binding| self.sealed(file, binding))
    }
}

/// Whether a property value is a function that does not read `this`, or a call.
fn function(term: &Term<'_>) -> bool {
    let expression = unwrap(term.expression);
    if expression.kind == PROPERTY {
        return !uses_this(expression);
    }
    let inner = parts(expression);
    let literal = inner.len() == 1 && inner[0].kind == ANONYMOUS;
    literal && !uses_this(expression) || shapes::call(expression).is_some()
}

fn uses_this(node: &SyntaxNode) -> bool {
    if node.children.is_empty() {
        return text(node) == "this";
    }
    node.children.iter().any(uses_this)
}
