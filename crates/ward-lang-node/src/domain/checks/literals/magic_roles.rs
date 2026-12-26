//! The expression that a number literal forms in the tree, and the role it plays there, following
//! the ESTree parent that ESLint's `no-magic-numbers` looks at.

use super::all_leaves;
use super::precision::NUMBERS;
use std::collections::HashMap;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

const SINGLE: &str = "singleExpression";
const PROPERTY_ASSIGNMENT: &str = "propertyAssignment";
const PROPERTY_NAME: &str = "propertyName";
const INITIALIZER: &str = "initializer";
const DECLARATION: &str = "variableDeclaration";
const STATEMENT: &str = "variableStatement";
const PARAMETER_ARGUMENT: &str = "formalParameterArg";
const PARAMETER: &str = "optionalParameter";
const CLASS_FIELD: &str = "propertyMemberDeclaration";
const FIELD: &str = "fieldDefinition";
const SEQUENCE: &str = "expressionSequence";
const ARGUMENT: &str = "argument";
const ARGUMENTS: &str = "arguments";
const ARGUMENT_LIST: &str = "argumentList";
const JSX_CONTAINER: &str = "jsxExpressionContainer";
const ASSIGN: &str = "=";
const MINUS: &str = "-";
const CONST: &str = "const";
const OPEN_BRACKET: &str = "[";
const ENUM_MEMBER: &str = "enumMember";
const READONLY: &str = "readonly";
/// The tokens of a value computed from numbers alone.
const ARITHMETIC: [&str; 14] = ["(", ")", "+", "-", "*", "/", "%", "**", "<<", ">>", ">>>", "&", "|", "~"];
const PARSE_INT: [&str; 2] = ["parseInt", "Number.parseInt"];
/// The calls whose callback is a test case or its set-up: a number inside is data of the test.
const TEST_CALLS: [&str; 10] = [
    "it",
    "test",
    "describe",
    "suite",
    "beforeEach",
    "afterEach",
    "beforeAll",
    "afterAll",
    "Deno.test",
    "bench",
];

/// The role a number literal plays: the ESTree parent that ESLint's rule reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Role {
    /// A property value.
    Property,
    /// A default value of a parameter or pattern.
    Default,
    /// The initial value of a class field.
    ClassField,
    /// The initializer of a variable declaration.
    Declarator,
    /// The index of a member access.
    MemberIndex,
    /// The value assigned to a member.
    AssignedMember,
    /// The radix of `parseInt`.
    Radix,
    /// A JSX expression.
    Jsx,
    /// Any other expression.
    Other,
}

/// The expression of a literal, with its sign when it is negated.
#[derive(Debug, Clone, Copy)]
pub(super) struct Usage<'t> {
    /// The expression, the negation included when the literal is negated.
    pub node: &'t SyntaxNode,
    /// Whether the literal is negated.
    pub negative: bool,
    /// The role of the expression.
    pub role: Role,
    /// Whether a declarator is a `const`.
    pub constant: bool,
}

fn key(node: &SyntaxNode) -> *const SyntaxNode {
    std::ptr::from_ref(node)
}

fn is_leaf(node: &SyntaxNode) -> bool {
    node.children.is_empty()
}

/// Whether the node is a token leaf with the given text.
fn is_token(node: &SyntaxNode, token: &str) -> bool {
    is_leaf(node) && text(node) == token
}

/// The text of the child's previous sibling when that sibling is a token, or empty.
fn token_before(parent: &SyntaxNode, child: &SyntaxNode) -> String {
    let index = parent
        .children
        .iter()
        .position(|part| std::ptr::eq(part, child))
        .unwrap_or(0);
    match index.checked_sub(1).map(|before| &parent.children[before]) {
        Some(previous) if is_leaf(previous) => text(previous),
        _ => String::new(),
    }
}

/// The parent of every node of a tree, by identity.
pub(super) struct Roles<'t> {
    parents: HashMap<*const SyntaxNode, &'t SyntaxNode>,
}

impl<'t> Roles<'t> {
    /// Indexes the parent of every node under `root`.
    pub(super) fn new(root: &'t SyntaxNode) -> Self {
        let mut parents = HashMap::new();
        let mut pending = vec![root];
        while let Some(node) = pending.pop() {
            for child in &node.children {
                parents.insert(key(child), node);
                pending.push(child);
            }
        }
        Self { parents }
    }

