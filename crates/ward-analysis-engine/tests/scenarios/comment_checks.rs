//! `preceding-comment`: which declarations need a comment before them, over a one-line tree.
use super::common::{branch, leaf};
use super::core_checks::reported;
use ward_analysis_api::domain::ir::SyntaxNode;

/// Lays tokens out on one line, one space apart, so that the offsets grow through the file.
struct Line {
    column: usize,
}

impl Line {
    fn tok(&mut self, kind: &str, text: &str) -> SyntaxNode {
        let node = leaf(kind, text, 1, self.column);
        self.column += text.chars().count() + 1;
        node
    }

    fn modifier(&mut self, text: &str) -> SyntaxNode {
        let token = self.tok("TOKEN", text);
        branch("modifier", vec![token])
    }

    /// The modifier (none for a bare declaration) and the name that open a declaration.
    fn head(&mut self, modifier: Option<&str>, name: &str) -> Vec<SyntaxNode> {
        let mut parts: Vec<SyntaxNode> = modifier.map(|text| self.modifier(text)).into_iter().collect();
        parts.push(self.tok("TOKEN", name));
        parts
    }

    /// A declaration of `kind` with no members.
    fn member(&mut self, kind: &str, modifier: Option<&str>, name: &str) -> SyntaxNode {
        let head = self.head(modifier, name);
        branch(kind, head)
    }
}

/// `kind` with `head` and then a body of `members`.
fn with_body(kind: &str, mut head: Vec<SyntaxNode>, members: Vec<SyntaxNode>) -> SyntaxNode {
    head.push(branch("classBody", members));
    branch(kind, head)
}

fn undocumented(tree: SyntaxNode) -> Vec<String> {
    let body = "check = \"preceding-comment\"\nkinds = [\"classDeclaration\", \"interfaceDeclaration\", \"methodDeclaration\"]\nmodifiers = [\"modifier\"]\nrequired = \"public\"\nmessage = \"comment {value}\"\n";
    reported(body, "A.java", "x", tree)
}

fn class_with(visibility: &str, members: impl FnOnce(&mut Line) -> Vec<SyntaxNode>) -> SyntaxNode {
    let mut at = Line { column: 1 };
    let head = at.head(Some(visibility), "C");
    let members = members(&mut at);
    branch("file", vec![with_body("classDeclaration", head, members)])
}

#[test]
fn a_public_declaration_needs_a_comment_just_before_it() {
    let tree = class_with("public", |at| {
        let first = at.member("methodDeclaration", Some("public"), "a");
        let comment = at.tok("comment", "// b");
        let second = at.member("methodDeclaration", Some("public"), "b");
        vec![first, comment, second]
    });
    // The class and its first method have no comment before them; the second method has one.
    assert_eq!(undocumented(tree), ["1:1:comment ", "1:10:comment "]);
}

#[test]
fn a_declaration_without_the_required_modifier_is_not_checked() {
    let tree = class_with("public", |at| vec![at.member("methodDeclaration", Some("private"), "a")]);
    assert_eq!(undocumented(tree), ["1:1:comment "]);
}

#[test]
fn a_declaration_inside_one_that_is_not_checked_is_not_checked_either() {
    let tree = class_with("private", |at| vec![at.member("methodDeclaration", Some("public"), "a")]);
    assert!(undocumented(tree).is_empty());
}

#[test]
fn a_member_of_an_interface_is_public_without_saying_so() {
    let mut at = Line { column: 1 };
    let head = at.head(Some("public"), "I");
    let method = at.member("methodDeclaration", None, "a");
    let interface = with_body("interfaceDeclaration", head, vec![method]);
    assert_eq!(undocumented(branch("file", vec![interface])), ["1:1:comment ", "1:10:comment "]);
}
