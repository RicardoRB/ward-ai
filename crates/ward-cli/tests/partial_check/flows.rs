//! For each language that follows data into another file by itself, a source function in one file
//! and a sink in another that calls it. Swift and Rust follow data across files only when the taint
//! rules of another language are selected too, so they have none here.

pub struct Flow {
    pub name: &'static str,
    pub glob: &'static str,
    pub injection: &'static str,
    pub fixed: &'static [(&'static str, &'static str)],
    /// The file that returns the data.
    pub source: (&'static str, &'static str),
    /// What the source file returns, as written.
    pub data: &'static str,
    /// The edited file.
    pub sink: (&'static str, &'static str),
}

pub const FLOWS: [Flow; 6] = [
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
];
