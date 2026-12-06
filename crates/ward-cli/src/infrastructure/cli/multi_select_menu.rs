//! The raw-key multiple-selection menu of the init wizard, drawn and driven as 0.12.x's
//! `MultiSelectMenu`: arrows move, Space toggles, Enter confirms, q or Ctrl-C cancels.

use super::emit;
use std::io::Write;

const CTRL_C: u8 = 3;
const ESCAPE: u8 = 27;
pub const CANCELLED: &str = "Initialization cancelled by the user.";
const INPUT_ENDED: &str = "Initialization cancelled: input ended before setup completed.";

/// What a menu shows and accepts.
pub struct MenuSpec<'a> {
    pub title: &'a str,
    pub labels: Vec<String>,
    pub empty_selection: &'a str,
    pub initial: Vec<usize>,
}

/// The ticked rows once Enter confirms a non-empty selection, or why the menu ended.
pub fn select(spec: &MenuSpec<'_>, keys: &mut dyn FnMut() -> Option<u8>, out: &mut dyn Write) -> Result<Vec<usize>, String> {
    let size = spec.labels.len();
    let mut ticked = vec![false; size];
    spec.initial.iter().filter(|row| **row < size).for_each(|row| ticked[*row] = true);
    let (mut cursor, mut drawn) = (0, 0);
    let mut message = "";
    loop {
        drawn = render(spec, &ticked, cursor, drawn, message, out);
        message = "";
        match keys().ok_or(INPUT_ENDED)? {
            b'q' | b'Q' | CTRL_C => return Err(CANCELLED.to_owned()),
            b' ' => ticked[cursor] = !ticked[cursor],
            b'\n' | b'\r' => {
                let chosen: Vec<usize> = (0..size).filter(|row| ticked[*row]).collect();
                if !chosen.is_empty() {
                    return Ok(chosen);
                }
                message = spec.empty_selection;
            }
            ESCAPE => cursor = moved(cursor, size, keys),
            _ => {}
        }
    }
}

/// The cursor after an escape sequence: up and down arrows wrap, others leave it.
fn moved(cursor: usize, size: usize, keys: &mut dyn FnMut() -> Option<u8>) -> usize {
    let direction = if keys() == Some(b'[') { keys() } else { None };
    match direction {
        Some(b'A') => (cursor + size - 1) % size,
        Some(b'B') => (cursor + 1) % size,
        _ => cursor,
    }
}

/// Draws the menu over its previous drawing and returns the number of lines drawn.
fn render(spec: &MenuSpec<'_>, ticked: &[bool], cursor: usize, drawn: usize, message: &str, out: &mut dyn Write) -> usize {
    // Move back to the menu's first line and clear only what the menu printed.
    let mut text = if drawn > 0 { format!("\x1b[{drawn}F\x1b[J") } else { String::new() };
    text.push_str(&format!("{} (Space toggles, arrows move, Enter confirms, q cancels):\n", spec.title));
    for (row, label) in spec.labels.iter().enumerate() {
        text.push_str(&format!("{} {} {}) {label}\n", if row == cursor { ">" } else { " " }, if ticked[row] { "[x]" } else { "[ ]" }, row + 1));
    }
    if !message.is_empty() {
        text.push_str(&format!("{message}\n"));
    }
    emit(out, &text);
    1 + spec.labels.len() + usize::from(!message.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(keys: &[u8], initial: Vec<usize>) -> (Result<Vec<usize>, String>, String) {
        let spec = MenuSpec { title: "Pick", labels: vec!["a".to_owned(), "b".to_owned(), "c".to_owned()], empty_selection: "Select at least one item.", initial };
        let mut keys = keys.iter().copied();
        let mut out = Vec::new();
        let chosen = select(&spec, &mut || keys.next(), &mut out);
        (chosen, String::from_utf8(out).expect("utf-8"))
    }

    #[test]
    fn arrows_move_space_toggles_and_enter_confirms() {
        let (chosen, out) = run(b"\x1b[B \x1b[A\x1b[A \r", vec![0]);
        assert_eq!(chosen, Ok(vec![0, 1, 2]));
        assert!(out.starts_with("Pick (Space toggles, arrows move, Enter confirms, q cancels):\n> [x] 1) a\n  [ ] 2) b\n  [ ] 3) c\n\x1b[4F\x1b[J"), "{out}");
    }

    #[test]
    fn an_empty_confirmation_keeps_the_menu_open_and_q_or_the_end_cancels() {
        let (chosen, out) = run(b"\n q", Vec::new());
        assert_eq!(chosen, Err(CANCELLED.to_owned()));
        assert!(out.contains("Select at least one item.\n\x1b[5F\x1b[J"), "{out}");
        assert_eq!(run(b" ", Vec::new()).0, Err(INPUT_ENDED.to_owned()));
        assert_eq!(run(b"\x1bx\x03", Vec::new()).0, Err(CANCELLED.to_owned()));
    }
}
