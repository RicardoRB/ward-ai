//! Reads the [`FlagFacts`] of one file from its tree.

use super::flag_facts::{Binders, Call, Expr, FlagFacts, FlagParameter, Frame, Function, Literal, Receiver, Says, TypeFacts};
use super::flag_parameter::{arguments_of, declared_name, flags, modifier_words};
use super::over_facts::Place;
use super::trees::{child, compact, descendants, token};
use ward_analysis_api::domain::ir::SyntaxNode;

const TYPES: [&str; 5] = ["class_declaration", "struct_declaration", "enum_declaration", "actor_declaration", "protocol_declaration"];
const EXTENSION: &str = "extension_declaration";
const SCOPES: [&str; 2] = ["function_declaration", "initializer_declaration"];
/// The nodes between an identifier and the parameter or binding that declares it, at most.
const DECLARATION_DEPTH: usize = 4;
/// The sequence methods that hand each element of an array to their closure.
const PER_ELEMENT: [&str; 6] = ["forEach", "map", "flatMap", "compactMap", "filter", "contains"];

#[derive(Default)]
struct Reader<'a> {
    facts: FlagFacts,
    /// The functions and initializers that a frame names, in the order of their places.
    scopes: Vec<&'a SyntaxNode>,
    /// The body of each function of the facts.
    bodies: Vec<Option<&'a SyntaxNode>>,
}

/// The facts of the file whose tree is `root`.
pub(super) fn read(root: &SyntaxNode) -> FlagFacts {
    let mut reader = Reader::default();
    reader.visit(root, &mut Vec::new());
    reader.flags(root);
    // Reading a scope may name further scopes.
    while let Some(scope) = reader.scopes.get(reader.facts.scopes.len()).copied() {
        let mut table = Binders::new();
        reader.binders(scope, &mut Vec::new(), &mut table);
        reader.facts.scopes.push(table);
    }
    reader.facts
}

/// The declarations and calls of the file.
impl<'a> Reader<'a> {
    fn visit(&mut self, node: &'a SyntaxNode, above: &mut Vec<&'a SyntaxNode>) {
        above.push(node);
        match node.kind.as_str() {
            kind if TYPES.contains(&kind) => self.declare_type(node, true),
            EXTENSION => self.declare_type(node, false),
            "function_declaration" => self.function(node, above),
            "postfix_expression" => self.call(node, above),
            "constant_declaration" | "variable_declaration" if is_global(above) => {
                let mut globals = std::mem::take(&mut self.facts.globals);
                self.binders(node, &mut Vec::new(), &mut globals);
                self.facts.globals = globals;
            }
            _ => {}
        }
        node.children.iter().for_each(|part| self.visit(part, above));
        above.pop();
    }

    fn declare_type(&mut self, node: &'a SyntaxNode, declares: bool) {
        let name = type_name(node).unwrap_or_default();
        let mut properties = self.facts.properties.remove(&name).unwrap_or_default();
        let body = node.children.iter().find(|part| part.kind.ends_with("_body"));
        for member in body.into_iter().flat_map(|body| body.children.iter()) {
            for declaration in member.children.iter().filter(|part| part.kind == "declaration") {
                self.binders(declaration, &mut Vec::new(), &mut properties);
            }
        }
        if !properties.is_empty() {
            self.facts.properties.insert(name.clone(), properties);
        }
        self.facts.types.push(TypeFacts { name, declares, supertypes: supertypes(node) });
    }

