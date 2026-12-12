fn nul() -> &'static str {
    "\0"
}

fn nul_then_letter() -> &'static str {
    "\0a"
}

fn escaped_backslash() -> &'static str {
    "\\012"
}

fn hex() -> &'static str {
    "\x0a"
}

fn raw() -> &'static str {
    r"\012"
}

// the text "\012" in a comment
