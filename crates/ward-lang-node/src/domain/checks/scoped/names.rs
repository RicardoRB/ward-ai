//! The scoped checks of single names: labels named like variables, computed namespace accesses,
//! unused parameters and variables that are read but never assigned.

use super::jsx_ref::ref_names;
use super::super::union_types::union_members;
use super::support::{ViewedCheck, child, covers, fill, first_identifier_leaf, has_child, nodes_of, sort_by_start, text};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::scope::{
    Binding, BindingFlag, BindingKind, ReferenceAccess, Scope, ScopeKind, UnitScopes,
};
use ward_analysis_engine::domain::check::{ScopeView, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

/// Reports a label that has the name of a variable visible where the label is, like ESLint
/// `no-label-var`. The variables of the enclosing scopes count, not those of sibling blocks.
#[derive(Debug, Clone)]
pub struct LabelVarCheck {
    message: String,
}

impl LabelVarCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

/// The innermost scope that holds the span: the largest id among those holding it.
fn innermost<'s>(scopes: &'s UnitScopes, span: &Span) -> Option<&'s Scope> {
    scopes
        .scopes()
        .iter()
        .filter(|scope| super::support::covers(&scope.span, span))
        .max_by_key(|scope| scope.id)
}

/// Whether a scope or one of its enclosing scopes declares the name.
fn declares(scopes: &UnitScopes, start: Option<&Scope>, name: &str) -> bool {
    let mut current = start;
    while let Some(scope) = current {
        if scope.bindings.iter().any(|binding| binding.name == name) {
            return true;
        }
        current = scopes.parent(scope);
    }
    false
}

impl ViewedCheck for LabelVarCheck {
    fn scoped(&self, root: &SyntaxNode, _unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let scopes = view.scopes();
        visits(root, &|kind| kind == "labelledStatement")
            .into_iter()
            .filter(|visit| {
                visit
                    .node
                    .children
                    .iter()
                    .find(|child| child.kind == "identifier")
                    .is_some_and(|label| {
                        declares(scopes, innermost(scopes, &visit.node.span), &text(label))
                    })
            })
            .map(|visit| RuleMatch::at(visit.node.span, self.message.clone()))
            .collect()
    }
}

/// Reports a computed access, such as `ns["key"]` or `ns[key]`, to a name that resolves to a
/// namespace import. A dotted access is not reported, and a local that shadows the import
/// resolves to its own binding, so it is not reported either.
#[derive(Debug, Clone)]
pub struct NamespaceAccessCheck {
    message: String,
}

const EXPRESSION: &str = "singleExpression";

impl NamespaceAccessCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    /// The node indexes a value: a bracket after its base, or a name followed by an array literal.
    fn computed_access(node: &SyntaxNode) -> bool {
        let parts = &node.children;
        has_child(node, "'['")
            || parts.len() == 2
            && parts[1].kind == EXPRESSION
            && has_child(&parts[1], "arrayLiteral")
    }

    fn is_namespace(binding: &Binding) -> bool {
        binding.kind == BindingKind::Import
            && binding
                .origin
                .as_ref()
                .is_some_and(|origin| origin.member == "*")
    }
}

impl ViewedCheck for NamespaceAccessCheck {
    fn scoped(&self, root: &SyntaxNode, _unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let by_span: HashMap<(usize, usize), &Binding> = view
            .scopes()
            .references()
            .iter()
            .filter_map(|reference| {
                let key = (reference.span.start_offset(), reference.span.end_offset());
                Some(key).zip(reference.resolved.as_ref())
            })
            .collect();
        let resolves = |node: &SyntaxNode| {
            node.children.first().is_some_and(|base| {
                by_span
                    .get(&(base.span.start_offset(), base.span.end_offset()))
                    .is_some_and(|binding| Self::is_namespace(binding))
            })
        };
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter(|visit| Self::computed_access(visit.node) && resolves(visit.node))
            .map(|visit| RuleMatch::at(visit.node.span, self.message.clone()))
            .collect()
    }
}

/// Reports each function or arrow parameter that nothing reads and that no later parameter reads
/// either (after-used, so `(key, value) => value` is accepted), except the parameters of an
/// overload signature and those of an `async` function whose last parameter is `done`, which
/// Fastify counts to reject the hook. A name that starts with `_` is left alone, and with
/// `ignore_rest_siblings` every destructured parameter is skipped.
#[derive(Debug, Clone)]
pub struct UnusedParameterCheck {
    ignore_rest_siblings: bool,
    message: String,
}

