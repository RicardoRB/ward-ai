use super::*;

fn span(line: usize, offset: usize) -> Span {
    Span::new(line, 3, line + 1, 9, offset, offset + 70_000).expect("span")
}

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn symbol(name: &str, line: usize) -> Symbol {
    Symbol { name: name.to_owned(), span: span(line, line * 7), kind: "función".to_owned(), detail: String::new() }
}

fn summary() -> FileSummary {
    FileSummary {
        path: "pkg/año.py".to_owned(),
        exports: vec![symbol("run", 1), symbol("𝕏", 4_000_000)],
        imports: vec![Reference { specifier: "pkg.b".to_owned(), span: span(2, 9), deferred: true }, Reference { specifier: "pkg.c".to_owned(), span: Span::NOWHERE, deferred: false }],
        declared: vec![symbol("helper", 1)],
        used_names: set(&["os", "π"]),
        assigned_names: set(&["x"]),
        declared_types: set(&["a.B"]),
        base_types: set(&["B"]),
        global_imports: set(&["System"]),
        types_digest: "0123abcd".to_owned(),
    }
}

/// A node with fields and children, far deeper than a recursive walk could write or read.
fn tree() -> SyntaxNode {
    let mut node = SyntaxNode::leaf("identifier", span(9, 40));
    node.fields.insert("text", "é".repeat(200));
    node.fields.insert("other", String::new());
    for depth in 0..100 {
        let kind = if depth % 2 == 0 { "statement" } else { "block" };
        node = SyntaxNode { children: vec![SyntaxNode::leaf("", span(1, 0)), node].into(), ..SyntaxNode::leaf(kind, span(3, depth)) };
    }
    node
}

/// A graph with a block of every access, site and edge kind.
fn graph() -> ControlFlowGraph {
    let mut first = BasicBlock::plain(0, vec![tree(), SyntaxNode::leaf("x", Span::NOWHERE)], EDGE_KINDS.iter().map(|kind| FlowEdge { target: 1, kind: *kind }).collect());
    first.accesses = ACCESS_KINDS.iter().map(|kind| VariableAccess { name: "v".into(), kind: *kind, span: span(5, 100), declaration: span(2, 4) }).collect();
    first.sites = SITE_KINDS
        .iter()
        .enumerate()
        .map(|(number, kind)| FlowSite {
            kind: *kind,
            name: format!("call{number}").into(),
            qualifier: "a.b".into(),
            receiver_type: (number % 2 == 0).then(|| "Tipo".to_owned()).map(Into::into),
            annotations: vec!["@Ω".to_owned(); number % 3].into(),
            arguments: vec![span(6, 2_000_000_000); number % 2].into(),
            span: span(7, number),
        })
        .collect();
    let exit = BasicBlock::plain(1, Vec::new(), Vec::new());
    ControlFlowGraph::new("Shop#run(1)", span(1, 0), vec![first, exit], 0, 1).expect("graph")
}

fn entry() -> FileEntry {
    FileEntry { summary: Some(summary()), graphs: Some(vec![graph(), graph()]), tree_digest: Some("f00d".to_owned()), subtype_names: set(&["Renderer", "Ünï"]) }
}

#[test]
fn every_field_of_an_entry_is_read_back_as_it_was_written() {
    let entry = entry();
    assert_eq!(decode(&encode(&entry)), Some(entry));
}

#[test]
fn an_entry_without_a_summary_graphs_or_a_tree_digest_is_read_back() {
    let empty = FileEntry { summary: None, graphs: None, tree_digest: None, subtype_names: BTreeSet::new() };
    assert_eq!(decode(&encode(&empty)), Some(empty));
}

#[test]
fn every_byte_of_an_encoded_body_is_ascii_or_part_of_a_written_string() {
    let text = encode(&entry());
    let ascii = encode(&FileEntry { summary: None, graphs: None, tree_digest: None, subtype_names: set(&["a"]) });
    assert!(ascii.is_ascii() && text.len() > ascii.len());
}

#[test]
fn a_cut_or_altered_entry_is_no_entry_and_never_a_panic() {
    let small = FileEntry { summary: Some(summary()), graphs: Some(vec![graph()]), tree_digest: None, subtype_names: BTreeSet::new() };
    let text = encode(&small);
    let (_, body) = text.split_once('\n').expect("digest line");
    for end in (0..text.len()).filter(|end| text.is_char_boundary(*end)) {
        assert_eq!(decode(&text[..end]), None, "cut at {end}");
    }
    for end in 0..body.len() {
        assert_eq!(decode_body(&body.as_bytes()[..end]), None, "body cut at {end}");
    }
    let mut bytes = body.as_bytes().to_vec();
    for at in 0..bytes.len() {
        for flip in [0x01, 0x40, 0x80, 0xff] {
            bytes[at] ^= flip;
            // Without the digest the body may decode, to another entry; it must only not panic.
            let _ = decode_body(&bytes);
            if let Ok(altered) = std::str::from_utf8(&bytes) {
                assert_eq!(decode(&text.replacen(body, altered, 1)), None, "byte {at} flipped by {flip}");
            }
            bytes[at] ^= flip;
        }
    }
}

#[test]
fn bytes_after_the_entry_and_numbers_out_of_range_are_no_entry() {
    let text = encode(&entry());
    let (_, body) = text.split_once('\n').expect("digest line");
    assert_eq!(decode(&encode_summary(&format!("{body}\0"))), None, "a trailing byte");
    let beyond = [b'\x7f'; 40];
    assert_eq!(decode_body(&beyond), None, "a number of more than 64 bits");
    let mut many = String::new();
    number_to(&mut many, u64::MAX);
    assert_eq!(decode_body(many.as_bytes()), None, "a count beyond the text");
}

#[test]
fn an_entry_with_every_kind_keeps_the_bytes_of_format_1() {
    assert_eq!(encode(&entry()).lines().next(), Some("026c2b88209baa29ed8154b3078642bf92dd0e26331eaa698aba7ade0c8ca148"), "raise FORMAT in file_entry.rs when the bytes change");
}

#[test]
fn the_lists_of_a_read_entry_hold_no_spare_room() {
    let read = decode(&encode(&entry())).expect("entry");
    for block in read.graphs.expect("graphs").iter().flat_map(|graph| graph.blocks()) {
        assert_eq!((block.sites.capacity(), block.accesses.capacity(), block.successors.capacity()), (block.sites.len(), block.accesses.len(), block.successors.len()));
    }
}
