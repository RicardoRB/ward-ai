//! Whether the text of a `# type:` comment is a type, or the type of a function.

/// What is left of the text to read.
struct Reader<'t> {
    rest: &'t str,
}

impl Reader<'_> {
    fn eat(&mut self, wanted: &str) -> bool {
        self.rest = self.rest.trim_start();
        self.rest.strip_prefix(wanted).map(|rest| self.rest = rest).is_some()
    }

    fn word(&mut self) -> bool {
        self.rest = self.rest.trim_start();
        let end = self.rest.find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(self.rest.len());
        self.rest = &self.rest[end..];
        end > 0
    }

    fn quoted(&mut self) -> bool {
        self.rest = self.rest.trim_start();
        let Some(quote) = self.rest.chars().next().filter(|c| matches!(c, '"' | '\'')) else { return false };
        let Some(end) = self.rest[1..].find(quote) else { return false };
        self.rest = &self.rest[end + 2..];
        true
    }

    /// One member of a union: `...`, a string, a list of types, or a dotted name that may be
    /// subscripted.
    fn member(&mut self) -> bool {
        if self.eat("...") || self.quoted() {
            return true;
        }
        if self.eat("[") {
            return self.listed("]");
        }
        self.eat("-");
        if !self.word() {
            return false;
        }
        while self.eat(".") {
            if !self.word() {
                return false;
            }
        }
        !self.eat("[") || self.listed("]")
    }

    fn union(&mut self) -> bool {
        if !self.member() {
            return false;
        }
        while self.eat("|") {
            if !self.member() {
                return false;
            }
        }
        true
    }

    /// Types separated by commas up to `close`, the `*` of a signature allowed before each.
    fn listed(&mut self, close: &str) -> bool {
        loop {
            if self.eat(close) {
                return true;
            }
            self.eat("**");
            self.eat("*");
            if !self.union() {
                return false;
            }
            if !self.eat(",") {
                return self.eat(close);
            }
        }
    }
}

/// `int`, `List[str] | None`, the `int, str` of an unpacking or the `(int) -> str` of a function.
pub(super) fn is_type_comment(written: &str) -> bool {
    let mut reader = Reader { rest: written };
    if reader.eat("(") {
        // the parameters of a function type, or a type in parentheses
        if !reader.listed(")") {
            return false;
        }
        if reader.eat("->") && !reader.union() {
            return false;
        }
    } else {
        loop {
            if !reader.union() {
                return false;
            }
            if !reader.eat(",") || reader.rest.trim().is_empty() {
                break;
            }
        }
    }
    reader.rest.trim().is_empty()
}

#[cfg(test)]
mod tests {
    use super::is_type_comment;

    #[test]
    fn types_and_signatures_are_read() {
        for written in ["int", "List[str] | None", "int, str", "(int, *str, **Any) -> Dict[str, int]", "(...) -> None", "Callable[[int], 'Other']", "a.b.C", "Literal[-1, 'x y']"] {
            assert!(is_type_comment(written), "{written}");
        }
    }

    #[test]
    fn prose_is_not() {
        for written in ["see the List of users", "a Path, or None", "(see Path)", "List[str] here", "-> int"] {
            assert!(!is_type_comment(written), "{written}");
        }
    }
}