/// Whether the function that starts at `start` is declared `async`, as the text around it says.
fn is_async_at(text: &str, start: usize) -> bool {
    text.get(start..).is_some_and(|rest| rest.starts_with("async"))
        || text.get(..start).is_some_and(|before| before.trim_end().ends_with("async"))
}

impl UnusedParameterCheck {
    /// The check; `{value}` in the message is the parameter's name.
    #[must_use]
    pub const fn new(ignore_rest_siblings: bool, message: String) -> Self {
        Self {
            ignore_rest_siblings,
            message,
        }
    }

    fn unused(&self, binding: &Binding, scopes: &UnitScopes) -> bool {
        binding.kind == BindingKind::Parameter
            && !binding.has(BindingFlag::TypeOnly)
            && !binding.has(BindingFlag::ParameterProperty)
            && !binding.name.starts_with('_')
            && !(self.ignore_rest_siblings && binding.has(BindingFlag::Destructured))
            && !Self::read(binding, scopes)
    }

    fn read(binding: &Binding, scopes: &UnitScopes) -> bool {
        scopes
            .uses_of(binding)
            .iter()
            .any(|use_| use_.access != ReferenceAccess::Write)
    }

    /// After-used: a plain parameter followed by a used parameter is left alone.
    fn reported<'b>(&self, bindings: &'b [Binding], scopes: &UnitScopes, asynchronous: bool) -> Vec<&'b Binding> {
        let parameters: Vec<&Binding> = bindings
            .iter()
            .filter(|binding| binding.kind == BindingKind::Parameter)
            .collect();
        if asynchronous && parameters.last().is_some_and(|last| last.name == "done") {
            return Vec::new();
        }
        let last_used = parameters
            .iter()
            .filter(|binding| Self::read(binding, scopes))
            .map(|binding| binding.declaration.start_offset())
            .max();
        parameters
            .into_iter()
            .filter(|binding| self.unused(binding, scopes))
            .filter(|binding| {
                binding.has(BindingFlag::Destructured)
                    || last_used.is_none_or(|last| binding.declaration.start_offset() > last)
            })
            .collect()
    }
}

impl ViewedCheck for UnusedParameterCheck {
    fn scoped(&self, _root: &SyntaxNode, unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let scopes = view.scopes();
        let mut found: Vec<RuleMatch> = scopes
            .scopes()
            .iter()
            .filter(|scope| matches!(scope.kind, ScopeKind::Function | ScopeKind::Lambda))
            .filter(|scope| !scope.open)
            .flat_map(|scope| self.reported(&scope.bindings, scopes, is_async_at(unit.text(), scope.span.start_offset())))
            .map(|binding| RuleMatch::at(binding.declaration, fill(&self.message, &binding.name)))
            .collect();
        sort_by_start(&mut found);
        found
    }
}

/// Reports a `let` or `var` declared without a value, never assigned and still read, like ESLint
/// `no-unassigned-vars`; `{value}` in the message is the name. In a file whose JSX creates DOM
/// elements, `ref={name}` assigns the element to the name.
#[derive(Debug, Clone)]
pub struct UnassignedVarsCheck {
    message: String,
}

const VARIABLE_LIST: &str = "variableDeclarationList";
const DECLARATION: &str = "variableDeclaration";
const ARRAY: &str = "arrayLiteral";
const OBJECT: &str = "objectLiteral";

