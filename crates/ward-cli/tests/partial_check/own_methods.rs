//! #1406: a call of a method that the project declares is that method, so no taint entry that names
//! only a method takes it for a library's, in the same file, in another and through a third one.

use crate::project::{check, project, step};

const CARGO: (&str, &str) = ("Cargo.toml", "[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
const PACKAGE: (&str, &str) = ("Package.swift", "let package = Package(name: \"Shop\", targets: [.target(name: \"Core\")])\n");
const SQL: &str = "preset = \"none\"\ninclude = [\"rust.sql-injection\"]";
const INPUT: &str = "std::env::var(\"Q\").unwrap()";
const INTERPRETER: &str = "pub struct Interpreter;\n\nimpl Interpreter {\n    pub fn query(path: String) -> usize {\n        path.len()\n    }\n}\n";
const HELPER: &str = "use crate::own::Interpreter;\n\npub fn helper(path: String) {\n    Interpreter::query(path);\n}\n";
const STORE: &str = "pub struct Store;\n\nimpl Store {\n    pub fn new() -> Store {\n        Store\n    }\n\n    pub fn query(&self, key: String) -> usize {\n        key.len()\n    }\n}\n";
const DB: &str = "pub struct Db;\n\nimpl Db {\n    pub fn new() -> Db {\n        Db\n    }\n\n    pub fn query(&self, sql: String) {\n        conn.query(sql);\n    }\n}\n";

/// A crate whose `own.rs` is `own`, whose `help.rs` is `help` and whose `serve` runs `body` after
/// `uses`.
fn crate_of(own: &str, help: &str, uses: &str, body: &str) -> [(&'static str, String); 5] {
    let web = format!("{uses}\npub fn serve() {{\n    {body}\n}}\n");
    let main = "mod own;\nmod help;\nmod web;\n\nfn main() {}\n".to_owned();
    [(CARGO.0, CARGO.1.to_owned()), ("src/main.rs", main), ("src/own.rs", own.to_owned()), ("src/help.rs", help.to_owned()), ("src/web.rs", web)]
}

fn found(select: &str, glob: &str, files: &[(&str, String)]) -> usize {
    let files: Vec<(&str, &str)> = files.iter().map(|(path, text)| (*path, text.as_str())).collect();
    check(&project(glob, select, "", &files), &[]).findings.len()
}

fn sql(own: &str, help: &str, uses: &str, body: &str) -> usize {
    found(SQL, "**/*.rs", &crate_of(own, help, uses, body))
}

#[test]
fn a_rust_call_of_a_project_method_is_not_the_library_call_of_that_name() {
    let cases = [
        (INTERPRETER, "", "use crate::own::Interpreter;", format!("Interpreter::query({INPUT});")),
        (INTERPRETER, HELPER, "use crate::help::helper;", format!("helper({INPUT});")),
        (STORE, "", "use crate::own::Store;", format!("let store = Store::new();\n    store.query({INPUT});")),
        ("pub fn query(_: String) {}\n", "", "use crate::own::query;", format!("query({INPUT});")),
        ("pub fn execute(_: String) {}\n", "", "use crate::own;", format!("own::execute({INPUT});")),
        ("", "", "fn execute(_: String) {}", format!("execute({INPUT});")),
    ];
    for (own, help, uses, body) in cases {
        assert_eq!(sql(own, help, uses, &body), 0, "{uses} {body}");
    }
}

#[test]
fn a_rust_flow_into_a_library_call_is_still_reported() {
    let wrapper = "pub struct Pool;\n\nimpl Pool {\n    pub fn new() -> Pool {\n        Pool\n    }\n}\n";
    let input = "pub fn wanted() -> String {\n    std::env::var(\"Q\").unwrap()\n}\n";
    let cases = [
        // a source in one file and the sink in another
        (input, "use crate::own::wanted;", "let sql = wanted();\n    conn.execute(&sql);".to_owned()),
        // the project's own method passes what it gets to the library
        (DB, "use crate::own::Db;", format!("let db = Db::new();\n    db.query({INPUT});")),
        // a type that does not itself declare the name, and a receiver of unknown type
        (wrapper, "use crate::own::Pool;", format!("let pool = Pool::new();\n    pool.query({INPUT});")),
        (INTERPRETER, "", format!("conn.query({INPUT});")),
    ];
    for (own, uses, body) in cases {
        assert_eq!(sql(own, "", uses, &body), 1, "{uses} {body}");
    }
}

#[test]
fn a_swift_call_of_a_project_method_is_not_the_library_call_of_that_name() {
    let store = "struct Store {\n    static func system(_ name: String) -> Int { return name.count }\n    func popen(_ name: String, _ mode: String) -> Int { return name.count }\n}\n";
    let serve = |body: &str| format!("func serve(_ url: URL) {{\n    {body}\n}}\n");
    let q = "url.query ?? \"\"";
    let cases = [
        (0, store, serve(&format!("_ = Store.system({q})"))),
        (0, store, serve(&format!("let store = Store()\n    _ = store.popen({q}, \"r\")"))),
        (0, "func system(_ name: String) {}\n", serve(&format!("system({q})"))),
        (0, "", format!("struct Page {{\n    func system(_ name: String) {{}}\n    func serve(_ url: URL) {{\n        system({q})\n    }}\n}}\n")),
        (1, store, serve(&format!("system({q})"))),
    ];
    for (findings, own, web) in cases {
        let files = [(PACKAGE.0, PACKAGE.1.to_owned()), ("Sources/Core/Own.swift", format!("import Foundation\n\n{own}")), ("Sources/Core/Web.swift", format!("import Foundation\n\n{web}"))];
        assert_eq!(found("preset = \"none\"\ninclude = [\"swift.command-injection\"]", "**/*.swift", &files), findings, "{web}\n{own}");
    }
}

#[test]
fn adding_and_removing_the_method_of_another_file_changes_the_finding_of_a_warm_run() {
    let without = "pub struct Interpreter;\n\nimpl Interpreter {\n    pub fn run() {}\n}\n";
    for (help, uses, body) in [("", "use crate::own::Interpreter;", format!("Interpreter::query({INPUT});")), (HELPER, "use crate::help::helper;", format!("helper({INPUT});"))] {
        let files = crate_of(without, help, uses, &body);
        let files: Vec<(&str, &str)> = files.iter().map(|(path, text)| (*path, text.as_str())).collect();
        let warm = project("**/*.rs", SQL, "", &files);
        assert_eq!(check(&warm, &[]).findings.len(), 1, "{body}");
        warm.write("src/own.rs", INTERPRETER);
        assert!(check(&warm, &[]).findings.is_empty(), "{body}");
        warm.write("src/own.rs", without);
        assert_eq!(check(&warm, &[]).findings.len(), 1, "{body}");
    }
}

const PROJECT_CLIENT: &str = "pub struct Client;\n\nimpl Client {\n    pub fn query(&self, key: String) -> usize {\n        key.len()\n    }\n\n    pub fn connect() -> Client {\n        Client\n    }\n}\n";

#[test]
fn a_rust_type_from_outside_the_project_is_not_the_project_type_of_its_name() {
    let run = |signature: &str, body: &str| format!("fn go({signature}) {{\n    {body}\n}}");
    let cases = [
        // the type of the library, by `use`, by a full path, under another name and by a glob
        (1, "use postgres::Client;".to_owned(), run("client: &mut Client", &format!("client.query({INPUT});"))),
        (1, String::new(), run("client: &mut postgres::Client", &format!("client.query({INPUT});"))),
        (1, String::new(), format!("fn go() {{\n    let client = postgres::Client::connect();\n    client.query({INPUT});\n}}")),
        (1, "use postgres::Client as Database;".to_owned(), run("client: &mut Database", &format!("client.query({INPUT});"))),
        (1, "use postgres::Client;".to_owned(), run("", &format!("Client::query({INPUT});"))),
        (1, String::new(), run("", &format!("postgres::Client::query({INPUT});"))),
        (1, "use postgres::*;".to_owned(), run("client: &mut Client", &format!("client.query({INPUT});"))),
        // the type of the project
        (0, "use crate::own::Client;".to_owned(), run("client: &Client", &format!("client.query({INPUT});"))),
        (0, "use crate::own::Client;\nuse postgres::*;".to_owned(), run("client: &Client", &format!("client.query({INPUT});"))),
        (0, "use crate::own::Client as Cache;".to_owned(), run("cache: &Cache", &format!("cache.query({INPUT});"))),
        (0, "use crate::own::*;".to_owned(), run("", &format!("Client::query({INPUT});"))),
        (0, String::new(), run("", &format!("crate::own::Client::query({INPUT});"))),
    ];
    for (findings, uses, body) in cases {
        // `use crate::own` links the files, so that the project's `Client` is one the file can see
        assert_eq!(sql(PROJECT_CLIENT, "", &format!("use crate::own;\n{uses}\n\n{body}"), ""), findings, "{uses} {body}");
    }
}

#[test]
fn a_swift_type_written_after_its_module_is_not_the_project_type_of_its_name() {
    let own = "struct Client {\n    static func system(_ name: String) {}\n}\nstruct Outer {\n    struct Inner {\n        static func system(_ name: String) {}\n    }\n}\n";
    let q = "url.query ?? \"\"";
    for (findings, body) in [(0, format!("Client.system({q})")), (0, format!("Outer.Inner.system({q})")), (1, format!("Library.Client.system({q})"))] {
        let files = [(PACKAGE.0, PACKAGE.1.to_owned()), ("Sources/Core/Own.swift", format!("import Foundation\n\n{own}")), ("Sources/Core/Web.swift", format!("import Foundation\n\nfunc serve(_ url: URL) {{\n    {body}\n}}\n"))];
        assert_eq!(found("preset = \"none\"\ninclude = [\"swift.command-injection\"]", "**/*.swift", &files), findings, "{body}");
    }
}

/// A Swift file that reads a resource at what `url` gives for a name of the request, next to a type
/// `Other` that declares `other`.
fn resource(url: &str, other: &str) -> [(&'static str, String); 3] {
    let web = format!("import Foundation\n\nfunc load(_ request: URL) {{\n    let name = request.query ?? \"\"\n    let url = {url}\n    _ = try? Data(contentsOf: url)\n    Other.touch()\n}}\n");
    let other = format!("import Foundation\n\nstruct Other {{\n    static func touch() {{}}\n    {other}\n}}\n");
    [(PACKAGE.0, PACKAGE.1.to_owned()), ("Sources/Core/Web.swift", web), ("Sources/Core/Other.swift", other)]
}

const FETCH: &str = "preset = \"none\"\ninclude = [\"swift.server-side-request-forgery\"]";
const URL_METHOD: &str = "func url(forResource name: String, withExtension kind: String) -> URL? { return nil }";

#[test]
fn a_swift_value_of_unknown_type_is_not_taken_for_a_value_of_a_project_type() {
    let at = |receiver: &str| format!("{receiver}.url(forResource: name, withExtension: \"json\")!");
    let static_method = format!("static {URL_METHOD}");
    let urls = ["Library.module", "Library.shared.client", "Bundle.make()", "bundle"];
    for url in urls.map(at) {
        for other in [URL_METHOD, static_method.as_str()] {
            assert_eq!(found(FETCH, "**/*.swift", &resource(&url, other)), 1, "{url} {other}");
        }
    }
}

#[test]
fn a_rust_value_of_unknown_type_is_not_taken_for_a_value_of_a_project_type() {
    let join = "pub struct Other;\n\nimpl Other {\n    pub fn join(&self, part: String) -> String {\n        part\n    }\n}\n";
    let select = "preset = \"none\"\ninclude = [\"rust.command-injection\"]";
    for (uses, program) in [("", "std::env::temp_dir().join(name)"), ("", "std::env::current_dir().unwrap().join(name)"), ("use std::env::temp_dir;", "temp_dir().join(name)"), ("", "base().join(name)")] {
        let body = format!("let name = std::env::var(\"N\").unwrap();\n    let program = {program};\n    std::process::Command::new(program).status().unwrap();");
        let files = crate_of(join, "", &format!("use crate::own::Other;\n{uses}"), &body);
        assert_eq!(found(select, "**/*.rs", &files), 1, "{program}");
    }
}

#[test]
fn a_type_of_a_property_that_another_file_declares_changes_the_finding_of_a_warm_run() {
    let mut files = resource("client.url(forResource: name, withExtension: \"json\")!", URL_METHOD);
    files[1].1.push_str("\nlet client: Library = makeClient()\n");
    let files: Vec<(&str, &str)> = files.iter().map(|(path, text)| (*path, text.as_str())).collect();
    let warm = project("**/*.swift", FETCH, "", &files);
    assert_eq!(check(&warm, &[]).findings.len(), 1);
    let other = format!("import Foundation\n\nstruct Other {{\n    static func touch() {{}}\n    {URL_METHOD}\n}}\n\nstruct Library {{\n    static func touch() {{}}\n}}\n");
    warm.write("Sources/Core/Other.swift", &other);
    assert!(check(&warm, &[]).findings.is_empty());
}

#[test]
fn an_edit_of_the_declared_type_of_a_property_is_seen_by_the_check_after_it() {
    let web = "import Foundation\n\nfunc serve(_ request: URL) {\n    load(request.query ?? \"\")\n}\n";
    let steps = |declared: &str| format!("import Foundation\n\nlet client: {declared} = makeClient()\n\nfunc load(_ name: String) {{\n    let url = client.url(forResource: name, withExtension: \"json\")!\n    _ = try? Data(contentsOf: url)\n}}\n");
    let store = format!("import Foundation\n\nstruct Store {{\n    {URL_METHOD}\n}}\n");
    let library = steps("Library");
    let warm = project("**/*.swift", FETCH, "", &[PACKAGE, ("Sources/Core/Web.swift", web), ("Sources/Core/Steps.swift", &library), ("Sources/Core/Store.swift", &store)]);
    assert_eq!(check(&warm, &[]).findings.len(), 1);
    for (declared, findings) in [("Store", 0), ("Library", 1), ("Store", 0)] {
        warm.write("Sources/Core/Steps.swift", &steps(declared));
        let (partial, full) = step(&warm, &[], &["Sources/Core/Steps.swift", "Sources/Core/Web.swift"], declared);
        assert_eq!((partial.findings.len(), full.findings.len()), (findings, findings), "{declared}");
    }
}

#[test]
fn a_kotlin_parameter_named_self_takes_the_argument_that_a_call_passes_it() {
    // the parameter of the default lambda is a third parameter access of a method of two parameters
    let web = |argument: &str| {
        format!("import java.sql.Statement\nimport javax.servlet.http.HttpServletRequest\n\nclass Search(private val db: Statement) {{\n    fun handle(request: HttpServletRequest) {{\n        lookup({argument})\n    }}\n\n    fun lookup(self: String, query: String, shape: (String) -> String = {{ x -> x }}) {{\n        db.executeQuery(query)\n    }}\n}}\n")
    };
    let select = "preset = \"none\"\ninclude = [\"kotlin.sql-injection\"]";
    let files = [("Search.kt", web("request.getParameter(\"id\"), \"select 1\""))];
    assert_eq!(found(select, "**/*.kt", &files), 0);
    let plain = web("request.getParameter(\"id\"), \"select 1\"").replace(", shape: (String) -> String = { x -> x }", "").replace("executeQuery(query)", "executeQuery(self)");
    assert_eq!(found(select, "**/*.kt", &[("Search.kt", plain)]), 1);
}

#[test]
fn a_rust_method_that_takes_self_passes_each_argument_to_its_own_parameter() {
    let db = "pub struct Db;\n\nimpl Db {\n    pub fn new() -> Db {\n        Db\n    }\n\n    pub fn query(&mut self, label: String, sql: String) {\n        conn.query(sql);\n    }\n}\n";
    for (findings, arguments) in [(1, format!("\"q\".to_owned(), {INPUT}")), (0, format!("{INPUT}, \"select 1\".to_owned()"))] {
        let body = format!("let mut db = Db::new();\n    db.query({arguments});");
        assert_eq!(sql(db, "", "use crate::own::Db;", &body), findings, "{arguments}");
    }
}
