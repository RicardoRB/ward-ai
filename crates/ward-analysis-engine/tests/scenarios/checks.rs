//! `forbidden-node`: each condition of the check, over one hand-built Java-like tree.
use super::common::{FixedFrontend, branch, forbidden, unit};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::AnalysisLanguage::Java;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::{
    CheckRegistry, DeclarativeRuleMatcher, FrontendSupport, ModifierTables, RuleEngine,
};
use ward_analysis_engine::domain::check::ModifierTable;
use ward_analysis_engine::domain::rule::RuleMatcher;
use ward_analysis_engine::domain::rule::RuleRunResult;

/// Lays tokens out on lines, one space apart, with offsets that grow through the file.
struct Layout {
    line: usize,
    column: usize,
    offset: usize,
}

impl Layout {
    fn tok(&mut self, kind: &str, text: &str) -> SyntaxNode {
        let length = text.chars().count();
        let span = Span::new(
            self.line,
            self.column,
            self.line,
            self.column + length - 1,
            self.offset,
            self.offset + length,
        )
        .expect("span");
        self.column += length + 1;
        self.offset += length + 1;
        let mut node = SyntaxNode::leaf(kind.to_owned(), span);
        node.fields.insert("text", text.to_owned());
        node
    }

    fn newline(&mut self) {
        self.line += 1;
        self.column = 1;
    }

    fn words(&mut self, words: &[&str]) -> Vec<SyntaxNode> {
        words.iter().map(|word| self.tok("TOKEN", word)).collect()
    }
}

/// ```text
/// 1  class Foo {
/// 2  public static void run ( ) {
/// 3  if ( x ) ;
/// 4  x.y ( ) ;
/// 5  }
/// 6  private int size ;
/// 7  }
/// ```
fn sample() -> SyntaxNode {
    let mut at = Layout {
        line: 1,
        column: 1,
        offset: 0,
    };
    let mut class = at.words(&["class", "Foo", "{"]);
    at.newline();
    let public = branch("modifier", at.words(&["public"]));
    let statik = branch("modifier", at.words(&["static"]));
    let mut method = at.words(&["void", "run", "(", ")"]);
    let open = at.tok("TOKEN", "{");
    at.newline();
    let iff = branch("ifStatement", at.words(&["if", "(", "x", ")", ";"]));
    at.newline();
    let call = branch("call", at.words(&["x.y", "(", ")", ";"]));
    at.newline();
    let close = at.tok("TOKEN", "}");
    method.push(branch("block", vec![open, iff, call, close]));
    let method = branch("methodDeclaration", method);
    let first = branch("member", vec![public, statik, method]);
    at.newline();
    let private = branch("modifier", at.words(&["private"]));
    let field = branch("fieldDeclaration", at.words(&["int", "size", ";"]));
    let second = branch("member", vec![private, field]);
    at.newline();
    let end = at.tok("TOKEN", "}");
    class.extend([first, second, end]);
    branch("file", vec![branch("classDeclaration", class)])
}

struct Tables;

impl ModifierTables for Tables {
    fn for_language(
        &self,
        _language: ward_analysis_api::domain::ir::AnalysisLanguage,
    ) -> ModifierTable {
        let visibility: BTreeSet<String> =
            ["public", "private", "protected"].map(str::to_owned).into();
        ModifierTable::new(
            ["modifier".to_owned()].into(),
            BTreeMap::from([("visibility".to_owned(), visibility)]),
        )
    }
}

fn run_forbidden(path: &str, kinds: &[&str], extra: &str) -> RuleRunResult {
    let frontend = Arc::new(FixedFrontend::default().with(path, sample(), vec![]));
    let support = FrontendSupport::new(Java, Arc::clone(&frontend) as Arc<dyn LanguageFrontend>);
    let matcher = DeclarativeRuleMatcher::with_modifiers(CheckRegistry::empty(), Arc::new(Tables));
    RuleEngine::new(Arc::new(matcher)).run(
        &[unit(path, Java, "x")],
        &[support],
        &[forbidden("ward:java/x", Java, kinds, extra)],
    )
}

