//! A value that the code shows cannot be negative: a length or a size, `Math.abs`, a counting
//! loop variable, or a local or parameter that nothing changes and a condition bounds below.
use crate::domain::checks::calls::call_exempt::called_name;
use crate::domain::checks::shadowing::{redefines, typed_names};
use crate::domain::checks::finder_checks::all_descendants;
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text};

const EXPRESSION: &str = "expression";
/// Where the branches stand among the children of an `if` statement.
const THEN: usize = 4;
const ELSE: usize = 6;
const IF_WITHOUT_ELSE: usize = 5;

/// What the matches of one file ask of its declarations, read once and not for each of them.
#[derive(Default)]
pub struct Declarations {
    types: OnceCell<BTreeMap<String, BTreeSet<String>>>,
    redefined: RefCell<BTreeMap<String, bool>>,
}

impl Declarations {
    fn types_of(&self, root: &SyntaxNode, name: &str) -> Option<&BTreeSet<String>> {
        let all = self.types.get_or_init(|| {
            let mut types: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
            for (name, ty) in typed_names(root) {
                types.entry(name).or_default().insert(ty);
            }
            types
        });
        all.get(name)
    }

    /// [`redefines`]; a name is always asked with the same packages.
    fn redefines(&self, root: &SyntaxNode, name: &str, packages: &[&str]) -> bool {
        *self.redefined.borrow_mut().entry(name.to_owned()).or_insert_with(|| redefines(root, name, packages))
    }
}

/// Whether the left side of `(x % 2) == 1` at `visit` is shown not to be negative.
#[must_use]
pub fn non_negative_operand(visit: &Visit<'_>, declarations: &Declarations) -> bool {
    let Some(value) = visit.node.children.first().map(strip).and_then(|rem| rem.children.first()).map(strip) else {
        return false;
    };
    let Some(&root) = visit.ancestors.first() else {
        return false;
    };
    if measures(declarations, root, value) {
        return true;
    }
    single_name(value).is_some_and(|name| bounded_name(declarations, &name, visit))
}

fn strip(expression: &SyntaxNode) -> &SyntaxNode {
    match expression.children.as_slice() {
        [primary] if primary.kind == "primary" => match primary.children.as_slice() {
            [_, inner, _] => strip(inner),
            _ => expression,
        },
        _ => expression,
    }
}

fn single_name(expression: &SyntaxNode) -> Option<String> {
    match expression.children.as_slice() {
        [primary] if primary.kind == "primary" => match primary.children.as_slice() {
            [only] if only.kind == "identifier" => Some(text(only)),
            _ => None,
        },
        _ => None,
    }
}

/// The library types whose `length()` or `size()` is never negative.
const MEASURED: [&str; 19] = [
    "String",
    "CharSequence",
    "StringBuilder",
    "StringBuffer",
    "File",
    "Collection",
    "List",
    "ArrayList",
    "LinkedList",
    "Set",
    "HashSet",
    "LinkedHashSet",
    "TreeSet",
    "Map",
    "HashMap",
    "LinkedHashMap",
    "TreeMap",
    "Deque",
    "Queue",
];

/// `s.length()`, `list.size()`, `array.length` or `Math.abs(x)` of the library.
fn measures(declarations: &Declarations, root: &SyntaxNode, expression: &SyntaxNode) -> bool {
    let call = called_name(expression);
    let receiver = expression.children.first().map(text).unwrap_or_default();
    // The declarations are asked only about an expression that reads a length.
    let declared_as = |allowed: &dyn Fn(&str) -> bool| {
        let name = receiver.strip_prefix("this.").unwrap_or(&receiver);
        declarations.types_of(root, name).is_some_and(|types| types.iter().all(|ty| allowed(ty)))
    };
    let library = |name: &str| !declarations.redefines(root, name, &["java.lang", "java.util", "java.io"]);
    let measured = matches!(call.as_deref(), Some("length" | "size"))
        && text(expression).ends_with("()")
        && (receiver.starts_with('"') || declared_as(&|ty| MEASURED.contains(&ty) && library(ty)));
    let absolute = call.as_deref() == Some("abs") && receiver == "Math" && !declarations.redefines(root, "Math", &["java.lang"]);
    let array = matches!(expression.children.as_slice(), [_, dot, name] if dot.kind == "'.'" && name.kind == "identifier" && text(name) == "length")
        && declared_as(&|ty| ty == "[]");
    measured || absolute || array
}