impl UnassignedVarsCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn collect(node: &SyntaxNode, out: &mut BTreeMap<usize, Span>) {
        if Self::is_ambient(node) {
            return;
        }
        let listed = matches!(node.kind.as_str(), VARIABLE_LIST | "variableStatement");
        if listed && Self::is_variable_node(node) {
            for declaration in Self::declarations(node) {
                if let Some(span) = Self::declarator(declaration) {
                    out.insert(span.start_offset(), span);
                }
            }
        }
        for child in &node.children {
            Self::collect(child, out);
        }
    }

    /// A `declare` variable, module or global block holds names that are never assigned here.
    fn is_ambient(node: &SyntaxNode) -> bool {
        matches!(node.kind.as_str(), "variableStatement" | "namespaceDeclaration")
            && node
                .children
                .iter()
                .any(|child| child.children.is_empty() && text(child) == "declare")
    }

    /// The declarations of a list, or of a statement's lists; the modifier may sit on either.
    fn declarations(node: &SyntaxNode) -> Vec<&SyntaxNode> {
        let mut found = Vec::new();
        if node.kind == DECLARATION {
            found.push(node);
        }
        for child in &node.children {
            if child.kind == VARIABLE_LIST || child.kind == DECLARATION {
                found.extend(Self::declarations(child));
            }
        }
        found
    }

    /// A `let` or `var` declaration, which holds its modifier on the statement or on its list.
    fn is_variable_node(node: &SyntaxNode) -> bool {
        node.children
            .iter()
            .any(|child| child.kind == "varModifier" && text(child) != "const")
    }

    fn is_pattern(child: &SyntaxNode) -> bool {
        child.kind == ARRAY
            || child.kind == OBJECT
            || child.kind == "assignable"
            && child
                .children
                .iter()
                .any(|c| c.kind == ARRAY || c.kind == OBJECT)
    }

    /// The identifier of a declaration without an initializer, when it is a plain name.
    fn declarator(declaration: &SyntaxNode) -> Option<Span> {
        let valued = declaration
            .children
            .iter()
            .any(|child| child.children.is_empty() && text(child) == "=");
        let pattern = declaration.children.iter().any(Self::is_pattern);
        if valued || pattern {
            return None;
        }
        first_identifier_leaf(declaration).map(|leaf| leaf.span)
    }

    /// Whether the binding is read somewhere and written nowhere; its own name is not a use, and a
    /// reference at one of `assigned` writes it.
    fn read_only(scopes: &UnitScopes, binding: &Binding, assigned: &BTreeSet<usize>) -> bool {
        let mut read = false;
        for reference in scopes.references() {
            let declaration = reference.span.start_offset() == binding.declaration.start_offset();
            if !declaration && reference.resolved.as_ref() == Some(binding) {
                if reference.access == ReferenceAccess::Write || assigned.contains(&reference.span.start_offset()) {
                    return false;
                }
                read |= reference.access == ReferenceAccess::Read;
            }
        }
        read
    }
}

impl ViewedCheck for UnassignedVarsCheck {
    fn scoped(&self, root: &SyntaxNode, unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let scopes = view.scopes();
        let mut declarators = BTreeMap::new();
        if !unit.path().ends_with(".d.ts") {
            Self::collect(root, &mut declarators);
        }
        let assigned = if view.creates_dom_from_jsx(unit, root) { ref_names(root) } else { BTreeSet::new() };
        declarators
            .values()
            .filter_map(|identifier| {
                scopes
                    .bindings()
                    .into_iter()
                    .find(|binding| {
                        binding.kind == BindingKind::Variable
                            && binding.declaration.start_offset() == identifier.start_offset()
                    })
                    .filter(|binding| Self::read_only(scopes, binding, &assigned))
                    .map(|binding| RuleMatch::at(*identifier, fill(&self.message, &binding.name)))
            })
            .collect()
    }
}

/// The type aliases of a file, by the offset of the declared name, and the names that the types
/// of the file read.
struct Aliases<'t> {
    declared: BTreeMap<usize, &'t SyntaxNode>,
    read: BTreeMap<usize, usize>,
}

impl<'t> Aliases<'t> {
    fn read(root: &'t SyntaxNode, scopes: &UnitScopes) -> Self {
        let declared = nodes_of(root, "typeAliasDeclaration")
            .into_iter()
            .filter_map(|alias| Some((first_identifier_leaf(alias)?.span.start_offset(), child(alias, "type_")?)))
            .collect();
        let read = scopes
            .references()
            .iter()
            .filter_map(|reference| {
                let binding = reference.resolved.as_ref()?;
                Some((reference.span.start_offset(), binding.declaration.start_offset()))
            })
            .collect();
        Self { declared, read }
    }

    /// Whether no member of `ty`, aliases of the file opened, holds `undefined`.
    fn excludes_undefined(&self, ty: &SyntaxNode, seen: &mut BTreeSet<usize>) -> bool {
        union_members(ty).into_iter().all(|member| {
            if matches!(text(member).as_str(), "undefined" | "any" | "unknown" | "void") {
                return false;
            }
            let alias = self.read.get(&member.span.start_offset()).filter(|at| seen.insert(**at));
            alias.and_then(|at| self.declared.get(at)).is_none_or(|aliased| self.excludes_undefined(aliased, seen))
        })
    }
}