fn hits_in(path: &str, kinds: &[&str], extra: &str) -> Vec<(usize, usize)> {
    let result = run_forbidden(path, kinds, extra);
    assert!(
        result.execution_errors().is_empty(),
        "{:?}",
        result.execution_errors()
    );
    result
        .findings()
        .iter()
        .map(|f| (f.line().expect("line"), f.column().expect("column")))
        .collect()
}

fn hits(kinds: &[&str], extra: &str) -> Vec<(usize, usize)> {
    hits_in("A.java", kinds, extra)
}

const ALL: [&str; 3] = ["ifStatement", "call", "fieldDeclaration"];

#[test]
fn kinds_alone_report_every_node_of_those_kinds_with_its_text_in_the_message() {
    assert_eq!(hits(&ALL, ""), [(3, 1), (4, 1), (6, 9)]);
    assert_eq!(hits(&["methodDeclaration>block"], ""), [(2, 15)]);
    assert_eq!(hits(&["methodDeclaration>nothing"], ""), []);
}

#[test]
fn text_must_match_and_a_keyword_pattern_reads_the_first_token() {
    assert_eq!(
        hits(&["ifStatement", "call"], "text = \"x\\\\.y\"\n"),
        [(4, 1)]
    );
    assert_eq!(
        hits(&["ifStatement", "call"], "text = \"^if|^while\"\n"),
        [(3, 1)]
    );
    assert_eq!(hits(&["call"], "text = \"^if\"\n"), []);
}

#[test]
fn a_child_a_parent_and_a_path_must_be_there() {
    assert_eq!(
        hits(&["methodDeclaration"], "with-child = [\"block\"]\n"),
        [(2, 15)]
    );
    assert_eq!(
        hits(&["methodDeclaration"], "with-child = [\"nothing\"]\n"),
        []
    );
    assert_eq!(hits(&["methodDeclaration"], "without-child = [\"block\"]\n"), []);
    assert_eq!(
        hits(&["methodDeclaration"], "without-child = [\"nothing\"]\n"),
        [(2, 15)]
    );
    assert_eq!(
        hits(&["ifStatement", "call"], "parent = [\"block\"]\n"),
        [(3, 1), (4, 1)]
    );
    assert_eq!(hits(&["ifStatement"], "parent = [\"member\"]\n"), []);
    assert_eq!(
        hits(&["call"], "parent-path = \"block>methodDeclaration\"\n"),
        [(4, 1)]
    );
    assert_eq!(
        hits(&["call"], "parent-path = \"x|block>methodDeclaration\"\n"),
        [(4, 1)]
    );
    assert_eq!(
        hits(&["call"], "parent-path = \"block>fieldDeclaration\"\n"),
        []
    );
    assert_eq!(
        hits(&ALL, "not-parent-path = \"block>methodDeclaration\"\n"),
        [(6, 9)]
    );
}

#[test]
fn the_text_around_a_node_can_be_required_or_forbidden() {
    assert_eq!(hits(&["call"], "parent-text = \"if\"\n"), [(4, 1)]);
    assert_eq!(hits(&["fieldDeclaration"], "parent-text = \"if\"\n"), []);
    assert_eq!(hits(&["call"], "not-parent-text = \"if\"\n"), []);
    assert_eq!(hits(&["call"], "not-parent-text = \"zzz\"\n"), [(4, 1)]);
    assert_eq!(
        hits(&["methodDeclaration"], "not-root-text = \"private\"\n"),
        []
    );
    assert_eq!(
        hits(&["methodDeclaration"], "not-root-text = \"zzz\"\n"),
        [(2, 15)]
    );
    let kinds = "ancestor-kinds = [\"methodDeclaration\"]\n";
    assert_eq!(
        hits(&["call"], &format!("{kinds}not-ancestor-text = \"if\"\n")),
        []
    );
    assert_eq!(
        hits(&["call"], &format!("{kinds}not-ancestor-text = \"zzz\"\n")),
        [(4, 1)]
    );
}

