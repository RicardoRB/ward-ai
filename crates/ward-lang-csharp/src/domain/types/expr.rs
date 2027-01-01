//! A written type, read from the tokens of its node: a keyword or a dotted name with type
//! arguments, `?` and array ranks. Anything else (tuples, pointers, `::`) is not read.

use crate::domain::syntax::text;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The keyword types and the `System` type each names; the flag tells a primitive.
const KEYWORDS: [(&str, &str, bool); 17] = [
    ("int", "System.Int32", true),
    ("uint", "System.UInt32", true),
    ("long", "System.Int64", true),
    ("ulong", "System.UInt64", true),
    ("short", "System.Int16", true),
    ("ushort", "System.UInt16", true),
    ("byte", "System.Byte", true),
    ("sbyte", "System.SByte", true),
    ("bool", "System.Boolean", true),
    ("char", "System.Char", true),
    ("float", "System.Single", true),
    ("double", "System.Double", true),
    ("decimal", "System.Decimal", true),
    ("string", "System.String", false),
    ("object", "System.Object", false),
    ("void", "void", true),
    ("nint", "System.IntPtr", true),
];

/// One name of a dotted type name, with its type arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Segment {
    pub name: String,
    pub args: Vec<TypeExpr>,
}

/// What a written type starts with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Head {
    /// A keyword: the `System` name and whether it is a primitive.
    Keyword(&'static str, bool),
    /// A dotted name.
    Path(Vec<Segment>),
    /// `(T a, U b)`: the elements with their names, empty for one that has none.
    Tuple(Vec<(String, TypeExpr)>),
}

impl Head {
    /// The keyword that names the `System` type `system`; none when no keyword does.
    pub fn keyword(system: &str, primitive: bool) -> Option<Self> {
        KEYWORDS.iter().find(|(_, name, flag)| *name == system && *flag == primitive).map(|(_, name, flag)| Self::Keyword(name, *flag))
    }
}

/// A written type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct TypeExpr {
    pub head: Head,
    pub nullable: bool,
    pub arrays: usize,
}

impl TypeExpr {
    /// The type written in `node`, or none when it uses a form that is not read.
    pub fn of(node: &SyntaxNode) -> Option<Self> {
        let mut tokens = Vec::new();
        leaves(node, &mut tokens);
        Self::parse(&tokens)
    }

    /// The last name of a dotted type name; none for a keyword.
    pub fn last_name(&self) -> Option<&str> {
        match &self.head {
            Head::Path(segments) => segments.last().map(|segment| segment.name.as_str()),
            Head::Keyword(..) | Head::Tuple(_) => None,
        }
    }

    /// A type named by one identifier.
    pub fn named(name: &str) -> Self {
        Self { head: Head::Path(vec![Segment { name: name.to_owned(), args: Vec::new() }]), nullable: false, arrays: 0 }
    }

    /// The type written in `text`, as the library table writes it.
    pub fn from_text(text: &str) -> Option<Self> {
        let mut tokens = Vec::new();
        let mut word = String::new();
        for c in text.chars() {
            if c.is_alphanumeric() || c == '_' {
                word.push(c);
                continue;
            }
            if !word.is_empty() {
                tokens.push(std::mem::take(&mut word));
            }
            if !c.is_whitespace() {
                tokens.push(c.to_string());
            }
        }
        if !word.is_empty() {
            tokens.push(word);
        }
        Self::parse(&tokens)
    }

    fn parse(tokens: &[String]) -> Option<Self> {
        let mut at = 0;
        let found = parse_type(tokens, &mut at)?;
        (at == tokens.len()).then_some(found)
    }
}

fn leaves(node: &SyntaxNode, tokens: &mut Vec<String>) {
    if node.children.is_empty() {
        tokens.push(text(node));
    }
    node.children.iter().for_each(|child| leaves(child, tokens));
}

fn is_name(token: &str) -> bool {
    let token = token.strip_prefix('@').unwrap_or(token);
    token.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_')
        && token.chars().all(|c| c.is_alphanumeric() || c == '_')
        && !KEYWORDS.iter().any(|(word, _, _)| *word == token)
}

