//! What `insecure-random` allows of the path of a new file: the call that creates it, the path returned with that
//! file once it is open, and the path named in the error of that call.
use super::randomness::Body;

/// Tokens from the owner of a call, `File` or `OpenOptions`, to the `(` or method that follows its path.
const OWNER_BACK: usize = 3;
/// Tokens from the second name of a pair to its `(`, from the `(` to its end, and from the `)` of a `with_context`
/// receiver back to its `Err`.
const PAIR_BACK: usize = 3;
const PAIR_TOKENS: usize = 5;
const ERR_CALL: usize = 4;

/// The call that creates a file at a path: where its chain starts, and its last `)`.
pub(super) struct Open {
    start: usize,
    close: usize,
}

/// `File::create_new(&path)` or `OpenOptions::new()..create_new(true)..open(&path)`, when `index` is that `path`.
pub(super) fn opened_anew(body: &Body, index: usize) -> Option<Open> {
    let back = if body.before(index, 1) == "&" { 2 } else { 1 };
    let paren = index.checked_sub(back).filter(|at| body.token(*at) == "(" && body.token(index + 1) == ")")?;
    let dot = paren.saturating_sub(2);
    let owner = match body.before(paren, 1) {
        "create_new" => body.preceded(paren.saturating_sub(1), &["File", "::"]).then(|| paren.saturating_sub(OWNER_BACK)),
        "open" if body.token(dot) == "." => options_create_new(body, dot),
        _ => None,
    }?;
    Some(Open { start: path_start(body, owner), close: index + 1 })
}

/// Walks the chain that ends before the `.` at `dot` back to `OpenOptions::new()`, which must say
/// `create_new(true)` once, and gives where `OpenOptions` stands.
fn options_create_new(body: &Body, mut dot: usize) -> Option<usize> {
    let mut anew = Vec::new();
    loop {
        let open = opening(body, dot)?;
        let method = body.before(open, 1);
        if method == "create_new" {
            anew.push(body.is(open + 1, &["true", ")"]));
        }
        match body.before(open, 2) {
            "." => dot = open.saturating_sub(2),
            "::" => {
                let made = body.preceded(open, &["OpenOptions", "::", "new"]) && anew == [true];
                return made.then(|| open.saturating_sub(OWNER_BACK));
            }
            _ => return None,
        }
    }
}

/// The start of the path such as `std::fs::File` whose last name is at `index`.
fn path_start(body: &Body, mut index: usize) -> usize {
    while body.before(index, 1) == "::" {
        index = index.saturating_sub(2);
    }
    index
}

/// The `(` of the `)` just before `index`.
fn opening(body: &Body, index: usize) -> Option<usize> {
    if body.before(index, 1) != ")" {
        return None;
    }
    unmatched_before(body, index - 1)
}

/// The nearest `(`, `[` or `{` before `index` that is not closed before it.
fn unmatched_before(body: &Body, index: usize) -> Option<usize> {
    let mut depth = 0_usize;
    for at in (0..index).rev() {
        match body.token(at) {
            ")" | "]" | "}" => depth += 1,
            "(" | "[" | "{" if depth == 0 => return Some(at),
            "(" | "[" | "{" => depth -= 1,
            _ => {}
        }
    }
    None
}

/// The nearest `)`, `]` or `}` from `index` on that closes what was open before it.
fn closing(body: &Body, index: usize) -> usize {
    let mut depth = 0_usize;
    for at in index..body.len() {
        match body.token(at) {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" if depth == 0 => return at,
            ")" | "]" | "}" => depth -= 1,
            _ => {}
        }
    }
    body.len()
}

/// Whether the expression from `start` to before `end` is what the function returns.
fn returned(body: &Body, start: usize, end: usize) -> bool {
    !body.is_inside_a_closure(start)
        && match body.before(start, 1) {
            "return" => true,
            "break" => ends_the_function(body, end + usize::from(body.token(end) == ";")),
            "=>" | "{" | ";" | "}" => ends_the_function(body, end),
            _ => false,
        }
}

/// Whether nothing but the ends of the blocks and arms around it follows `index`.
fn ends_the_function(body: &Body, mut index: usize) -> bool {
    loop {
        match body.token(index) {
            "," => index = closing(body, index + 1),
            "}" => index += 1,
            token => return token.is_empty(),
        }
    }
}

/// One arm of the `match` of the open: its pattern, and the tokens after its `=>`.
struct Arm {
    pattern: usize,
    from: usize,
    to: usize,
}

/// The arm of the `match` on the open that holds `index`.
fn arm_of(body: &Body, open: &Open, index: usize) -> Option<Arm> {
    if body.before(open.start, 1) != "match" || body.token(open.close + 1) != "{" {
        return None;
    }
    let end = closing(body, open.close + 2);
    let mut pattern = open.close + 2;
    while pattern < end {
        let arrow = next_at_this_depth(body, pattern, end, "=>");
        let from = arrow + 1;
        let block = body.token(from) == "{";
        let to = if block { closing(body, from + 1) + 1 } else { next_at_this_depth(body, from, end, ",") };
        if from <= index && index < to {
            return Some(Arm { pattern, from, to });
        }
        pattern = to + usize::from(body.token(to) == ",");
    }
    None
}

/// The first `wanted` from `index` on outside every bracket that opens there, else `end`.
fn next_at_this_depth(body: &Body, index: usize, end: usize, wanted: &str) -> usize {
    let mut at = index;
    while at < end && body.token(at) != wanted {
        at = if matches!(body.token(at), "(" | "[" | "{") { closing(body, at + 1) + 1 } else { at + 1 };
    }
    at.min(end)
}

