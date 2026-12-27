//! For each language that follows data into another file, two files: the edited one, where the
//! finding is, and another that holds what the finding needs.

pub struct Flow {
    pub name: &'static str,
    pub glob: &'static str,
    pub injection: &'static str,
    pub fixed: &'static [(&'static str, &'static str)],
    /// The other file: it returns the data, or holds the sink that the edited file passes data to.
    pub source: (&'static str, &'static str),
    /// Text of the other file without which there is no flow; a constant takes its place.
    pub data: &'static str,
    /// The edited file.
    pub sink: (&'static str, &'static str),
}

pub const FLOWS: [Flow; 10] = [
    Flow {
        name: "python",
        glob: "**/*.py",
        injection: "path-injection",
        fixed: &[],
        source: ("web.py", "from flask import request\n\n\ndef wanted():\n    return request.args.get(\"file\")\n"),
        data: "request.args.get(\"file\")",
        sink: ("files.py", "from web import wanted\n\n\ndef read_file():\n    with open(wanted()) as handle:\n        return handle.read()\n"),
    },
    Flow {
        name: "java",
        glob: "**/*.java",
        injection: "command-injection",
        fixed: &[],
        source: ("src/main/java/shop/Web.java", "package shop;\n\nimport javax.servlet.http.HttpServletRequest;\n\npublic class Web {\n    public static String wanted(HttpServletRequest request) {\n        return request.getParameter(\"cmd\");\n    }\n}\n"),
        data: "request.getParameter(\"cmd\")",
        sink: ("src/main/java/shop/Shell.java", "package shop;\n\nimport javax.servlet.http.HttpServletRequest;\n\npublic class Shell {\n    public void run(HttpServletRequest request) throws Exception {\n        Runtime.getRuntime().exec(Web.wanted(request));\n    }\n}\n"),
    },
    Flow {
        name: "kotlin",
        glob: "**/*.kt",
        injection: "command-injection",
        fixed: &[],
        source: ("src/main/kotlin/shop/Web.kt", "package shop\n\nimport javax.servlet.http.HttpServletRequest\n\nobject Web {\n    fun wanted(request: HttpServletRequest): String {\n        return request.getParameter(\"cmd\")\n    }\n}\n"),
        data: "request.getParameter(\"cmd\")",
        sink: ("src/main/kotlin/shop/Shell.kt", "package shop\n\nimport javax.servlet.http.HttpServletRequest\n\nclass Shell {\n    fun run(request: HttpServletRequest) {\n        Runtime.getRuntime().exec(Web.wanted(request))\n    }\n}\n"),
    },
    Flow {
        name: "csharp",
        glob: "**/*.cs",
        injection: "command-injection",
        fixed: &[("Shop.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <TargetFramework>net8.0</TargetFramework>\n  </PropertyGroup>\n</Project>\n")],
        source: ("Web.cs", "using Microsoft.AspNetCore.Mvc;\n\nnamespace Shop;\n\npublic class Web : ControllerBase\n{\n    public string Wanted()\n    {\n        return Request.Query[\"folder\"];\n    }\n}\n"),
        data: "Request.Query[\"folder\"]",
        sink: ("Shell.cs", "using System.Diagnostics;\n\nnamespace Shop;\n\npublic class Shell\n{\n    public void Run(Web web)\n    {\n        Process.Start(\"tar\", \"-cf backup.tar \" + web.Wanted());\n    }\n}\n"),
    },
    Flow {
        name: "typescript",
        glob: "**/*.ts",
        injection: "command-injection",
        fixed: &[],
        source: ("src/web.ts", "export function wanted(req: any) {\n  return req.query.cmd;\n}\n"),
        data: "req.query.cmd",
        sink: ("src/shell.ts", "import { exec } from 'child_process';\nimport { wanted } from './web';\n\nexport function handle(req: any) {\n  exec(wanted(req));\n}\n"),
    },
    Flow {
        name: "javascript",
        glob: "**/*.js",
        injection: "command-injection",
        fixed: &[],
        source: ("src/web.js", "export function wanted(req) {\n  return req.query.cmd;\n}\n"),
        data: "req.query.cmd",
        sink: ("src/shell.js", "import { exec } from 'child_process';\nimport { wanted } from './web';\n\nexport function handle(req) {\n  exec(wanted(req));\n}\n"),
    },
    Flow {
        name: "rust",
        glob: "**/*.rs",
        injection: "command-injection",
        fixed: &[("Cargo.toml", "[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"), ("src/main.rs", "mod shell;\nmod web;\n\nfn main() {}\n")],
        source: ("src/web.rs", "pub struct Web;\n\nimpl Web {\n    pub fn wanted() -> String {\n        std::env::var(\"CMD\").unwrap()\n    }\n}\n"),
        data: "std::env::var(\"CMD\").unwrap()",
        sink: ("src/shell.rs", "use crate::web::Web;\nuse std::process::Command;\n\npub fn run() {\n    Command::new(Web::wanted()).status().unwrap();\n}\n"),
    },
    Flow {
        name: "rust",
        glob: "**/*.rs",
        injection: "command-injection",
        fixed: &[("Cargo.toml", "[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"), ("src/main.rs", "mod shell;\nmod web;\n\nfn main() {}\n")],
        source: ("src/shell.rs", "use std::process::Command;\n\npub struct Shell;\n\nimpl Shell {\n    pub fn start(line: String) {\n        let program: String = line.into();\n        Command::new(program).status().unwrap();\n    }\n}\n"),
        data: "line.into()",
        sink: ("src/web.rs", "use crate::shell::Shell;\n\npub fn run() {\n    Shell::start(std::env::var(\"CMD\").unwrap());\n}\n"),
    },
    Flow {
        name: "swift",
        glob: "**/*.swift",
        injection: "command-injection",
        fixed: &[("Package.swift", "let package = Package(name: \"Shop\", targets: [.target(name: \"Core\")])\n")],
        source: ("Sources/Core/Web.swift", "import Foundation\n\nstruct Web {\n    static func wanted(_ url: URL) -> String {\n        return url.query ?? \"\"\n    }\n}\n"),
        data: "url.query ?? \"\"",
        sink: ("Sources/Core/Shell.swift", "import Foundation\n\nfunc run(_ url: URL) {\n    system(Web.wanted(url))\n}\n"),
    },
    Flow {
        name: "swift",
        glob: "**/*.swift",
        injection: "command-injection",
        fixed: &[("Package.swift", "let package = Package(name: \"Shop\", targets: [.target(name: \"Core\")])\n")],
        source: ("Sources/Core/Shell.swift", "import Foundation\n\nstruct Shell {\n    static func start(_ line: String) {\n        let program = String(line)\n        system(program)\n    }\n}\n"),
        data: "String(line)",
        sink: ("Sources/Core/Web.swift", "import Foundation\n\nfunc open(_ url: URL) {\n    Shell.start(url.query ?? \"\")\n}\n"),
    },
];
