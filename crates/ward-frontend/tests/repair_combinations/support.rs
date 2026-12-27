//! Parses every form of a language next to every other one and compares the trees.

use ward_analysis_api::domain::ir::SyntaxNode;

/// The forms of one language and what of them is known not to work yet.
pub struct Forms<'a> {
    /// One form at least for each repair or rewrite of the parser.
    pub repaired: &'a [&'a str],
    /// Usual code that holds the words and signs the repairs look for.
    pub usual: &'a [&'a str],
    /// Forms that are valid only before all others, such as `import` declarations.
    pub headers: &'a [&'a str],
    /// Pairs that are a syntax error; such a pair fails once it is read.
    pub not_read: &'a [(&'a str, &'a str)],
    /// Pairs read without error but into another tree; such a pair fails once it is right.
    pub other_tree: &'a [(&'a str, &'a str)],
    /// Sets of forms that are a syntax error in one file in that order; a set fails once read.
    pub not_read_together: &'a [&'a [&'a str]],
    /// The kinds of the nodes that only hold the declarations of a file.
    pub containers: &'a [&'a str],
}

/// The kinds that separate or end declarations and so depend on what follows.
const SEPARATORS: [&str; 9] = ["';'", "eos", "comment", "NL", "anysemi", "NEWLINE", "INDENT", "DEDENT", "EOF"];

/// The depth, kind and text of every node, without the separators.
fn outline(node: &SyntaxNode, depth: usize, out: &mut Vec<String>) {
    let text = node.fields.get("text").map_or("", String::as_str);
    if SEPARATORS.contains(&node.kind.as_str()) || text == "<EOF>" {
        return;
    }
    out.push(format!("{depth} {} {text}", node.kind));
    node.children.iter().for_each(|child| outline(child, depth + 1, out));
}

/// The outline of what `node` holds, without the containers of the declarations: an empty node
/// directly in one, such as an import list, is left out.
fn declarations(node: &SyntaxNode, containers: &[&str], out: &mut Vec<String>) {
    for child in &node.children {
        if containers.contains(&child.kind.as_str()) {
            declarations(child, containers, out);
        } else if !child.children.is_empty() || child.fields.contains_key("text") {
            outline(child, 0, out);
        }
    }
}

/// The example of every repair and rewrite of `language`, as its parser lists them.
pub fn examples_of(language: &str) -> Vec<&'static str> {
    ward_frontend::infrastructure::repair_examples::examples()
        .iter()
        .filter(|example| example.language == language)
        .map(|example| example.text)
        .collect()
}

type Shape<'a> = dyn Fn(&str) -> Result<SyntaxNode, (usize, usize)> + 'a;

impl Forms<'_> {
    fn read(&self, text: &str, shape: &Shape) -> Result<Vec<String>, (usize, usize)> {
        let tree = shape(text)?;
        let mut out = Vec::new();
        declarations(&tree, self.containers, &mut out);
        Ok(out)
    }

    fn alone(&self, form: &str, shape: &Shape) -> Vec<String> {
        self.read(form, shape).unwrap_or_else(|at| panic!("{at:?} alone:\n{form}"))
    }

    /// Headers first, so that a pair in which the second is a header is never tried.
    fn all(&self) -> Vec<&str> {
        [self.headers, self.repaired, self.usual].concat()
    }

    fn listed(&self, list: &[(&str, &str)], first: &str, second: &str) -> bool {
        list.iter().any(|&(a, b)| a == first && b == second)
    }

    /// What is wrong with `first` next to `second`, if anything.
    fn check(&self, (first, first_alone): (&str, &[String]), (second, second_alone): (&str, &[String]), shape: &Shape) -> Option<String> {
        let text = format!("{first}\n{second}\n");
        let read = self.read(&text, shape);
        let expected = [first_alone, second_alone].concat();
        if self.listed(self.not_read, first, second) {
            return read.is_ok().then(|| format!("read, so take it out of NOT_READ:\n{text}"));
        }
        if self.listed(self.other_tree, first, second) {
            return (read.is_err() || read == Ok(expected))
                .then(|| format!("right or unread, so take it out of OTHER_TREE:\n{text}"));
        }
        match read {
            Ok(both) if both == expected => None,
            Ok(_) => Some(format!("another tree:\n{text}")),
            Err(at) => Some(format!("syntax error at {at:?}:\n{text}")),
        }
    }

    /// Asserts that each form, next to each other one and itself, reads as the two alone.
    pub fn assert_pairs(&self, shape: &Shape) {
        let forms = self.all();
        let alone: Vec<Vec<String>> = forms.iter().map(|form| self.alone(form, shape)).collect();
        let mut wrong = Vec::new();
        for (first, first_alone) in forms.iter().zip(&alone) {
            for (second, second_alone) in forms.iter().zip(&alone) {
                if self.headers.contains(second) && !self.headers.contains(first) {
                    continue;
                }
                wrong.extend(self.check((first, first_alone), (second, second_alone), shape));
            }
        }
        assert!(wrong.is_empty(), "{} pairs\n{}", wrong.len(), wrong.join("\n"));
    }

    /// Asserts that one file with every form reads as they do alone. A form that is the second of
    /// a listed pair, or the last of a set not read together, is left out.
    pub fn assert_together(&self, shape: &Shape) {
        let pairs = [self.not_read, self.other_tree].concat();
        let left_out = |form: &str| {
            pairs.iter().any(|&(a, b)| b == form && a != b) || self.not_read_together.iter().any(|set| set.last() == Some(&form))
        };
        let forms: Vec<&str> = self.all().into_iter().filter(|form| !left_out(form)).collect();
        let expected: Vec<String> = forms.iter().flat_map(|form| self.alone(form, shape)).collect();
        let text = forms.join("\n");
        let read = self.read(&text, shape).unwrap_or_else(|at| panic!("syntax error at {at:?} in:\n{text}"));
        let differs = read.iter().zip(&expected).position(|(a, b)| a != b).unwrap_or(read.len().min(expected.len()));
        assert!(read == expected, "another tree from entry {differs} ({:?}) of:\n{text}", read.get(differs));
        for set in self.not_read_together {
            let text = set.join("\n");
            assert!(self.read(&text, shape).is_err(), "read, so take it out of not_read_together:\n{text}");
        }
    }
}
