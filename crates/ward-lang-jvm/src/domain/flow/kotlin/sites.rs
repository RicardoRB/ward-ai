//! The flow sites of Kotlin nodes: calls and constructor calls, property reads (with the Java
//! getter they compile to), extension and conversion calls on a receiver, and annotated parameters.

use super::super::calls::{PROPERTY, is_standard_property};
use super::super::types::TypeNames;
use super::calls::{
    OTHER_BODIES, arguments_of, called_name, created_type, erased_nullability, is_constructor,
    java_getter, name_of, starts_with_call,
};
use super::file_types::{FileTypes, factory_type};
use super::syntax::{between, child, children, has_token, parts, text, token_text};
use super::view::View;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use ward_analysis_api::domain::ir::{FlowSite, FlowSiteKind, FlowSites, Span, SyntaxNode};

const CONVERSIONS: [&str; 23] = [
    "toInt",
    "toIntOrNull",
    "toLong",
    "toLongOrNull",
    "toShort",
    "toShortOrNull",
    "toByte",
    "toByteOrNull",
    "toDouble",
    "toDoubleOrNull",
    "toFloat",
    "toFloatOrNull",
    "toBoolean",
    "toBooleanStrict",
    "toBooleanStrictOrNull",
    "toBigDecimal",
    "toBigDecimalOrNull",
    "toBigInteger",
    "toBigIntegerOrNull",
    "toUInt",
    "toUIntOrNull",
    "toULong",
    "toULongOrNull",
];

fn site(
    kind: FlowSiteKind,
    name: &str,
    qualifier: &str,
    receiver_type: Option<String>,
    arguments: Vec<Span>,
    span: Span,
) -> FlowSite {
    FlowSite {
        kind,
        name: name.into(),
        qualifier: qualifier.into(),
        receiver_type: receiver_type.map(Into::into),
        annotations: Default::default(),
        arguments: arguments.into(),
        span,
    }
}

/// The sites of the nodes of one body.
pub(super) struct Sites {
    view: Rc<RefCell<View>>,
    state: RefCell<State>,
}

/// What the body says about a name, in `declared` and `constructed`, hides what `file` says.
struct State {
    types: Rc<TypeNames>,
    file: Rc<FileTypes>,
    declared: HashMap<String, String>,
    constructed: HashMap<String, String>,
}

/// Where a call chain starts and the receiver written before the current link.
#[derive(Clone, Copy)]
struct Chain {
    start: Span,
    receiver: Option<Span>,
}

impl Sites {
    /// The sites of one body of a file whose names `file` describes.
    pub(super) fn new(types: Rc<TypeNames>, view: Rc<RefCell<View>>, file: Rc<FileTypes>) -> Self {
        Self {
            view,
            state: RefCell::new(State {
                types,
                file,
                declared: HashMap::new(),
                constructed: HashMap::new(),
            }),
        }
    }
}

impl FlowSites for Sites {
    fn of(&self, node: &SyntaxNode) -> Vec<FlowSite> {
        let mut found = Vec::new();
        self.state.borrow_mut().walk(node, &mut found);
        let view = self.view.borrow();
        found.retain(|site| view.shows(site.span));
        found
    }
}

/// The sites of a shared body, for the builder.
pub(super) struct SharedSites(pub(super) Rc<Sites>);

impl FlowSites for SharedSites {
    fn of(&self, node: &SyntaxNode) -> Vec<FlowSite> {
        self.0.of(node)
    }
}

/// Walking expressions for sites.
impl State {
    fn walk(&mut self, node: &SyntaxNode, found: &mut Vec<FlowSite>) {
        if OTHER_BODIES.contains(&node.kind.as_str()) {
            return;
        }
        match node.kind.as_str() {
            "postfixUnaryExpression" => self.chain(node, "", None, None, found),
            "functionValueParameters" => self.parameters(node, found),
            "variableDeclaration" => self.declare(node),
            "propertyDeclaration" => {
                self.construction(node);
                node.children.iter().for_each(|child| self.walk(child, found));
            }
            _ => node.children.iter().for_each(|child| self.walk(child, found)),
        }
    }