/// Whether the variable `name` that `visit` reads is a parameter or a local of the method around
/// it, so that only this method changes it.
fn declared_around(method: &SyntaxNode, name: &str, visit: &Visit<'_>) -> bool {
    let declares = |node: &SyntaxNode| {
        all_descendants(node).iter().any(|n| n.kind == "variableDeclaratorId" && text(n) == name)
    };
    let parameter = method.children.iter().any(|c| c.kind == "formalParameters" && declares(c));
    let chain = &visit.ancestors;
    parameter
        || chain.iter().filter(|node| node.kind == "block").any(|block| {
            block.children.iter().filter(|c| c.kind == "blockStatement").any(|statement| {
                statement.children.iter().any(|c| c.kind == "localVariableDeclaration" && declares(c))
            })
        })
}

fn bounded_name(declarations: &Declarations, name: &str, visit: &Visit<'_>) -> bool {
    let Some(method) = visit
        .ancestors
        .iter()
        .rev()
        .find(|a| matches!(a.kind.as_str(), "methodDeclaration" | "constructorDeclaration" | "lambdaExpression"))
    else {
        return false;
    };
    let changes = changes_of(method, name);
    if counting_loop(name, visit, &changes) {
        return true;
    }
    changes.is_empty() && declared_around(method, name, visit) && (measured_local(declarations, method, name, visit) || guarded(name, visit))
}

/// The places in `scope` that change the variable `name`.
fn changes_of<'a>(scope: &'a SyntaxNode, name: &str) -> Vec<&'a SyntaxNode> {
    all_descendants(scope)
        .into_iter()
        .filter(|node| node.kind == EXPRESSION)
        .filter(|node| {
            let parts = &node.children;
            let written = |at: usize| parts.get(at).is_some_and(|p| text(p) == name);
            let step = |at: usize| parts.get(at).is_some_and(|p| matches!(p.kind.as_str(), "'++'" | "'--'"));
            let assigns = parts.get(1).is_some_and(|op| {
                matches!(op.kind.as_str(), "'='" | "'+='" | "'-='" | "'*='" | "'/='" | "'%='" | "'&='" | "'|='" | "'^='" | "'<<='" | "'>>='" | "'>>>='")
            });
            (assigns && written(0)) || (step(1) && written(0)) || (step(0) && written(1))
        })
        .collect()
}

/// `int name = s.length();` in a block around the use.
fn measured_local(declarations: &Declarations, method: &SyntaxNode, name: &str, visit: &Visit<'_>) -> bool {
    let Some(&root) = visit.ancestors.first() else {
        return false;
    };
    visit
        .ancestors
        .iter()
        .filter(|node| node.kind == "block")
        .flat_map(|block| block.children.iter())
        .flat_map(|statement| statement.children.iter())
        .filter(|declaration| declaration.kind == "localVariableDeclaration")
        .flat_map(|declaration| all_descendants(declaration))
        .any(|node| {
            node.kind == "variableDeclarator"
                && node.children.first().is_some_and(|id| text(id) == name)
                && node
                    .children
                    .last()
                    .and_then(|init| init.children.first())
                    .is_some_and(|value| measures(declarations, root, value))
        })
        && method.kind != "lambdaExpression"
}

/// The variable of `for (int name = 0; ...; name++)` that nothing else changes.
fn counting_loop(name: &str, visit: &Visit<'_>, changes: &[&SyntaxNode]) -> bool {
    let header = visit.ancestors.iter().rev().filter(|a| a.kind == "statement").find_map(|statement| {
        statement.children.iter().find(|c| c.kind == "forControl")
    });
    let Some(control) = header else {
        return false;
    };
    let from_zero = all_descendants(control).into_iter().any(|node| {
        node.kind == "variableDeclarator"
            && node.children.first().is_some_and(|id| text(id) == name)
            && node.children.last().is_some_and(|init| text(init).chars().all(|c| c.is_ascii_digit()))
    });
    let upward = format!("{name}++");
    let forward = format!("++{name}");
    from_zero && changes.iter().all(|change| {
        let written = text(change);
        written == upward || written == forward || written.strip_prefix(&format!("{name}+=")).is_some_and(|by| by.chars().all(|c| c.is_ascii_digit()))
    })
}

/// Whether a condition that must have held to reach `visit` bounds `name` below by zero.
fn guarded(name: &str, visit: &Visit<'_>) -> bool {
    let chain: Vec<&SyntaxNode> = visit.ancestors.iter().copied().chain([visit.node]).collect();
    chain.windows(2).any(|pair| {
        let (parent, child) = (pair[0], pair[1]);
        by_operator(parent, child, name) || by_if(parent, child, name) || after_exit(parent, child, name)
    })
}

