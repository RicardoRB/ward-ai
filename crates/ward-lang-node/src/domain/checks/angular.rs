//! The checks of Angular classes that read the members and the decorators of one class: the order
//! of the lifecycle methods, an input and an output that make a model, the size of the inline
//! declarations of a component and a `takeUntilDestroyed()` call that has no injection context.

use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::{first_leaf, leaf_text, leaves, text, visits};

/// The most lines of an inline template or styles, and of inline animations.
const MAX_TEMPLATE_LINES: usize = 3;
const MAX_ANIMATION_LINES: usize = 15;

pub(super) const CLASS: &str = "classDeclaration";
pub(super) const ELEMENT: &str = "classElement";
pub(super) const MEMBER: &str = "propertyMemberDeclaration";
pub(super) const DECORATOR: &str = "decorator";
pub(super) const SINGLE: &str = "singleExpression";

/// The decorators that make a class an Angular building block.
const ANGULAR_CLASSES: [&str; 5] = ["Component", "Directive", "Injectable", "Pipe", "NgModule"];

/// The lifecycle methods in the order Angular calls them.
const LIFECYCLE: [&str; 8] = [
    "ngOnChanges",
    "ngOnInit",
    "ngDoCheck",
    "ngAfterContentInit",
    "ngAfterContentChecked",
    "ngAfterViewInit",
    "ngAfterViewChecked",
    "ngOnDestroy",
];

/// The module of `takeUntilDestroyed`.
const INTEROP: &str = "@angular/core/rxjs-interop";

pub(super) fn child<'t>(node: &'t SyntaxNode, kind: &str) -> Option<&'t SyntaxNode> {
    node.children.iter().find(|part| part.kind == kind)
}

/// The names of the decorators of a class or of a class element.
pub(super) fn decorator_names(owner: &SyntaxNode) -> Vec<String> {
    let Some(list) = child(owner, "decoratorList") else {
        return Vec::new();
    };
    list.children
        .iter()
        .filter(|part| part.kind == DECORATOR)
        .filter_map(|decorator| {
            visits(decorator, &|kind| kind == "decoratorMemberExpression")
                .first()
                .map(|visit| text(visit.node))
        })
        .collect()
}

pub(super) fn elements(class: &SyntaxNode) -> Vec<&SyntaxNode> {
    child(class, "classTail")
        .map(|tail| tail.children.iter().filter(|part| part.kind == ELEMENT).collect())
        .unwrap_or_default()
}

/// The node that names a class element: the first `propertyName` before any initializer.
pub(super) fn element_name(element: &SyntaxNode) -> Option<&SyntaxNode> {
    let member = child(element, MEMBER)?;
    first_of_kind(member, "propertyName")
}

pub(super) fn first_of_kind<'t>(node: &'t SyntaxNode, kind: &str) -> Option<&'t SyntaxNode> {
    if node.kind == kind {
        return Some(node);
    }
    node.children.iter().find_map(|part| first_of_kind(part, kind))
}

pub(super) fn is_method(element: &SyntaxNode) -> bool {
    child(element, MEMBER).is_some_and(|member| child(member, "callSignature").is_some())
}

pub(super) fn angular_classes(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    visits(root, &|kind| kind == CLASS)
        .into_iter()
        .map(|visit| visit.node)
        .filter(|class| decorator_names(class).iter().any(|name| ANGULAR_CLASSES.contains(&name.as_str())))
        .collect()
}

