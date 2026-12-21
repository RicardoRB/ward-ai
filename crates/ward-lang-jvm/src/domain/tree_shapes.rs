//! The number of children of the tree nodes the checks read by shape.

/// The children of a binary expression: the left operand, the operator and the right operand.
pub(crate) const BINARY_PARTS: usize = 3;
/// The children of an assignment: the target, the `=` token and the value.
pub(crate) const ASSIGNMENT_PARTS: usize = 3;
/// The children of a member access: the receiver, the `.` token and the member.
pub(crate) const MEMBER_ACCESS_PARTS: usize = 3;
/// The children of a parenthesized expression.
pub(crate) const PARENTHESIZED_PARTS: usize = 3;
/// The children of a cast: the `(`, the type, the `)` and the operand.
pub(crate) const CAST_PARTS: usize = 4;
/// The children of an index expression: the array, the `[`, the index and the `]`.
pub(crate) const INDEX_PARTS: usize = 4;
/// The children of a conditional expression: the condition, `?`, the first value, `:` and the second value.
pub(crate) const TERNARY_PARTS: usize = 5;
/// The children of a bracketed list: the opening token, one element at least and the closing token.
pub(crate) const BRACKETED_PARTS: usize = 3;