fn parse_type(tokens: &[String], at: &mut usize) -> Option<TypeExpr> {
    let first = tokens.get(*at)?;
    let head = if let Some((_, system, primitive)) = KEYWORDS.iter().find(|(word, _, _)| word == first) {
        *at += 1;
        Head::Keyword(system, *primitive)
    } else if first == "(" {
        *at += 1;
        Head::Tuple(parse_elements(tokens, at)?)
    } else {
        Head::Path(parse_path(tokens, at)?)
    };
    let mut found = TypeExpr { head, nullable: false, arrays: 0 };
    loop {
        match tokens.get(*at).map(String::as_str) {
            Some("?") if !found.nullable && found.arrays == 0 => {
                found.nullable = true;
                *at += 1;
            }
            Some("[") => {
                *at += 1;
                while tokens.get(*at).is_some_and(|t| t == ",") {
                    *at += 1;
                }
                if tokens.get(*at)? != "]" {
                    return None;
                }
                *at += 1;
                found.arrays += 1;
            }
            _ => return Some(found),
        }
    }
}

/// The elements of a tuple type after its `(`, two or more.
fn parse_elements(tokens: &[String], at: &mut usize) -> Option<Vec<(String, TypeExpr)>> {
    let mut found = Vec::new();
    loop {
        let element = parse_type(tokens, at)?;
        let name = tokens.get(*at).filter(|t| is_name(t)).cloned().unwrap_or_default();
        *at += usize::from(!name.is_empty());
        found.push((name, element));
        match tokens.get(*at).map(String::as_str) {
            Some(",") => *at += 1,
            Some(")") if found.len() > 1 => {
                *at += 1;
                return Some(found);
            }
            _ => return None,
        }
    }
}

fn parse_path(tokens: &[String], at: &mut usize) -> Option<Vec<Segment>> {
    let mut segments = Vec::new();
    loop {
        let name = tokens.get(*at).filter(|t| is_name(t))?;
        *at += 1;
        let mut args = Vec::new();
        if tokens.get(*at).is_some_and(|t| t == "<") {
            *at += 1;
            loop {
                args.push(parse_type(tokens, at)?);
                match tokens.get(*at).map(String::as_str) {
                    Some(",") => *at += 1,
                    Some(">") => {
                        *at += 1;
                        break;
                    }
                    _ => return None,
                }
            }
        }
        segments.push(Segment { name: name.strip_prefix('@').unwrap_or(name).to_owned(), args });
        if tokens.get(*at).is_some_and(|t| t == ".") {
            *at += 1;
        } else {
            return Some(segments);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Option<TypeExpr> {
        TypeExpr::from_text(text)
    }

    #[test]
    fn keywords_names_arguments_nullables_and_arrays_are_read() {
        assert_eq!(read("int").map(|t| t.head), Some(Head::Keyword("System.Int32", true)));
        let map = read("A.B<int, C<D>>?").expect("type");
        assert!(map.nullable);
        let Head::Path(path) = map.head else { panic!("path") };
        assert_eq!(path.len(), 2);
        assert_eq!(path[1].args.len(), 2);
        assert_eq!(read("int[,][]").map(|t| t.arrays), Some(2));
        let Some(Head::Tuple(elements)) = read("(int A, string)[]").map(|t| t.head) else { panic!("tuple") };
        assert_eq!(elements.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["A", ""]);
    }

    #[test]
    fn a_form_that_is_not_read_gives_none() {
        assert_eq!(read("(int)"), None);
        assert_eq!(read("int*"), None);
        assert_eq!(read("A::B"), None);
        assert_eq!(read(""), None);
    }

    #[test]
    fn the_last_name_of_a_dotted_type_is_its_own_name_and_a_keyword_or_tuple_has_none() {
        let last = |text: &str| read(text).and_then(|t| t.last_name().map(str::to_owned));
        assert_eq!(last("System.Collections.Generic.List<int>"), Some("List".to_owned()));
        assert_eq!(last("T?[]"), Some("T".to_owned()));
        assert_eq!(last("T?"), Some("T".to_owned()));
        assert_eq!(last("int"), None);
        assert_eq!(last("(int A, string B)"), None);
    }
}