    /// The usage of the number literal leaf.
    pub(super) fn usage(&self, leaf: &'t SyntaxNode) -> Usage<'t> {
        let mut node = self.ancestor(leaf, SINGLE).unwrap_or(leaf);
        let mut negative = false;
        while let Some(negation) = self.negated(node) {
            node = negation;
            negative = true;
        }
        let Some(parent) = self.parent(node) else {
            return Usage {
                node,
                negative,
                role: Role::Other,
                constant: false,
            };
        };
        Usage {
            node,
            negative,
            role: self.role(node, parent),
            constant: self.constant(parent),
        }
    }

    /// The unary minus that negates the expression, when the expression is its operand.
    fn negated(&self, node: &SyntaxNode) -> Option<&'t SyntaxNode> {
        let parent = self.parent(node).filter(|parent| parent.kind == SINGLE)?;
        let minus = matches!(parent.children.as_slice(), [sign, operand]
            if is_token(sign, MINUS) && std::ptr::eq(operand, node));
        minus.then_some(parent)
    }

    fn role(&self, node: &SyntaxNode, parent: &SyntaxNode) -> Role {
        match parent.kind.as_str() {
            PROPERTY_NAME => Role::Property,
            PROPERTY_ASSIGNMENT if token_before(parent, node) == ASSIGN => Role::Default,
            PROPERTY_ASSIGNMENT => Role::Property,
            INITIALIZER => self.initializer_role(parent),
            DECLARATION => Role::Declarator,
            SINGLE => self.assignment_role(node, parent),
            _ => self.wrapper_role(node, parent),
        }
    }

    /// Whether the declaration is a `const` one, from the keyword of its statement.
    fn constant(&self, declaration: &SyntaxNode) -> bool {
        declaration.kind == DECLARATION
            && self
                .ancestor(declaration, STATEMENT)
                .is_some_and(|statement| {
                    all_leaves(statement)
                        .first()
                        .is_some_and(|first| text(first) == CONST)
                })
    }
}

/// Whether a declaration gives the number its name.
impl<'t> Roles<'t> {
    /// Whether the literal is part of a value written only with numbers and arithmetic that a
    /// `const`, a `readonly` class field or an enum member names.
    pub(super) fn named_constant(&self, leaf: &'t SyntaxNode) -> bool {
        let mut value = leaf;
        while let Some(parent) = self.parent(value) {
            match parent.kind.as_str() {
                DECLARATION => return self.constant(parent) && is_arithmetic(value),
                INITIALIZER => {
                    return self.parent(parent).is_some_and(is_readonly_field) && is_arithmetic(value);
                }
                ENUM_MEMBER => return is_arithmetic(value),
                CLASS_FIELD | FIELD | ARGUMENTS | PROPERTY_ASSIGNMENT => return false,
                _ => value = parent,
            }
        }
        false
    }
}

/// Whether every token of the value is a number or part of arithmetic.
fn is_arithmetic(value: &SyntaxNode) -> bool {
    all_leaves(value)
        .into_iter()
        .all(|leaf| NUMBERS.contains(&leaf.kind.as_str()) || ARITHMETIC.contains(&text(leaf).as_str()))
}

fn is_readonly_field(owner: &SyntaxNode) -> bool {
    matches!(owner.kind.as_str(), CLASS_FIELD | FIELD)
        && all_leaves(owner).into_iter().take_while(|leaf| text(leaf) != ASSIGN).any(|leaf| text(leaf) == READONLY)
}