    fn construction(&mut self, property: &SyntaxNode) {
        let Some(variable) = child(property, "variableDeclaration") else {
            return;
        };
        if child(variable, "type").is_some() || !has_token(property, "val") {
            return;
        }
        let Some(name) = child(variable, "simpleIdentifier").map(text) else {
            return;
        };
        let inner = parts(property);
        for index in 0..inner.len().saturating_sub(1) {
            if token_text(inner[index]) == "=" {
                self.initialized(&name, inner[index + 1]);
            }
        }
    }

    fn initialized(&mut self, name: &str, initializer: &SyntaxNode) {
        let created = created_type(initializer);
        if !created.is_empty() {
            self.declared.insert(name.to_owned(), created.clone());
            self.constructed.insert(name.to_owned(), created);
            return;
        }
        if let Some(factory) = factory_type(&text(initializer), &self.types) {
            self.declared.insert(name.to_owned(), factory);
        } else if let Some(returned) = self.file.returns.get(&called_name(initializer)).cloned() {
            self.declared.insert(name.to_owned(), returned);
        }
    }

    fn chain(
        &mut self,
        node: &SyntaxNode,
        qualifier: &str,
        origin: Option<Span>,
        before: Option<Span>,
        found: &mut Vec<FlowSite>,
    ) {
        let inner = parts(node);
        let Some((atom, operations)) = inner.split_first() else {
            return;
        };
        let name = name_of(atom);
        let start = origin.unwrap_or(atom.span);
        let receiver = before.map(|last| between(start, last));
        let mut path = if name.is_empty() {
            self.walk(atom, found);
            text(atom)
        } else {
            if !qualifier.is_empty() && !starts_with_call(operations) {
                found.extend(self.reads(&name, qualifier, atom.span));
            }
            if qualifier.is_empty() {
                name.clone()
            } else {
                format!("{qualifier}.{name}")
            }
        };
        let mut callee = name;
        let mut last = atom.span;
        let chain = Chain {
            start: atom.span,
            receiver,
        };
        for operation in operations {
            if child(operation, "callSuffix").is_some() {
                self.call(&callee, qualifier, chain, operation, found);
                path.push_str(&text(operation));
                callee = String::new();
            } else if child(operation, "memberAccessOperator").is_some() {
                if let Some(next) = child(operation, "postfixUnaryExpression") {
                    let written = path.clone();
                    self.chain(next, &written, Some(start), Some(last), found);
                }
            } else {
                operation.children.iter().for_each(|child| self.walk(child, found));
                path.push_str(&text(operation));
                callee = String::new();
            }
            last = operation.span;
        }
    }

    fn call(
        &mut self,
        name: &str,
        qualifier: &str,
        chain: Chain,
        operation: &SyntaxNode,
        found: &mut Vec<FlowSite>,
    ) {
        let Some(suffix) = child(operation, "callSuffix") else {
            return;
        };
        let arguments = arguments_of(suffix);
        arguments.iter().for_each(|argument| self.walk(argument, found));
        children(suffix, "annotatedLambda")
            .into_iter()
            .for_each(|lambda| self.walk(lambda, found));
        if name.is_empty() {
            return;
        }
        let spans: Vec<Span> = arguments.iter().map(|argument| argument.span).collect();
        let span = between(chain.start, operation.span);
        if let Some(receiver) = chain.receiver
            && self.receiver_call(name, (chain.start, receiver), &spans, operation.span, found)
        {
            return;
        }
        if is_constructor(name, qualifier) {
            let written = if qualifier.is_empty() {
                name.to_owned()
            } else {
                format!("{qualifier}.{name}")
            };
            let resolved = self.types.resolve(&written);
            found.push(site(FlowSiteKind::Call, "<init>", &written, resolved, spans, span));
            return;
        }
        let shown = self
            .constructed
            .get(qualifier)
            .or_else(|| self.file.constructed.get(qualifier))
            .map_or_else(|| qualifier.to_owned(), |created| format!("{created}()"));
        let receiver_type = self.receiver_type(qualifier);
        found.push(site(FlowSiteKind::Call, name, &shown, receiver_type.clone(), spans, span));
        let texts: Vec<String> = arguments.iter().map(|argument| text(argument)).collect();
        if is_standard_property(name, receiver_type.as_deref(), &texts) {
            found.push(site(FlowSiteKind::Call, PROPERTY, qualifier, None, vec![span], span));
        }
    }