/// The name that the pattern `Ok(name)` or `Err(name)` of the arm binds.
fn bound<'a>(body: &'a Body, arm: &Arm, variant: &str) -> Option<&'a str> {
    if !body.is(arm.pattern, &[variant, "("]) {
        return None;
    }
    let name = arm.pattern + 2 + usize::from(body.token(arm.pattern + 2) == "mut");
    (body.token(name + 1) == ")").then(|| body.token(name))
}

/// The `path` of `(file, path)` or `Ok((file, path))`, returned with the file that the open gave.
pub(super) fn returned_with_the_file(body: &Body, open: &Open, index: usize) -> bool {
    let (tuple, file) = if body.before(index, 1) == "," && body.token(index + 1) == ")" {
        (index.checked_sub(PAIR_BACK), body.before(index, 2))
    } else if body.before(index, 1) == "(" && body.token(index + 1) == "," && body.token(index + PAIR_BACK) == ")" {
        (index.checked_sub(1), body.token(index + 2))
    } else {
        return false;
    };
    let Some(tuple) = tuple.filter(|at| body.token(*at) == "(") else { return false };
    let wrapped = body.preceded(tuple, &["Ok", "("]) || body.preceded(tuple, &["Some", "("]);
    let end = tuple + PAIR_TOKENS;
    let (start, end) = if wrapped { (tuple.saturating_sub(2), end + 1) } else { (tuple, end) };
    returned(body, start, end) && holds_the_file(body, open, file, index)
}

/// Whether `file` at `index` is the file that the open gave: what its `Ok` arm binds, or a `let` of the call that
/// a `?` leaves on failure.
fn holds_the_file(body: &Body, open: &Open, file: &str, index: usize) -> bool {
    let lets = (0..body.len()).filter(|at| {
        body.token(*at) == file && (body.before(*at, 1) == "let" || body.preceded(*at, &["let", "mut"]))
    });
    let lets: Vec<usize> = lets.collect();
    if let Some(arm) = arm_of(body, open, index) {
        return lets.is_empty() && bound(body, &arm, "Ok") == Some(file);
    }
    let [declared] = lets.as_slice() else { return false };
    body.is(declared + 1, &["="]) && declared + 2 == open.start && index > open.close && succeeded(body, open)
}

/// `?` right after the call, or after one call that only describes its error.
fn succeeded(body: &Body, open: &Open) -> bool {
    let after = open.close + 1;
    let after = if body.token(after) == "." && matches!(body.token(after + 1), "with_context" | "context" | "map_err") {
        closing(body, after + OWNER_BACK) + 1
    } else {
        after
    };
    body.token(after) == "?"
}

/// The `path` that a `format!`, `anyhow!` or `bail!` of the error of this open writes.
pub(super) fn named_in_its_error(body: &Body, open: &Open, index: usize) -> bool {
    let Some(paren) = unmatched_before(body, index).filter(|at| body.token(*at) == "(") else { return false };
    let name = paren.saturating_sub(2);
    body.before(paren, 1) == "!"
        && only_shown(body, index)
        && match body.token(name) {
            "bail" => arm_of(body, open, name).is_some_and(|arm| bound(body, &arm, "Err").is_some()),
            "format" | "anyhow" => describes(body, open, name, closing(body, paren + 1)),
            _ => false,
        }
}

/// A capture in the literal, or the path alone or as `path.display()` as an argument of the macro.
fn only_shown(body: &Body, index: usize) -> bool {
    let shown = || matches!(body.token(index + 1), "," | ")") || body.is(index + 1, &[".", "display", "(", ")"]);
    body.token(index).starts_with('"') || body.before(index, 1) == "," && shown()
}

/// Whether the message from `name` to `close` becomes the error of the open: handed to a method that describes the
/// error of the call or of the `Err` of its arm, or wrapped in the `Err` that the function returns.
fn describes(body: &Body, open: &Open, name: usize, close: usize) -> bool {
    if body.preceded(name, &["Err", "("]) {
        let start = name.saturating_sub(2);
        return arm_of(body, open, name).is_some_and(|arm| bound(body, &arm, "Err").is_some())
            && returned(body, start, close + 2);
    }
    let Some((dot, method)) = handed_to(body, name) else { return false };
    let after = close + 2;
    if dot == open.close + 1 {
        return body.token(after) == "?" && matches!(method, "with_context" | "context" | "map_err");
    }
    let Some(arm) = arm_of(body, open, name) else { return false };
    let Some(error) = bound(body, &arm, "Err") else { return false };
    let start = dot.saturating_sub(ERR_CALL);
    matches!(method, "with_context" | "context")
        && start >= arm.from
        && after <= arm.to
        && body.is(start, &["Err", "(", error, ")"])
        && returned(body, start, after)
}

/// The method and its `.` when the expression at `name` is its argument, plain or as the body of its closure.
fn handed_to(body: &Body, name: usize) -> Option<(usize, &str)> {
    let mut at = name.checked_sub(1)?;
    if body.token(at) == "|" {
        at = (0..at).rev().find(|one| body.token(*one) == "|")?;
        at = at.checked_sub(1)?;
    } else if body.token(at) == "||" {
        at = at.checked_sub(1)?;
    }
    let method = at.checked_sub(1)?;
    let dot = method.checked_sub(1)?;
    (body.token(at) == "(" && body.token(dot) == ".").then(|| (dot, body.token(method)))
}
