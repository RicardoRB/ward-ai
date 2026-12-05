/// - A list item
///   continued with indent.
pub fn first() {}

/// > A quote
/// > continued with marker.
pub fn second() {}

/// - Item one
/// - Item two
pub fn third() {}

/// A paragraph
/// across two lines.
pub fn fourth() {}

/// 1. First item,
///    continued with the indent.
/// 2. Second item starts a sibling, not a lazy line.
/// 3. Third item.
pub fn siblings() {}

/// A row:
///
/// - Codex lines with no `response_id` are keyed by their token counts (`token_count:<total>`,
///   `token_count:<time>:<last>` and `thread:<total>`, harnesstools `codex::session`
///   `usage_turn`), which two fresh.
/// - Pi lines with no entry id.
fn a() {}

/// Items:
///
///  * `Some((key, Ok(value)))` if one of the tasks in this `JoinMap` has
///    completed. The `value` is
///    is the key.
///  * `Some` if.
fn b() {}

/// Steps:
///
/// 1. One
/// 2. Two
///    more.
/// 3. Three
/// 4. Four
///    `unpark` on it.
/// 5. Five
fn c() {}

/// > A quote.
///
/// A paragraph after the quote,
/// across several lines
/// of text.
///
/// ## Heading
///
/// More text,
/// across lines.
pub fn after_quote() {}

/// - Parent item:
///     - Nested item with a deeper marker,
///       continued with its own indent.
/// - Next.
pub fn deep_nested() {}