#[test]
fn the_scope_of_a_node_is_its_function_or_the_file_and_name_stands_for_its_dotted_name() {
    assert_eq!(hits(&["call"], "scope-text = \"%name%\"\n"), [(4, 1)]);
    assert_eq!(hits(&["call"], "scope-text = \"%name%z\"\n"), []);
    assert_eq!(hits(&["call"], "not-scope-text = \"%name%\"\n"), []);
    assert_eq!(hits(&["call"], "not-scope-text = \"%name%z\"\n"), [(4, 1)]);
    // The field is in no function: its scope is the file.
    assert_eq!(
        hits(&["fieldDeclaration"], "scope-text = \"%name%\"\n"),
        [(6, 9)]
    );
}

#[test]
fn modifiers_come_from_the_wrappers_around_the_declaration() {
    assert_eq!(
        hits(&["methodDeclaration"], "modifiers = [\"public\"]\n"),
        [(2, 15)]
    );
    assert_eq!(
        hits(
            &["methodDeclaration"],
            "modifiers = [\"public\", \"static\"]\n"
        ),
        [(2, 15)]
    );
    assert_eq!(
        hits(&["methodDeclaration"], "not-modifiers = [\"static\"]\n"),
        []
    );
    assert_eq!(
        hits(&["fieldDeclaration"], "modifiers = [\"private\"]\n"),
        [(6, 9)]
    );
    assert_eq!(
        hits(&["fieldDeclaration"], "modifiers = [\"public\"]\n"),
        []
    );
    let both = ["methodDeclaration", "fieldDeclaration"];
    assert_eq!(
        hits(&both, "modifiers = [\"visibility\"]\n"),
        [(2, 15), (6, 9)]
    );
    assert_eq!(hits(&both, "not-modifiers = [\"visibility\"]\n"), []);
}

#[test]
fn inside_and_not_inside_look_at_the_ancestors() {
    let both = ["call", "fieldDeclaration"];
    assert_eq!(hits(&both, "inside = [\"methodDeclaration\"]\n"), [(4, 1)]);
    assert_eq!(
        hits(&both, "not-inside = [\"methodDeclaration\"]\n"),
        [(6, 9)]
    );
    assert_eq!(
        hits(&both, "inside = [\"member>methodDeclaration\"]\n"),
        [(4, 1)]
    );
}

#[test]
fn sources_limit_the_files_a_check_reads() {
    assert_eq!(
        hits_in("src/test/A.java", &["call"], "sources = \"main\"\n"),
        []
    );
    assert_eq!(
        hits_in("src/test/A.java", &["call"], "sources = \"test\"\n"),
        [(4, 1)]
    );
    assert_eq!(
        hits_in("src/main/A.java", &["call"], "sources = \"app\"\n"),
        [(4, 1)]
    );
    assert_eq!(hits_in("a.config.ts", &["call"], "sources = \"app\"\n"), []);
    for path in ["app/not-found.tsx", "web/app/blog/page.tsx", "src/pages/index.ts", "routes/home.tsx", "A.stories.tsx"] {
        assert_eq!(hits_in(path, &["call"], "sources = \"app\"\n"), [], "{path}");
    }
    assert_eq!(hits_in("src/app.ts", &["call"], "sources = \"app\"\n"), [(4, 1)]);
    assert_eq!(hits_in("A.java", &["call"], "sources = \"test\"\n"), []);
}