/// `n >= 0 && child`, `n < 0 || child` and the branches of a ternary.
fn by_operator(parent: &SyntaxNode, child: &SyntaxNode, name: &str) -> bool {
    match parent.children.as_slice() {
        [left, op, right] if right.span == child.span && op.kind == "'&&'" => proves(left, name),
        [left, op, right] if right.span == child.span && op.kind == "'||'" => refutes(left, name),
        [condition, question, then, _, other] if question.kind == "'?'" => {
            (then.span == child.span && proves(condition, name)) || (other.span == child.span && refutes(condition, name))
        }
        _ => false,
    }
}

/// The branches of an `if`.
fn by_if(parent: &SyntaxNode, child: &SyntaxNode, name: &str) -> bool {
    let parts = &parent.children;
    if parent.kind != "statement" || parts.first().is_none_or(|k| k.kind != "'if'") {
        return false;
    }
    let Some(condition) = parts.get(2) else {
        return false;
    };
    let then = parts.get(THEN).is_some_and(|s| s.span == child.span);
    let other = parts.get(ELSE).is_some_and(|s| s.span == child.span);
    (then && proves(condition, name)) || (other && refutes(condition, name))
}

/// An earlier `if (n < 0) return;` of the same block.
fn after_exit(block: &SyntaxNode, child: &SyntaxNode, name: &str) -> bool {
    if block.kind != "block" || child.kind != "blockStatement" {
        return false;
    }
    block
        .children
        .iter()
        .take_while(|statement| statement.span != child.span)
        .filter_map(|statement| statement.children.first())
        .any(|statement| {
            let parts = &statement.children;
            parts.len() == IF_WITHOUT_ELSE && parts[0].kind == "'if'" && refutes(&parts[2], name) && leaves(&parts[THEN])
        })
}

/// Whether the statement always jumps away.
fn leaves(statement: &SyntaxNode) -> bool {
    match statement.children.first() {
        Some(first) if first.kind == "block" => match first.children.as_slice() {
            [_, only, _] => only.children.first().is_some_and(leaves),
            _ => false,
        },
        Some(first) => matches!(first.kind.as_str(), "'return'" | "'throw'" | "'continue'" | "'break'"),
        None => false,
    }
}

/// Whether the condition being true means `name` is at least zero.
fn proves(condition: &SyntaxNode, name: &str) -> bool {
    let condition = strip(condition);
    match condition.children.as_slice() {
        [left, op, right] if op.kind == "'&&'" => proves(left, name) || proves(right, name),
        _ => {
            let written = text(condition);
            [format!("{name}>=0"), format!("{name}>0"), format!("0<={name}"), format!("0<{name}")].contains(&written)
        }
    }
}

/// Whether the condition being false means `name` is at least zero.
fn refutes(condition: &SyntaxNode, name: &str) -> bool {
    let condition = strip(condition);
    match condition.children.as_slice() {
        [left, op, right] if op.kind == "'||'" => refutes(left, name) || refutes(right, name),
        _ => {
            let written = text(condition);
            [format!("{name}<0"), format!("{name}<=0"), format!("0>{name}"), format!("0>={name}")].contains(&written)
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::Span;

    /// A node of `kind` over `children`, or a leaf with `text` when it has none.
    pub(crate) fn node(kind: &str, text: &str, children: Vec<SyntaxNode>) -> SyntaxNode {
        let mut node = SyntaxNode::leaf(kind.to_owned(), Span::new(1, 1, 1, 1, 0, 1).expect("span"));
        if children.is_empty() {
            node.fields.insert("text", text.to_owned());
        }
        node.children = children.into();
        node
    }

    #[test]
    fn the_declarations_of_a_file_are_read_once() {
        let parameter = vec![node("typeType", "java.util.List<K>", Vec::new()), node("variableDeclaratorId", "m", Vec::new())];
        let class = node("classDeclaration", "", vec![node("identifier", "List", Vec::new())]);
        let mut root = node("compilationunit", "", vec![node("formalParameter", "", parameter), class]);
        let declarations = Declarations::default();
        let ask = |root: &SyntaxNode| {
            let types = declarations.types_of(root, "m").map(|types| types.iter().cloned().collect::<Vec<_>>());
            (types, declarations.redefines(root, "List", &["java.util"]), declarations.redefines(root, "Math", &["java.lang"]))
        };
        let first = (Some(vec!["List".to_owned()]), true, false);
        assert_eq!(ask(&root), first);
        // A second walk of the file would find nothing any more.
        root.children = Vec::new().into();
        assert_eq!(ask(&root), first);
    }
}