/// The parts of the file that may not run when what holds them does.
fn conditional_parts(node: &SyntaxNode, found: &mut Vec<Span>) {
    let parts = node.children.iter();
    match node.kind.as_str() {
        "functionBody" | "arrowFunctionBody" | "iterationStatement" | "caseClause" | "defaultClause"
        | "catchProduction" => found.push(node.span),
        // without an `else` that may run, a branch is not sure; `try` may stop half way
        "ifStatement" => found.extend(parts.filter(|part| part.kind == "statement").map(|part| part.span)),
        "tryStatement" => found.extend(parts.filter(|part| part.kind == "block").map(|part| part.span)),
        "singleExpression" => {
            let lazy = node.children.iter().position(|part| matches!(text_of_token(part), "?" | "&&" | "||" | "??"));
            found.extend(lazy.into_iter().flat_map(|at| &node.children[at + 1..]).map(|part| part.span));
        }
        _ => {}
    }
    node.children.iter().for_each(|child| conditional_parts(child, found));
}

/// The text of an operator, which is a token or a node around one.
fn text_of_token(node: &SyntaxNode) -> &str {
    match node.children.as_slice() {
        [] => node.kind.trim_matches('\''),
        [only] => text_of_token(only),
        _ => "",
    }
}

/// Whether the code at `write` has run whenever the code at `read` does.
fn surely_runs(branches: &[Span], write: &Span, read: &Span) -> bool {
    branches.iter().filter(|part| covers(part, write)).all(|part| covers(part, read))
}

/// Reports `value! ?? fallback`, like typescript-eslint `no-non-null-asserted-nullish-coalescing`. The
/// `!` is left out where the compiler needs it to read the variable at all: a variable typed without
/// `undefined`, declared without a value or `!`, and read in its own function before any assignment.
#[derive(Debug, Clone)]
pub struct AssertedNullishCheck {
    message: String,
}

impl AssertedNullishCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    /// The names declared without a value that the compiler refuses to read before an assignment,
    /// by the offset of the name.
    fn unreadable(node: &SyntaxNode, aliases: &Aliases, found: &mut BTreeSet<usize>) {
        if node.kind == DECLARATION
            && !node.children.iter().any(|child| text(child) == "!")
            && child(node, "typeAnnotation")
                .and_then(|annotation| child(annotation, "type_"))
                .is_some_and(|ty| aliases.excludes_undefined(ty, &mut BTreeSet::new()))
                && let Some(name) = first_identifier_leaf(node)
        {
            found.insert(name.span.start_offset());
        }
        for child in &node.children {
            Self::unreadable(child, aliases, found);
        }
    }

    /// Whether the use is in a function inside the one that declares the binding.
    fn in_closure(scopes: &UnitScopes, from: usize, declaring: usize) -> bool {
        let mut current = Some(from);
        while let Some(scope) = current.filter(|id| *id != declaring).and_then(|id| scopes.scopes().get(id)) {
            if matches!(scope.kind, ScopeKind::Function | ScopeKind::Lambda) {
                return true;
            }
            current = scope.parent;
        }
        false
    }

    /// The operand of `operand! ?? fallback`, when `node` is one.
    fn asserted(node: &SyntaxNode) -> Option<&SyntaxNode> {
        let [left, operator, _] = node.children.as_slice() else {
            return None;
        };
        let [operand, bang] = left.children.as_slice() else {
            return None;
        };
        (text(operator) == "??" && text(bang) == "!").then_some(operand)
    }
}

impl ViewedCheck for AssertedNullishCheck {
    fn scoped(&self, root: &SyntaxNode, _unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let mut unvalued = BTreeMap::new();
        UnassignedVarsCheck::collect(root, &mut unvalued);
        let scopes = view.scopes();
        let mut unreadable = BTreeSet::new();
        Self::unreadable(root, &Aliases::read(root, scopes), &mut unreadable);
        let mut branches = Vec::new();
        conditional_parts(root, &mut branches);
        // a declaration is a reference of its own name, so it is no write before the operand
        let needed = |operand: &SyntaxNode| {
            let Some(reference) = scopes.references().iter().find(|reference| reference.span == operand.span) else {
                return false;
            };
            reference.resolved.as_ref().is_some_and(|binding| {
                let declared = binding.declaration.start_offset();
                unvalued.contains_key(&declared)
                    && unreadable.contains(&declared)
                    && !Self::in_closure(scopes, reference.scope, binding.scope)
                    && !scopes.uses_of(binding).iter().any(|other| {
                        other.access == ReferenceAccess::Write
                            && other.span.start_offset() != declared
                            && other.span.start_offset() < operand.span.start_offset()
                            && surely_runs(&branches, &other.span, &operand.span)
                    })
            })
        };
        nodes_of(root, "singleExpression")
            .into_iter()
            .filter(|node| Self::asserted(node).is_some_and(|operand| !needed(operand)))
            .map(|node| RuleMatch::at(node.span, self.message.clone()))
            .collect()
    }
}