/// A lifecycle method that stands before one Angular calls earlier.
#[must_use]
pub fn unsorted_lifecycle_methods(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Span> {
    angular_classes(root)
        .into_iter()
        .flat_map(|class| {
            let mut highest = 0;
            let mut found = Vec::new();
            for element in elements(class).into_iter().filter(|element| is_method(element)) {
                let Some(name) = element_name(element) else { continue };
                let Some(rank) = LIFECYCLE.iter().position(|hook| *hook == text(name)) else {
                    continue;
                };
                if rank < highest {
                    found.push(name.span);
                }
                highest = highest.max(rank);
            }
            found
        })
        .collect()
}

/// An `@Input()` of a component or directive whose name followed by `Change` is an `@Output()`.
#[must_use]
pub fn input_output_pairs(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Span> {
    angular_classes(root)
        .into_iter()
        .filter(|class| {
            decorator_names(class).iter().any(|name| matches!(name.as_str(), "Component" | "Directive"))
        })
        .flat_map(|class| {
            let named = |decorator: &str| -> Vec<(String, Span)> {
                elements(class)
                    .into_iter()
                    .filter(|element| decorator_names(element).iter().any(|name| name == decorator))
                    // `model()` takes no transform, so such an input is no half of a model
                    .filter(|element| !transforms(element))
                    .filter_map(|element| element_name(element).map(|name| (text(name), name.span)))
                    .collect()
            };
            let outputs = named("Output");
            named("Input")
                .into_iter()
                .filter(|(name, _)| outputs.iter().any(|(output, _)| *output == format!("{name}Change")))
                .map(|(_, span)| span)
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Whether a decorator of `element` sets a `transform`.
fn transforms(element: &SyntaxNode) -> bool {
    element
        .children
        .iter()
        .filter(|child| child.kind == "decoratorList")
        .flat_map(|list| visits(list, &|kind| kind == "propertyName"))
        .any(|name| text(name.node) == "transform")
}

fn lines_of(node: &SyntaxNode) -> usize {
    node.span.end_line() - node.span.start_line() + 1
}

/// The largest line count of the inline `template`, `styles` and `animations` of a component.
fn limit_of(property: &str) -> Option<usize> {
    match property {
        "template" | "styles" => Some(MAX_TEMPLATE_LINES),
        "animations" => Some(MAX_ANIMATION_LINES),
        _ => None,
    }
}

/// A component whose inline template or styles hold more than three lines, or whose inline
/// animations hold more than fifteen.
#[must_use]
pub fn large_inline_declarations(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Span> {
    visits(root, &|kind| kind == DECORATOR)
        .into_iter()
        .filter(|visit| {
            visit.parent().is_some_and(|list| list.kind == "decoratorList")
                && first_of_kind(visit.node, "decoratorMemberExpression").is_some_and(|name| text(name) == "Component")
        })
        .filter_map(|visit| first_of_kind(visit.node, "objectLiteral"))
        .flat_map(|object| {
            object
                .children
                .iter()
                .filter(|part| part.kind == "propertyAssignment")
                .filter_map(|property| {
                    let name = child(property, "propertyName")?;
                    let limit = limit_of(&text(name))?;
                    let value = child(property, SINGLE)?;
                    (lines_of(value) > limit).then_some(name.span)
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Whether the file imports `takeUntilDestroyed` from the interop module.
fn imports_take_until_destroyed(root: &SyntaxNode) -> bool {
    visits(root, &|kind| kind == "importStatement").into_iter().any(|visit| {
        let tokens = leaves(visit.node);
        tokens.iter().any(|token| leaf_text(token).trim_matches(['\'', '"']) == INTEROP)
            && tokens.iter().any(|token| leaf_text(token) == "takeUntilDestroyed")
    })
}

fn is_bare_call(node: &SyntaxNode) -> bool {
    let [callee, arguments] = node.children.as_slice() else {
        return false;
    };
    arguments.kind == "arguments"
        && !arguments.children.iter().any(|part| part.kind == "argumentList")
        && callee.kind == SINGLE
        && first_leaf(callee).is_some_and(|token| leaf_text(token) == "takeUntilDestroyed")
        && text(callee) == "takeUntilDestroyed"
}

/// Whether the call sits in a method body of a class, which Angular runs outside the injection
/// context. A constructor, a field initializer and a function outside a class are left alone.
fn in_method_body(ancestors: &[&SyntaxNode]) -> bool {
    let Some(position) = ancestors.iter().rposition(|part| part.kind == ELEMENT) else {
        return false;
    };
    child(ancestors[position], MEMBER)
        .is_some_and(|member| child(member, "callSignature").is_some() && child(member, "functionBody").is_some())
}

/// Whether the innermost function around the call is one that Angular runs in an injection context:
/// the callback of `runInInjectionContext`, a `useFactory`, or the `factory` of a token. A function
/// that is `async` leaves the context at its first `await`, so it does not count.
fn in_context_callback(ancestors: &[&SyntaxNode]) -> bool {
    let Some(position) = ancestors.iter().rposition(|part| matches!(part.kind.as_str(), "anonymousFunction" | "functionDeclaration")) else {
        return false;
    };
    let function = ancestors[position];
    if leaves(function).first().is_some_and(|token| leaf_text(token) == "async") || position < 2 {
        return false;
    }
    // `anonymousFunction` sits in a `singleExpression`, which is an argument or a property value
    let holder = ancestors[position - 2];
    match holder.kind.as_str() {
        "propertyAssignment" => holder.children.first().is_some_and(|name| matches!(text(name).as_str(), "useFactory" | "factory")),
        "argument" => position >= CALL_ABOVE && is_context_runner(ancestors[position - CALL_ABOVE]),
        _ => false,
    }
}

/// How far above a function argument its call stands: its expression, argument, list and
/// arguments lie between.
const CALL_ABOVE: usize = 5;

/// Whether `call` is `runInInjectionContext(..)`.
fn is_context_runner(call: &SyntaxNode) -> bool {
    call.children.first().is_some_and(|callee| text(callee) == "runInInjectionContext")
}

/// A call `takeUntilDestroyed()` without a destroy reference inside a method of a class.
#[must_use]
pub fn implicit_take_until_destroyed(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Span> {
    if !imports_take_until_destroyed(root) {
        return Vec::new();
    }
    visits(root, &|kind| kind == SINGLE)
        .into_iter()
        .filter(|visit| {
            let chain = visit.chain();
            is_bare_call(visit.node) && in_method_body(&chain) && !in_context_callback(&chain)
        })
        .map(|visit| visit.node.span)
        .collect()
}

/// The functions of `@angular/core` and its interop module whose result is a signal that is read by
/// calling it.
const SIGNAL_FACTORIES: [&str; 8] =
    ["signal", "computed", "input", "model", "linkedSignal", "viewChild", "contentChild", "toSignal"];

/// The names the file imports from the Angular core modules.
pub(super) fn core_imports(root: &SyntaxNode) -> Vec<String> {
    visits(root, &|kind| kind == "importStatement")
        .into_iter()
        .filter(|visit| {
            leaves(visit.node)
                .iter()
                .any(|token| matches!(leaf_text(token).trim_matches(['\'', '"']), "@angular/core" | "@angular/core/rxjs-interop"))
        })
        .flat_map(|visit| leaves(visit.node).into_iter().map(|token| leaf_text(token).to_owned()).collect::<Vec<_>>())
        .collect()
}

/// The properties of the class that a signal factory initializes, by name.
fn signal_properties(class: &SyntaxNode, imported: &[String]) -> Vec<String> {
    elements(class)
        .into_iter()
        .filter(|element| !is_method(element))
        .filter_map(|element| {
            let initializer = child(child(element, MEMBER)?, "initializer")?;
            let call = child(initializer, SINGLE)?;
            let callee = text(call.children.first().filter(|_| call.children.len() == 2)?);
            let factory = callee.strip_suffix(".required").unwrap_or(&callee);
            (SIGNAL_FACTORIES.contains(&factory) && imported.iter().any(|name| name == factory))
                .then(|| element_name(element).map(text))?
        })
        .collect()
}

/// The operands that a condition reads as true or false: the test of an `if`, a `while` and a
/// conditional, the operand of `!` and the left side of `&&` and `||`.
fn tested<'t>(node: &'t SyntaxNode, found: &mut Vec<&'t SyntaxNode>) {
    let kids = node.children.as_slice();
    let operand = match (node.kind.as_str(), kids) {
        ("ifStatement" | "whileStatement" | "doWhileStatement", _) => {
            child(node, "expressionSequence").and_then(|test| test.children.first())
        }
        (SINGLE, [test, mark, ..]) if mark.kind == "'?'" => Some(test),
        (SINGLE, [mark, operand]) if mark.kind == "'!'" => Some(operand),
        (SINGLE, [left, mark, _]) if matches!(mark.kind.as_str(), "'&&'" | "'||'") => Some(left),
        _ => None,
    };
    found.extend(operand);
    node.children.iter().for_each(|part| tested(part, found));
}

/// Whether the expression is `this.name` for one of the names, and nothing more.
fn reads_property(node: &SyntaxNode, names: &[String]) -> bool {
    let [owner, dot, name] = node.children.as_slice() else {
        return false;
    };
    node.kind == SINGLE
        && dot.kind == "'.'"
        && text(owner) == "this"
        && names.iter().any(|property| *property == text(name))
}

/// A signal of the class that a condition reads without calling it: the signal function is always
/// truthy, so the condition never changes.
#[must_use]
pub fn uncalled_signals(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Span> {
    let imported = core_imports(root);
    if imported.is_empty() {
        return Vec::new();
    }
    visits(root, &|kind| kind == CLASS)
        .into_iter()
        .flat_map(|visit| {
            let names = signal_properties(visit.node, &imported);
            let mut operands = Vec::new();
            if !names.is_empty() {
                tested(visit.node, &mut operands);
            }
            operands
                .into_iter()
                .filter(|operand| reads_property(operand, &names))
                .map(|operand| operand.span)
                .collect::<Vec<_>>()
        })
        .collect()
}
