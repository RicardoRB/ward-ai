//! The types of the expressions that are not names or calls: literals, interpolated strings,
//! operators, casts, `as`, `typeof`, `nameof`, `default(T)`, `await` and the conditional.

use super::{Ctx, Typer, operators};
use crate::domain::types::literal;
use crate::domain::syntax::{child, name_text, text};
use crate::domain::types::expr::TypeExpr;
use crate::domain::types::resolve::{Typed, Where, named, tuple};
use ward_analysis_api::domain::ir::SyntaxNode;

impl Typer<'_> {
    /// The type a keyword names, such as `string`.
    pub(super) fn keyword(&self, word: &str) -> Option<Typed> {
        if let Some(known) = self.keywords.borrow().get(word) {
            return known.clone();
        }
        let typed = TypeExpr::from_text(word).and_then(|written| self.index.resolve(&written, &Where { levels: &[], outer: &[], own: None, type_params: &[], method_params: &[] }));
        self.keywords.borrow_mut().insert(word.to_owned(), typed.clone());
        typed
    }

    /// The type of a literal; `null` and the forms that are not read have none.
    pub(super) fn literal(&self, node: &SyntaxNode) -> Option<Typed> {
        self.keyword(literal::of(node)?.keyword)
    }

    /// The type of an expression that is none of the simple forms.
    pub(super) fn composite(&self, node: &SyntaxNode, ctx: Ctx<'_>, depth: usize) -> Option<Typed> {
        match node.kind.as_str() {
            "interpolated_string_expression" => self.keyword("string"),
            "tuple_expression" => self.tuple_of(node, ctx, depth),
            "parenthesized_expression" => self.expression(node.children.get(1)?, ctx, depth),
            "cast_expression" => self.written(child(node, "type_")?, ctx),
            "typeof_expression" => Some(self.index.typed_of(&named("System.Type"))),
            "default_value_expression" => self.written(child(node.children.first()?, "type_")?, ctx),
            "await_expression" => self.awaited(node.children.get(1)?, ctx, depth),
            "conditional_expression" => self.conditional(node, ctx, depth),
            "unary_expression" => self.unary(node, ctx, depth),
            "shift_expression" if node.children.get(1).is_some_and(|word| text(word) == "switch") => self.switched(node, ctx, depth),
            "operator_expression" | "shift_expression" => self.binary(node, ctx, depth),
            _ => None,
        }
    }

    /// Whether the call `node` is `nameof(...)`, which has the type `string`.
    pub(super) fn is_nameof(node: &SyntaxNode) -> bool {
        let [callee, open, ..] = node.children.as_slice() else { return false };
        text(open) == "(" && callee.kind == "primary_expression" && matches!(callee.children.as_slice(), [only] if only.kind == "simple_name" && name_text(only) == "nameof")
    }

    fn awaited(&self, operand: &SyntaxNode, ctx: Ctx<'_>, depth: usize) -> Option<Typed> {
        let task = self.expression(operand, ctx, depth)?;
        let generic = matches!(task.ty.name.as_str(), "System.Threading.Tasks.Task" | "System.Threading.Tasks.ValueTask");
        match task.ty.arguments.as_slice() {
            [result] if generic && task.ty.array_depth == 0 => Some(self.index.typed_of(result)),
            _ => None,
        }
    }

    fn conditional(&self, node: &SyntaxNode, ctx: Ctx<'_>, depth: usize) -> Option<Typed> {
        let [_, _, yes, _, no] = node.children.as_slice() else { return None };
        let (yes, no) = (self.expression(yes, ctx, depth)?, self.expression(no, ctx, depth)?);
        (yes.ty == no.ty).then_some(yes)
    }

    /// A `switch` expression whose arms all give one type.
    fn switched(&self, node: &SyntaxNode, ctx: Ctx<'_>, depth: usize) -> Option<Typed> {
        let arms = child(node, "switch_expression_arms")?;
        let mut types = arms.children.iter().filter(|arm| arm.kind == "switch_expression_arm").map(|arm| self.expression(child(arm, "switch_expression_arm_expression")?.children.first()?, ctx, depth));
        let first = types.next()??;
        types.all(|other| other.as_ref() == Some(&first)).then_some(first)
    }
}

/// The expressions built from other expressions.
impl Typer<'_> {
    /// A tuple literal whose elements are all known; an element written as a name or a member
    /// access gives its name to the element.
    fn tuple_of(&self, node: &SyntaxNode, ctx: Ctx<'_>, depth: usize) -> Option<Typed> {
        let elements = node.children.iter().filter(|c| c.kind == "tuple_element").map(|element| {
            let value = element.children.last()?;
            let written = child(element, "argument_name").map_or_else(|| text(value), name_text);
            let name = written.rsplit('.').next().unwrap_or_default().trim_end_matches(':').to_owned();
            Some((name, self.expression(value, ctx, depth)?))
        });
        Some(tuple(elements.collect::<Option<Vec<_>>>()?))
    }

    fn unary(&self, node: &SyntaxNode, ctx: Ctx<'_>, depth: usize) -> Option<Typed> {
        let [op, operand] = node.children.as_slice() else { return None };
        let typed = self.expression(operand, ctx, depth)?;
        self.keyword(operators::unary(&text(op), &typed.ty)?)
    }

    fn binary(&self, node: &SyntaxNode, ctx: Ctx<'_>, depth: usize) -> Option<Typed> {
        let [left, op, right] = node.children.as_slice() else { return None };
        match text(op).as_str() {
            "is" => self.keyword("bool"),
            "as" => self.written(right, ctx),
            "??" => {
                let (l, r) = (self.expression(left, ctx, depth)?, self.expression(right, ctx, depth)?);
                (l.ty == r.ty).then_some(l)
            }
            op => {
                let (l, r) = (self.expression(left, ctx, depth)?, self.expression(right, ctx, depth)?);
                match operators::binary(op, &l.ty, &r.ty) {
                    Some(word) => self.keyword(word),
                    None => self.same_enum(op, &l, &r),
                }
            }
        }
    }

    /// `a | b` of two values of one enum is of that enum.
    fn same_enum(&self, op: &str, left: &Typed, right: &Typed) -> Option<Typed> {
        let is_enum = left.decl.as_ref().and_then(|key| self.index.decl(key)).is_some_and(|decl| decl.kind == ward_analysis_api::domain::types::TypeKind::Enum);
        (matches!(op, "&" | "|" | "^") && is_enum && left.ty == right.ty).then(|| left.clone())
    }
}