#[test]
fn position_conditions_read_the_siblings_and_ancestors() {
    assert_eq!(
        hits(&["methodDeclaration"], "spaced-text = \"void run \\\\(\"\n"),
        [(2, 15)]
    );
    assert_eq!(
        hits(&["methodDeclaration"], "spaced-text = \"voidrun\"\n"),
        []
    );
    assert_eq!(hits(&["call"], "last-in = \"block\"\n"), [(4, 1)]);
    assert_eq!(hits(&["call"], "last-in = \"member\"\n"), []);
    assert_eq!(
        hits(&["methodDeclaration"], "last-in = \"methodDeclaration\"\n"),
        [(2, 15)]
    );
    assert_eq!(hits(&["call"], "last-in = \"nothing\"\n"), []);
    let before = "previous-of = \"call\"\n";
    assert_eq!(
        hits(&["call"], &format!("{before}not-previous-text = \"if\"\n")),
        []
    );
    assert_eq!(
        hits(&["call"], &format!("{before}not-previous-text = \"zzz\"\n")),
        [(4, 1)]
    );
    assert_eq!(
        hits(
            &["ifStatement"],
            &format!("{before}not-previous-text = \"zzz\"\n")
        ),
        [(3, 1)]
    );
}

#[test]
fn previous_shape_needs_a_sibling_before_the_node_that_has_the_shape() {
    let before = "previous-of = \"call\"\n";
    assert_eq!(
        hits(&["call"], &format!("{before}previous-shape = [\"(ifStatement ..)\"]\n")),
        [(4, 1)]
    );
    assert_eq!(
        hits(&["call"], &format!("{before}previous-shape = [\"(call ..)\"]\n")),
        []
    );
    let first = "previous-of = \"ifStatement\"\n";
    assert_eq!(
        hits(&["ifStatement"], &format!("{first}previous-shape = [\"(ifStatement ..)\"]\n")),
        []
    );
    assert_eq!(
        hits(&["classDeclaration"], "previous-of = \"nothing\"\nprevious-shape = [\"(call ..)\"]\n"),
        []
    );
}

#[test]
fn every_ancestor_of_a_kind_must_match_unless_it_is_an_implicit_member() {
    let kinds = "every-ancestor-kinds = [\"member\"]\n";
    assert_eq!(
        hits(
            &["call"],
            &format!("{kinds}every-ancestor-text = \"public\"\n")
        ),
        [(4, 1)]
    );
    assert_eq!(
        hits(
            &["call"],
            &format!("{kinds}every-ancestor-text = \"private\"\n")
        ),
        []
    );
    let implicit = |host: &str| {
        format!(
            "{kinds}every-ancestor-text = \"private\"\nimplicit-ancestor-in = \"{host}\"\n\
             implicit-ancestor-text = \"^public\"\n"
        )
    };
    assert_eq!(hits(&["call"], &implicit("file")), [(4, 1)]);
    assert_eq!(hits(&["call"], &implicit("nothing")), []);
}

#[test]
fn shapes_can_read_the_parent_the_nearest_ancestor_and_the_file() {
    let shape = |key: &str, shape: &str| format!("{key} = [\"{shape}\"]\n");
    assert_eq!(hits(&["call"], &shape("parent-shape", "(block ..)")), [(4, 1)]);
    assert_eq!(hits(&["call"], &shape("parent-shape", "(ifStatement ..)")), []);
    let kinds = "ancestor-kinds = [\"methodDeclaration\"]\n";
    let with = |key: &str, text: &str| format!("{kinds}{}", shape(key, text));
    assert_eq!(hits(&["call"], &with("ancestor-shape", "(methodDeclaration ..)")), [(4, 1)]);
    assert_eq!(hits(&["call"], &with("ancestor-shape", "(fieldDeclaration ..)")), []);
    assert_eq!(hits(&["call"], &with("not-ancestor-shape", "(methodDeclaration ..)")), []);
    assert_eq!(hits(&["call"], &shape("not-root-shape", "(^ (fieldDeclaration ..))")), []);
    assert_eq!(hits(&["call"], &shape("not-root-shape", "(^ (zzz ..))")), [(4, 1)]);
}