    fn function(&mut self, node: &'a SyntaxNode, above: &[&'a SyntaxNode]) {
        let Some(name) = child(node, "function_name").and_then(declared_name) else { return };
        let owner = enclosing_type(above).and_then(type_name);
        let is_static = modifier_words(node).iter().any(|word| matches!(*word, "static" | "class"));
        let result = result_of(node, owner.as_deref());
        self.facts.functions.push(Function { name: name.to_owned(), owner, is_static, result });
        self.bodies.push(child(node, "function_body"));
    }

    fn call(&mut self, node: &'a SyntaxNode, above: &[&'a SyntaxNode]) {
        let Some(clause) = node.children.get(1).filter(|part| part.kind == "function_call_argument_clause") else { return };
        let Some((receiver, Some(name))) = called(node) else { return };
        let arguments = arguments_of(clause);
        if arguments.iter().all(|argument| argument.1 == Literal::Other) {
            return;
        }
        let held = receiver.is_none().then(|| held_method(above, name)).flatten();
        let (receiver, name, through_value) = held.map_or((receiver, name, false), |(receiver, method)| (Some(receiver), method, true));
        let receiver = receiver.map(|node| {
            let node = unwrapped(node);
            (compact(node) == "self", receiver_of(node))
        });
        let around = above.split_last().map_or(&[][..], |(_, around)| around);
        let above = self.frames(around);
        self.facts.calls.push(Call { method: name.to_owned(), arguments, through_value, super_call: super_call(node), receiver, above });
    }

    fn flags(&mut self, root: &'a SyntaxNode) {
        for flag in flags(root) {
            let own = self.bodies.iter().position(|body| body.is_some_and(|body| std::ptr::eq(body, flag.function.body)));
            let local = flag.parameter().local;
            self.facts.flags.push(FlagParameter {
                method: flag.function.name.to_owned(),
                own,
                slot: flag.function.slot(flag.at),
                called_here: flag.called_here,
                local: token(local).unwrap_or_default().to_owned(),
                place: Place(local.span),
            });
        }
    }
}

/// What the declarations of the file say about their names.
impl<'a> Reader<'a> {
    /// Adds what each place below `node` that gives a name a meaning says: every identifier that
    /// is not a plain use, a member name, a type or an argument label.
    fn binders(&mut self, node: &'a SyntaxNode, path: &mut Vec<&'a SyntaxNode>, found: &mut Binders) {
        if node.kind == "Identifier" {
            if let Some(name) = token(node).filter(|_| is_binder(path)) {
                let says = self.says(path);
                record(found, name, says);
            }
            return;
        }
        path.push(node);
        node.children.iter().for_each(|part| self.binders(part, path, found));
        path.pop();
    }

