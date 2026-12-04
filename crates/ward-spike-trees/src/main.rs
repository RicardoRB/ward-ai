//! Tree-sitter spike of the Rust migration (0.13.0).
//!
//! `dump <out> <dir>...` writes, for every .py and .java file, the tree tree-sitter builds in the
//! format of `SpikeTreeDumpTest` (kind and `line:column-line:column`, columns in UTF-16 units,
//! end inclusive). `diff <golden> <ours>` compares two dump folders and reports how many files are
//! identical, how many golden nodes (kind and span) the other side has, and the kinds it misses.
#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

mod forbidden;
mod java;
mod python;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("dump") if args.len() >= 3 => dump(Path::new(&args[1]), &args[2..]),
        Some("diff") if args.len() == 3 => diff(Path::new(&args[1]), Path::new(&args[2])),
        Some("forbidden") if args.len() == 2 => forbidden::run(Path::new(&args[1])),
        Some("raw") if args.len() == 2 => {
            let file = Path::new(&args[1]);
            let text = fs::read_to_string(file).expect("read source");
            let mut parser = tree_sitter::Parser::new();
            parser
                .set_language(&language(file).expect("a .py or .java file"))
                .expect("grammar version");
            print!(
                "{}",
                render(parser.parse(&text, None).expect("parse").root_node(), &text)
            );
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!(
                "usage: ward-spike-trees dump <out> <dir>... | diff <golden> <ours> | raw <file> | forbidden <repo>"
            );
            ExitCode::from(2)
        }
    }
}

fn dump(out: &Path, dirs: &[String]) -> ExitCode {
    let mut parse = Duration::ZERO;
    let mut shape = Duration::ZERO;
    let mut files = 0;
    for dir in dirs {
        let root = Path::new(dir);
        let name = root.file_name().expect("folder name");
        for file in sources(root) {
            let Some(language) = language(&file) else {
                continue;
            };
            let text = fs::read_to_string(&file).expect("read source");
            let mut parser = tree_sitter::Parser::new();
            parser.set_language(&language).expect("grammar version");
            let start = Instant::now();
            // tree-sitter lexers stop at a NUL byte; U+0001 lexes the same inside strings and comments.
            let parsed = if text.contains('\0') {
                text.replace('\0', "\u{1}")
            } else {
                text.clone()
            };
            let tree = parser.parse(&parsed, None).expect("parse");
            parse += start.elapsed();
            files += 1;
            let relative = file.strip_prefix(root).expect("under root");
            let target = out.join(name).join(format!("{}.tree", relative.display()));
            fs::create_dir_all(target.parent().expect("parent")).expect("create folder");
            let dump = if file.extension().is_some_and(|e| e == "py") {
                let start = Instant::now();
                let src = python::Src::new(&text);
                let shaped = python::shape(tree.root_node(), &src);
                shape += start.elapsed();
                python::render(&shaped)
            } else {
                let start = Instant::now();
                let src = python::Src::new(&text);
                let shaped = java::shape(tree.root_node(), &src);
                shape += start.elapsed();
                java::render(&shaped)
            };
            fs::write(&target, dump).expect("write dump");
        }
    }
    eprintln!(
        "spike dump: {files} files, parse {} ms, shape {} ms",
        parse.as_millis(),
        shape.as_millis()
    );
    ExitCode::SUCCESS
}

fn sources(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).expect("read folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

fn language(file: &Path) -> Option<tree_sitter::Language> {
    match file.extension()?.to_str()? {
        "py" => Some(tree_sitter_python::LANGUAGE.into()),
        "java" => Some(tree_sitter_java::LANGUAGE.into()),
        _ => None,
    }
}

fn render(root: tree_sitter::Node, text: &str) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out = String::new();
    let mut cursor = root.walk();
    let mut depth = 0usize;
    loop {
        let node = cursor.node();
        let kind = if node.is_named() {
            node.kind().to_string()
        } else {
            format!("'{}'", node.kind())
        };
        let (start, end) = (node.start_position(), node.end_position());
        out.push_str(&format!(
            "{}{} {}:{}-{}:{}\n",
            "  ".repeat(depth),
            kind,
            start.row + 1,
            utf16_column(&lines, start.row, start.column) + 1,
            end.row + 1,
            utf16_column(&lines, end.row, end.column),
        ));
        if cursor.goto_first_child() {
            depth += 1;
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return out;
            }
            depth -= 1;
        }
    }
}

/// Number of UTF-16 units before byte `column` of line `row`.
fn utf16_column(lines: &[&str], row: usize, column: usize) -> usize {
    let line = lines.get(row).copied().unwrap_or("");
    line.get(..column.min(line.len()))
        .map_or(column, |prefix| prefix.encode_utf16().count())
}

fn diff(golden: &Path, ours: &Path) -> ExitCode {
    let (mut files, mut identical, mut nodes, mut matched) = (0, 0, 0, 0);
    let mut missing: HashMap<String, usize> = HashMap::new();
    for file in sources(golden) {
        files += 1;
        let expected = fs::read_to_string(&file).expect("read golden");
        let actual =
            fs::read_to_string(ours.join(file.strip_prefix(golden).expect("under golden")))
                .unwrap_or_default();
        if expected == actual {
            identical += 1;
        }
        let mut have: HashMap<&str, usize> = HashMap::new();
        for line in actual.lines() {
            *have.entry(line.trim_start()).or_default() += 1;
        }
        for line in expected.lines().map(str::trim_start) {
            nodes += 1;
            match have.get_mut(line) {
                Some(count) if *count > 0 => {
                    *count -= 1;
                    matched += 1;
                }
                _ => {
                    *missing
                        .entry(line.split(' ').next().unwrap_or("").to_string())
                        .or_default() += 1
                }
            }
        }
    }
    println!("files identical: {identical}/{files}");
    println!(
        "golden nodes matched: {matched}/{nodes} ({:.1} %)",
        percent(matched, nodes)
    );
    let mut kinds: Vec<_> = missing.into_iter().collect();
    kinds.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    println!("missing kinds (top 25):");
    for (kind, count) in kinds.iter().take(25) {
        println!("  {count:6} {kind}");
    }
    if identical == files {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn percent(part: usize, whole: usize) -> f64 {
    if whole == 0 {
        100.0
    } else {
        part as f64 * 100.0 / whole as f64
    }
}