    /// Adds the call of a conversion or of an extension function on a written receiver; true
    /// when the call is an extension call, which then needs no other site.
    fn receiver_call(
        &self,
        name: &str,
        (start, receiver): (Span, Span),
        arguments: &[Span],
        operation: Span,
        found: &mut Vec<FlowSite>,
    ) -> bool {
        if CONVERSIONS.contains(&name) && arguments.is_empty() {
            let span = between(receiver, operation);
            found.push(site(FlowSiteKind::Call, name, "", None, vec![receiver], span));
        }
        if !self.file.extensions.contains(&format!("{name}/{}", arguments.len() + 1)) {
            return false;
        }
        let mut all = vec![receiver];
        all.extend_from_slice(arguments);
        found.push(site(FlowSiteKind::Call, name, "", None, all, between(start, operation)));
        true
    }

    fn reads(&self, name: &str, qualifier: &str, span: Span) -> [FlowSite; 2] {
        let receiver_type = self.receiver_type(qualifier);
        [
            site(FlowSiteKind::MemberRead, name, qualifier, receiver_type.clone(), Vec::new(), span),
            site(FlowSiteKind::Call, &java_getter(name), qualifier, receiver_type, Vec::new(), span),
        ]
    }

    fn receiver_type(&self, qualifier: &str) -> Option<String> {
        if qualifier.is_empty() {
            return None;
        }
        match self.declared.get(qualifier).or_else(|| self.file.declared.get(qualifier)) {
            Some(written) => self.types.resolve(written),
            None => self.types.resolve_type_name(qualifier),
        }
    }
}

/// Declarations, parameters and annotations.
impl State {
    fn declare(&mut self, node: &SyntaxNode) {
        if let (Some(name), Some(kind)) = (child(node, "simpleIdentifier"), child(node, "type")) {
            self.declared.insert(text(name), erased_nullability(&text(kind)));
        }
    }

    fn parameters(&mut self, list: &SyntaxNode, found: &mut Vec<FlowSite>) {
        for parameter in children(list, "functionValueParameter") {
            self.parameter(parameter, found);
        }
    }

    fn parameter(&mut self, node: &SyntaxNode, found: &mut Vec<FlowSite>) {
        let Some(parameter) = child(node, "parameter") else {
            return;
        };
        let Some(name) = child(parameter, "simpleIdentifier") else {
            return;
        };
        let identifier = text(name);
        if let Some(kind) = child(parameter, "type") {
            self.declared.insert(identifier.clone(), erased_nullability(&text(kind)));
        }
        let mut annotations = Vec::new();
        if let Some(modifiers) = child(node, "modifierList") {
            self.annotations(modifiers, &mut annotations);
        }
        if !annotations.is_empty() {
            let mut marked = site(FlowSiteKind::Parameter, &identifier, "", None, Vec::new(), node.span);
            marked.annotations = annotations.into();
            found.push(marked);
        }
    }

    fn annotations(&self, node: &SyntaxNode, found: &mut Vec<String>) {
        for child in &node.children {
            if child.kind == "annotation" || child.kind == "unescapedAnnotation" {
                found.extend(self.types.annotation_candidates(&annotation_name(child)));
            } else {
                self.annotations(child, found);
            }
        }
    }
}

fn annotation_name(annotation: &SyntaxNode) -> String {
    let mut name = String::new();
    for part in parts(annotation) {
        if part.kind == "valueArguments" || part.kind == "typeArguments" {
            break;
        }
        if part.kind == "unescapedAnnotation" {
            return annotation_name(part);
        }
        let written = text(part);
        if part.kind != "annotationUseSiteTarget" && written != ":" {
            name.push_str(&written);
        }
    }
    let compact: String = name.chars().filter(|c| !c.is_whitespace()).collect();
    compact.strip_prefix('@').unwrap_or(&compact).to_owned()
}