    /// What the declaration above an identifier writes or creates.
    fn says(&mut self, path: &[&'a SyntaxNode]) -> Says {
        let annotated = |node: &SyntaxNode| child(node, "type_annotation").map(written);
        let holder = |kind: &str| path.iter().rev().take(DECLARATION_DEPTH).position(|node| node.kind == kind).map(|back| path.len() - 1 - back);
        if let Some(at) = holder("parameter").or_else(|| holder("closure_parameter")).or_else(|| holder("variable_declaration")) {
            return annotated(path[at]).map_or(Says::Nothing, Says::Written);
        }
        if holder("closure_parameter_clause_identifier_list").is_some() {
            return self.element_of(path);
        }
        let Some(initializer) = holder("pattern_initializer").map(|at| path[at]) else { return Says::Nothing };
        if let Some(written) = child(initializer, "pattern").and_then(annotated) {
            return Says::Written(written);
        }
        let value = child(initializer, "initializer").and_then(|initializer| child(initializer, "expression"));
        match value.map_or(Expr::Unknown, expr) {
            Expr::Unknown => Says::Nothing,
            value => Says::Value(value),
        }
    }

    /// The element that the closure around `path` is handed. Nothing after the closure is read,
    /// and a closure of a call that hands it no element says nothing, whatever surrounds it.
    fn element_of(&mut self, path: &[&'a SyntaxNode]) -> Says {
        let Some(closure) = path.iter().rposition(|node| node.kind == "closure_expression") else {
            return Says::Element(self.frames(path));
        };
        let call = path[..closure].iter().rev().find(|node| node.kind == "postfix_expression");
        if call.is_some_and(|call| per_element(call).is_none()) {
            return Says::Nothing;
        }
        Says::Element(self.frames(&path[..=closure]))
    }

    /// The frames of the chain of nodes `nodes`.
    fn frames(&mut self, nodes: &[&'a SyntaxNode]) -> Vec<Frame> {
        let mut frames = Vec::new();
        for node in nodes {
            match node.kind.as_str() {
                kind if TYPES.contains(&kind) || kind == EXTENSION => frames.push(Frame::Type(type_name(node))),
                kind if SCOPES.contains(&kind) => frames.push(Frame::Scope(self.scope(node))),
                "closure_expression" => frames.push(Frame::Closure),
                "postfix_expression" => push_postfix(&mut frames, per_element(node)),
                _ => {}
            }
        }
        frames
    }

    /// The place of `node` among the scopes that frames name.
    fn scope(&mut self, node: &'a SyntaxNode) -> usize {
        self.scopes.iter().position(|scope| std::ptr::eq(*scope, node)).unwrap_or_else(|| {
            self.scopes.push(node);
            self.scopes.len() - 1
        })
    }
}

/// Adds an expression to `frames`. Only the last one before a closure is ever read, so it takes
/// the place of an earlier one since the last closure.
fn push_postfix(frames: &mut Vec<Frame>, receiver: Option<Box<Expr>>) {
    let last = frames.iter().rposition(|frame| matches!(frame, Frame::Postfix(_) | Frame::Closure));
    if let Some(at) = last.filter(|at| matches!(frames[*at], Frame::Postfix(_))) {
        frames.remove(at);
    }
    frames.push(Frame::Postfix(receiver));
}

/// The receiver of a `receiver.method` whose method hands each element to a closure.
fn per_element(call: &SyntaxNode) -> Option<Box<Expr>> {
    let callee = call.children.first()?;
    let [receiver, _, method] = callee.children.as_slice() else { return None };
    declared_name(method).filter(|method| PER_ELEMENT.contains(method))?;
    let value = expr(receiver);
    (value != Expr::Unknown).then(|| Box::new(value))
}

fn record(found: &mut Binders, name: &str, says: Says) {
    let said = found.entry(name.to_owned()).or_default();
    // One declaration that says nothing leaves the name without a type, whatever the others say.
    if says == Says::Nothing {
        *said = vec![says];
    } else if said.first() != Some(&Says::Nothing) && !said.contains(&says) {
        said.push(says);
    }
}

fn is_binder(path: &[&SyntaxNode]) -> bool {
    let [.., grand, parent] = path else { return false };
    let uses = ["primary_expression", "postfix_expression", "type_name", "function_name", "function_call_argument", "external_parameter_name"];
    matches!(parent.kind.as_str(), "declaration_identifier" | "label_identifier") && !uses.contains(&grand.kind.as_str())
}

/// The written form of a type: no colon, no `?` or `!`.
fn written(node: &SyntaxNode) -> String {
    let text = compact(node);
    let text = text.trim_start_matches([':', '-', '>']).trim_end_matches(['?', '!']);
    text.find("->").map_or_else(|| text.to_owned(), |at| format!("->{}", text[at + 2..].trim_end_matches(['?', '!'])))
}

/// The type a function declaration returns.
fn result_of(function: &SyntaxNode, owner: Option<&str>) -> Option<String> {
    let result = child(child(function, "function_signature")?, "function_result")?;
    let named = written(result);
    if named == "Self" { owner.map(str::to_owned) } else { Some(named) }
}

/// What `node` says about its type.
fn expr(node: &SyntaxNode) -> Expr {
    match node.kind.as_str() {
        "expression" => {
            let Some((value, marks)) = node.children.split_last() else { return Expr::Unknown };
            let plain = marks.iter().all(|mark| matches!(mark.kind.as_str(), "try_operator" | "await_operator"));
            if plain { expr(value) } else { Expr::Unknown }
        }
        "prefix_expression" | "primary_expression" if node.children.len() == 1 => operand(&node.children[0]),
        "postfix_expression" => postfix(node),
        _ => Expr::Unknown,
    }
}

fn operand(node: &SyntaxNode) -> Expr {
    match node.kind.as_str() {
        "self_expression" if compact(node) == "self" => Expr::SelfType,
        "closure_expression" => closure(node),
        "declaration_identifier" => declared_name(node).map_or(Expr::Unknown, |name| Expr::Name(name.to_owned())),
        _ => expr(node),
    }
}

fn postfix(node: &SyntaxNode) -> Expr {
    match node.children.as_slice() {
        [only] => expr(only),
        [inner, mark] if matches!(compact(mark).as_str(), "?" | "!") => expr(inner),
        [callee, clause] if clause.kind == "function_call_argument_clause" => called_value(callee),
        [receiver, dot, member] if dot.kind == "'.'" => member_of(receiver, member, Expr::Member),
        _ => Expr::Unknown,
    }
}

/// `receiver.member` as `shape`, when both say something.
fn member_of(receiver: &SyntaxNode, member: &SyntaxNode, shape: fn(Box<Receiver>, String) -> Expr) -> Expr {
    let receiver = receiver_of(receiver);
    match declared_name(member) {
        Some(name) if receiver != Receiver(None, Expr::Unknown) => shape(Box::new(receiver), name.to_owned()),
        _ => Expr::Unknown,
    }
}

fn receiver_of(node: &SyntaxNode) -> Receiver {
    let named = match node.children.as_slice() {
        [primary] => declared_name(primary).map(str::to_owned),
        _ => None,
    };
    Receiver(named, expr(node))
}

/// What a call of `callee` says about its type.
fn called_value(callee: &SyntaxNode) -> Expr {
    if let [receiver, dot, member] = callee.children.as_slice()
        && dot.kind == "'.'"
    {
        return member_of(receiver, member, Expr::CalledMember);
    }
    let name = match callee.children.as_slice() {
        [primary] => declared_name(primary).filter(|_| primary.children.first().is_some_and(|part| part.kind == "declaration_identifier")),
        _ => None,
    };
    match (name, expr(callee)) {
        (None, Expr::Unknown) => Expr::Unknown,
        (name, value) => Expr::Called(name.map(str::to_owned), Box::new(value)),
    }
}

/// The type of a closure of one statement: its written result, else that of the expression.
fn closure(node: &SyntaxNode) -> Expr {
    if let Some(result) = child(node, "closure_signature").and_then(|signature| child(signature, "function_result")) {
        return Expr::ClosureWritten(written(result));
    }
    let list = child(node, "statements").and_then(|statements| child(statements, "statements_impl"));
    let statement = list.filter(|list| child(list, "statements_impl").is_none()).and_then(|list| child(list, "statement"));
    match statement.and_then(|statement| child(statement, "expression")).map_or(Expr::Unknown, expr) {
        Expr::Unknown => Expr::Unknown,
        body => Expr::Closure(Box::new(body)),
    }
}

/// The types that a type declaration or extension lists after its name.
fn supertypes(node: &SyntaxNode) -> Vec<String> {
    child(node, "type_inheritance_clause")
        .into_iter()
        .flat_map(|clause| descendants(clause, "type_inheritance_item"))
        .filter_map(|item| descendants(item, "type_name").first().and_then(|name| declared_name(name)).map(str::to_owned))
        .collect()
}

/// Whether the call is `super.name(..)`.
fn super_call(call: &SyntaxNode) -> bool {
    call.children.first().is_some_and(|callee| !descendants(callee, "superclass_expression").is_empty())
}

fn is_global(above: &[&SyntaxNode]) -> bool {
    !above.iter().any(|node| node.kind.ends_with("_body") || node.kind == "code_block" || node.kind == "closure_expression")
}

/// The receiver and method that the local `name` holds: `let name = receiver.method` in the
/// function around the call.
fn held_method<'a>(above: &[&'a SyntaxNode], name: &str) -> Option<(&'a SyntaxNode, &'a str)> {
    let scope = above.iter().rev().find(|node| node.kind == "function_declaration")?;
    descendants(scope, "pattern_initializer").into_iter().find_map(|initializer| {
        child(initializer, "pattern").and_then(declared_name).filter(|bound| *bound == name)?;
        let value = descendants(child(initializer, "initializer")?, "postfix_expression").into_iter().next()?;
        match value.children.as_slice() {
            [receiver, dot, member] if dot.kind == "'.'" => Some((receiver, declared_name(member)?)),
            _ => None,
        }
    })
}

/// The receiver and the name of a call: none as receiver for `name(..)`.
fn called(call: &SyntaxNode) -> Option<(Option<&SyntaxNode>, Option<&str>)> {
    let callee = call.children.first().filter(|node| node.kind == "postfix_expression")?;
    match callee.children.as_slice() {
        [primary] if primary.kind == "primary_expression" => Some((None, declared_name(primary))),
        [receiver, dot, member] if dot.kind == "'.'" => Some((Some(receiver), declared_name(member))),
        _ => None,
    }
}

fn enclosing_type<'a>(above: &[&'a SyntaxNode]) -> Option<&'a SyntaxNode> {
    above.iter().rev().find(|node| node.kind == EXTENSION || TYPES.contains(&node.kind.as_str())).copied()
}

/// The name of a type declaration or of the type an extension extends.
fn type_name(node: &SyntaxNode) -> Option<String> {
    node.children.iter().find(|part| part.kind.ends_with("_name") || part.kind == "type_identifier").map(compact)
}

/// The expression under an optional chain: `x` of `x?` and `x!`.
fn unwrapped(receiver: &SyntaxNode) -> &SyntaxNode {
    match receiver.children.as_slice() {
        [inner, mark] if mark.kind != "function_call_argument_clause" && matches!(compact(mark).as_str(), "?" | "!") => inner,
        _ => receiver,
    }
}