/// Looking at the nodes around a literal.
impl<'t> Roles<'t> {
    fn parent(&self, node: &SyntaxNode) -> Option<&'t SyntaxNode> {
        self.parents.get(&key(node)).copied()
    }

    fn ancestor(&self, node: &SyntaxNode, kind: &str) -> Option<&'t SyntaxNode> {
        let mut current = self.parent(node);
        while let Some(found) = current {
            if found.kind == kind {
                return Some(found);
            }
            current = self.parent(found);
        }
        None
    }

    /// Whether the node is inside a type, where a number is a literal type and no runtime value.
    pub(super) fn in_type(&self, node: &SyntaxNode) -> bool {
        let mut current = self.parent(node);
        while let Some(found) = current {
            if matches!(found.kind.as_str(), "type_" | "primaryType") {
                return true;
            }
            current = self.parent(found);
        }
        false
    }

    /// Whether the node is in the arguments of a test-framework call such as `it(...)`.
    pub(super) fn in_test_case(&self, node: &SyntaxNode) -> bool {
        let mut current = self.parent(node);
        while let Some(found) = current {
            if found.kind == ARGUMENTS
                && self
                    .parent(found)
                    .and_then(|call| call.children.first())
                    .is_some_and(|callee| is_test_call(&text(callee)))
            {
                return true;
            }
            current = self.parent(found);
        }
        false
    }
}

/// The role a literal has in its parent node.
impl<'t> Roles<'t> {
    /// The role of the expression under a parent that is not one of the expression kinds.
    fn wrapper_role(&self, node: &SyntaxNode, parent: &SyntaxNode) -> Role {
        match parent.kind.as_str() {
            PARAMETER_ARGUMENT if token_before(parent, node) == ASSIGN => Role::Default,
            SEQUENCE => self.index_role(parent),
            ARGUMENT => self.argument_role(parent),
            JSX_CONTAINER => Role::Jsx,
            _ => Role::Other,
        }
    }

    /// The role of an initializer: a default parameter or a class field.
    fn initializer_role(&self, initializer: &SyntaxNode) -> Role {
        match self.parent(initializer).map(|owner| owner.kind.as_str()) {
            Some(PARAMETER) => Role::Default,
            Some(CLASS_FIELD | FIELD) => Role::ClassField,
            _ => Role::Other,
        }
    }

    /// The right side of an assignment; a target of a member is the object form.
    fn assignment_role(&self, node: &SyntaxNode, expression: &SyntaxNode) -> Role {
        if token_before(expression, node) != ASSIGN {
            return Role::Other;
        }
        if self
            .parent(expression)
            .is_some_and(|owner| owner.kind == PROPERTY_ASSIGNMENT)
        {
            return Role::Default;
        }
        match expression.children.first() {
            Some(target) if all_leaves(target).len() == 1 => Role::Other,
            _ => Role::AssignedMember,
        }
    }

    /// The index of a member access, which the sequence of the bracket holds.
    fn index_role(&self, sequence: &SyntaxNode) -> Role {
        let indexed = self.parent(sequence).is_some_and(|access| {
            access.kind == SINGLE
                && access
                    .children
                    .iter()
                    .any(|part| is_token(part, OPEN_BRACKET))
        });
        if indexed {
            Role::MemberIndex
        } else {
            Role::Other
        }
    }

    /// The second argument of `parseInt` or `Number.parseInt`, the radix. The TypeScript grammar
    /// groups the arguments in an argument list under the call's arguments.
    fn argument_role(&self, argument: &SyntaxNode) -> Role {
        let Some(list) = self.parent(argument) else {
            return Role::Other;
        };
        let arguments = if list.kind == ARGUMENT_LIST {
            self.parent(list)
        } else {
            Some(list)
        };
        let Some(arguments) = arguments.filter(|arguments| arguments.kind == ARGUMENTS) else {
            return Role::Other;
        };
        let Some(call) = self.parent(arguments) else {
            return Role::Other;
        };
        let values: Vec<&SyntaxNode> = list
            .children
            .iter()
            .filter(|part| part.kind == ARGUMENT)
            .collect();
        let radix =
            values.len() > 1 && std::ptr::eq(values[1], argument) && is_parse_int_call(call);
        if radix { Role::Radix } else { Role::Other }
    }
}

/// Whether the callee names a test-framework function, with a modifier such as `.only` or `.each`.
fn is_test_call(callee: &str) -> bool {
    TEST_CALLS.iter().any(|name| {
        callee
            .strip_prefix(name)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('.') || rest.starts_with('('))
    })
}

/// Whether the call's callee is `parseInt` or `Number.parseInt`.
fn is_parse_int_call(call: &SyntaxNode) -> bool {
    call.children
        .first()
        .is_some_and(|callee| PARSE_INT.contains(&text(callee).as_str()))
}