#[test]
fn a_report_shape_moves_the_finding_to_the_first_node_below_that_has_it() {
    let at = |shape: &str| hits(&["methodDeclaration>block"], &format!("report-shape = [\"{shape}\"]\n"));
    assert_eq!(at("(call ..)"), [(4, 1)]);
    assert_eq!(at("(zzz ..)"), [(2, 15)]);
}

#[test]
fn report_from_parent_searches_the_parent_of_the_matched_node_for_the_report_shape() {
    let at = |from: &str, shape: &str| {
        hits(&["call"], &format!("report-from = \"{from}\"\nreport-shape = [\"{shape}\"]\n"))
    };
    // The call holds no `if`; its parent, the block, does, before the call in document order.
    assert_eq!(at("node", "(ifStatement ..)"), [(4, 1)]);
    assert_eq!(at("parent", "(ifStatement ..)"), [(3, 1)], "the finding stands at the sibling of the call");
    assert_eq!(at("parent", "(zzz ..)"), [(4, 1)], "a parent without the shape keeps the matched node");
}

#[test]
fn a_report_from_other_than_node_or_parent_is_refused() {
    let rule = forbidden("ward:java/x", Java, &["call"], "report-from = \"sibling\"\n");
    let matcher = DeclarativeRuleMatcher::with_modifiers(CheckRegistry::empty(), Arc::new(Tables));
    let error = matcher.compile(&rule).err().expect("refused");
    assert!(error.to_string().contains("report-from must be node or parent"), "{error}");
}

#[test]
fn a_capture_of_the_shape_keeps_its_value_in_the_scope_shapes() {
    let own = "shape = [\"(call $n:TOKEN ..)\"]\n";
    // The call starts with the word `x.y`; the scope (the method) has a node with the same words.
    let scope = |key: &str, text: &str| format!("{own}{key} = [\"{text}\"]\n");
    assert_eq!(hits(&["call"], &scope("scope-shape", "(^ (call $n ..))")), [(4, 1)]);
    assert_eq!(hits(&["call"], &scope("not-scope-shape", "(^ (ifStatement $n ..))")), [(4, 1)]);
    assert_eq!(hits(&["call"], &scope("not-scope-shape", "(^ (call $n ..))")), []);
}

#[test]
fn a_capture_of_the_shape_keeps_its_value_in_the_root_shapes() {
    let own = "shape = [\"(call $n:TOKEN ..)\"]\n";
    let root = |shape: &str| hits(&["call"], &format!("{own}not-root-shape = [\"{shape}\"]\n"));
    // The call starts with `x.y`, so the file has no `if` that starts with the same words.
    assert_eq!(root("(^ (ifStatement $n ..))"), [(4, 1)]);
    assert_eq!(root("(^ (call $n ..))"), []);
}

#[test]
fn scope_shapes_apply_only_to_the_kinds_named_by_scope_shape_for() {
    let only_calls = "scope-shape = [\"(^ (zzz ..))\"]\nscope-shape-for = [\"call\"]\n";
    assert_eq!(hits(&["call", "ifStatement"], only_calls), [(3, 1)]);
    let everywhere = "scope-shape = [\"(^ (zzz ..))\"]\n";
    assert_eq!(hits(&["call", "ifStatement"], everywhere), []);
}

fn messages(kinds: &[&str], extra: &str) -> Vec<String> {
    let result = run_forbidden("A.java", kinds, extra);
    result
        .findings()
        .iter()
        .map(|f| format!("{}:{}", f.line().expect("line"), f.message()))
        .collect()
}

#[test]
fn a_node_inside_a_message_inside_kind_gets_the_message_inside() {
    let both = ["call", "fieldDeclaration"];
    let inside = "message-inside-kinds = [\"methodDeclaration\"]\nmessage-inside = \"in a method: {value}\"\n";
    assert_eq!(
        messages(&both, inside),
        ["4:in a method: x.y();", "6:found intsize;"]
    );
    assert_eq!(
        messages(&both, ""),
        ["4:found x.y();", "6:found intsize;"]
    );
}
