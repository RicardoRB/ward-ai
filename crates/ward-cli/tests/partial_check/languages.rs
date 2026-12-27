//! One small project for each language: a file with a sink, a file that calls into it, a file that holds a block of the sink file a second time, and the files
//! an edit sequence adds.

/// A project of one language.
pub struct Language {
    pub name: &'static str,
    pub glob: &'static str,
    /// The injection rule that reports what the caller sends into the sink file.
    pub injection: &'static str,
    /// Files the sink, caller and other file need, such as a manifest.
    pub fixed: &'static [(&'static str, &'static str)],
    /// The file that is edited, with findings of several kinds.
    pub sink: (&'static str, &'static str),
    pub caller: (&'static str, &'static str),
    pub other: (&'static str, &'static str),
    pub comment: &'static str,
    /// Text of the sink file and what a body edit puts there.
    pub body: (&'static str, &'static str),
    /// Text of the sink file and what a change of a signature puts there.
    pub signature: (&'static str, &'static str),
    /// A file whose declaration a name of the sink file did not find before.
    pub added: (&'static str, &'static str),
    /// A file that takes a name over from what it meant before.
    pub shadow: (&'static str, &'static str),
}

pub const PYTHON: Language = Language {
    name: "python",
    glob: "**/*.py",
    injection: "path-injection",
    fixed: &[],
    sink: ("files.py", "import sys\nfrom helpers import clean\n\n\ndef read_file(path):\n    unused = 3\n    with open(path) as handle:\n        return handle.read()\n\n\ndef _forgotten():\n    return 1\n\n\ndef total(values):\n    result = 0\n    for value in values:\n        if value > 10:\n            result = result + value * 3\n        elif value < -10:\n            result = result - value * 5\n        else:\n            result = result + 1\n    print(result, len(values), sum(values), max(values), min(values))\n    return result + len(values) + sum(values) + max(values)\n"),
    caller: ("web.py", "from flask import request\n\nfrom files import read_file\n\n\ndef read():\n    return read_file(request.args.get(\"file\"))\n"),
    other: ("other.py", "def total(values):\n    result = 0\n    for value in values:\n        if value > 10:\n            result = result + value * 3\n        elif value < -10:\n            result = result - value * 5\n        else:\n            result = result + 1\n    print(result, len(values), sum(values), max(values), min(values))\n    return result + len(values) + sum(values) + max(values)\n"),
    comment: "# a note\n",
    body: ("unused = 3", "unused = 4\n    other = 5"),
    signature: ("def read_file(path):", "def read_file(path, mode=\"r\"):"),
    added: ("helpers.py", "def clean(value):\n    return value\n"),
    shadow: ("helpers/__init__.py", "import os\n\n\ndef clean(value):\n    return os.path.basename(value)\n"),
};

pub const JAVA: Language = Language {
    name: "java",
    glob: "**/*.java",
    injection: "command-injection",
    fixed: &[],
    sink: ("src/main/java/shop/Shell.java", "package shop;\n\nimport java.util.List;\n\npublic class Shell {\n    public static void run(String command) throws Exception {\n        int unused = 3;\n        String line = Names.of(command);\n        Runtime.getRuntime().exec(line);\n    }\n\n    private void forgotten() {\n    }\n\n    public static int total(int[] values) {\n        int result = 0;\n        for (int value : values) {\n            if (value > 10) {\n                result = result + value * 3;\n            } else if (value < -10) {\n                result = result - value * 5;\n            } else {\n                result = result + 1;\n            }\n        }\n        System.out.println(result + values.length + values[0] + values[1] + values[2]);\n        return result + values.length + values[0] + values[1] + values[2];\n    }\n}\n"),
    caller: ("src/main/java/shop/Web.java", "package shop;\n\nimport javax.servlet.http.HttpServletRequest;\n\npublic class Web {\n    public void handle(HttpServletRequest request) throws Exception {\n        Shell.run(request.getParameter(\"cmd\"));\n    }\n}\n"),
    other: ("src/main/java/shop/Other.java", "package shop;\n\npublic class Other {\n    public static int total(int[] values) {\n        int result = 0;\n        for (int value : values) {\n            if (value > 10) {\n                result = result + value * 3;\n            } else if (value < -10) {\n                result = result - value * 5;\n            } else {\n                result = result + 1;\n            }\n        }\n        System.out.println(result + values.length + values[0] + values[1] + values[2]);\n        return result + values.length + values[0] + values[1] + values[2];\n    }\n}\n"),
    comment: "// a note\n",
    body: ("int unused = 3;", "int unused = 4;\n        int other = 5;"),
    signature: ("public static void run(String command)", "public static void run(final String command)"),
    added: ("src/main/java/shop/Names.java", "package shop;\n\npublic class Names {\n    public static String of(String name) {\n        return name;\n    }\n}\n"),
    shadow: ("src/main/java/shop/Runtime.java", "package shop;\n\npublic class Runtime {\n    public static Runtime getRuntime() {\n        return new Runtime();\n    }\n\n    public void exec(String line) {\n    }\n}\n"),
};

pub const KOTLIN: Language = Language {
    name: "kotlin",
    glob: "**/*.kt",
    injection: "command-injection",
    fixed: &[],
    sink: ("src/main/kotlin/shop/Shell.kt", "package shop\n\nimport java.util.UUID\n\nobject Shell {\n    fun run(command: String) {\n        val unused = 3\n        val line = Names.of(command)\n        Runtime.getRuntime().exec(line)\n    }\n\n    private fun forgotten() {\n    }\n\n    fun total(values: IntArray): Int {\n        var result = 0\n        for (value in values) {\n            if (value > 10) {\n                result = result + value * 3\n            } else if (value < -10) {\n                result = result - value * 5\n            } else {\n                result = result + 1\n            }\n        }\n        println(result + values.size + values[0] + values[1] + values[2])\n        return result + values.size + values[0] + values[1] + values[2]\n    }\n}\n"),
    caller: ("src/main/kotlin/shop/Web.kt", "package shop\n\nimport javax.servlet.http.HttpServletRequest\n\nclass Web {\n    fun handle(request: HttpServletRequest) {\n        Shell.run(request.getParameter(\"cmd\"))\n    }\n}\n"),
    other: ("src/main/kotlin/shop/Other.kt", "package shop\n\nobject Other {\n    fun total(values: IntArray): Int {\n        var result = 0\n        for (value in values) {\n            if (value > 10) {\n                result = result + value * 3\n            } else if (value < -10) {\n                result = result - value * 5\n            } else {\n                result = result + 1\n            }\n        }\n        println(result + values.size + values[0] + values[1] + values[2])\n        return result + values.size + values[0] + values[1] + values[2]\n    }\n}\n"),
    comment: "// a note\n",
    body: ("val unused = 3", "val unused = 4\n        val other = 5"),
    signature: ("fun run(command: String) {", "fun run(command: String, quiet: Boolean = false) {"),
    added: ("src/main/kotlin/shop/Names.kt", "package shop\n\nobject Names {\n    fun of(name: String): String = name\n}\n"),
    shadow: ("src/main/kotlin/shop/Runtime.kt", "package shop\n\nobject Runtime {\n    fun getRuntime(): Runtime = this\n\n    fun exec(line: String) {\n    }\n}\n"),
};

pub const CSHARP: Language = Language {
    name: "csharp",
    glob: "**/*.cs",
    injection: "command-injection",
    fixed: &[("Shop.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <TargetFramework>net8.0</TargetFramework>\n  </PropertyGroup>\n</Project>\n")],
    sink: ("Shell.cs", "using System.Diagnostics;\nusing System.Linq;\n\nnamespace Shop;\n\npublic static class Shell\n{\n    public static void Run(string folder)\n    {\n        var unused = 3;\n        var line = Names.Of(folder);\n        Process.Start(\"tar\", \"-cf backup.tar \" + line);\n    }\n\n    private static void Forgotten()\n    {\n    }\n\n    public static int Total(int[] values)\n    {\n        var result = 0;\n        foreach (var value in values)\n        {\n            if (value > 10)\n            {\n                result = result + value * 3;\n            }\n            else if (value < -10)\n            {\n                result = result - value * 5;\n            }\n            else\n            {\n                result = result + 1;\n            }\n        }\n        System.Console.WriteLine(result + values.Length + values[0] + values[1] + values[2]);\n        return result + values.Length + values[0] + values[1] + values[2];\n    }\n}\n"),
    caller: ("ToolController.cs", "using Microsoft.AspNetCore.Mvc;\n\nnamespace Shop;\n\npublic class ToolController : ControllerBase\n{\n    public void Archive()\n    {\n        var folder = Request.Query[\"folder\"];\n        Shell.Run(folder);\n    }\n}\n"),
    other: ("Other.cs", "namespace Shop;\n\npublic static class Other\n{\n    public static int Total(int[] values)\n    {\n        var result = 0;\n        foreach (var value in values)\n        {\n            if (value > 10)\n            {\n                result = result + value * 3;\n            }\n            else if (value < -10)\n            {\n                result = result - value * 5;\n            }\n            else\n            {\n                result = result + 1;\n            }\n        }\n        System.Console.WriteLine(result + values.Length + values[0] + values[1] + values[2]);\n        return result + values.Length + values[0] + values[1] + values[2];\n    }\n}\n"),
    comment: "// a note\n",
    body: ("var unused = 3;", "var unused = 4;\n        var other = 5;"),
    signature: ("public static void Run(string folder)", "public static void Run(string folder, bool quiet = false)"),
    added: ("Names.cs", "namespace Shop;\n\npublic static class Names\n{\n    public static string Of(string name) => name;\n}\n"),
    shadow: ("Process.cs", "namespace Shop;\n\npublic static class Process\n{\n    public static void Start(string tool, string line)\n    {\n    }\n}\n"),
};

pub const TYPESCRIPT: Language = Language {
    name: "typescript",
    glob: "**/*.ts",
    injection: "command-injection",
    fixed: &[],
    sink: ("src/shell.ts", "import { exec } from 'child_process';\nimport { of } from './names';\n\nexport function run(command: string) {\n  const unused = 3;\n  const line = of(command);\n  exec(line);\n}\n\nfunction forgotten() {}\n\nexport function total(values: number[]) {\n  let result = 0;\n  for (const value of values) {\n    if (value > 10) {\n      result = result + value * 3;\n    } else if (value < -10) {\n      result = result - value * 5;\n    } else {\n      result = result + 1;\n    }\n  }\n  console.log(result + values.length + values[0] + values[1] + values[2]);\n  return result + values.length + values[0] + values[1] + values[2];\n}\n"),
    caller: ("src/web.ts", "import { run } from './shell';\n\nexport function handle(req) {\n  run(req.query.cmd);\n}\n"),
    other: ("src/other.ts", "export function total(values: number[]) {\n  let result = 0;\n  for (const value of values) {\n    if (value > 10) {\n      result = result + value * 3;\n    } else if (value < -10) {\n      result = result - value * 5;\n    } else {\n      result = result + 1;\n    }\n  }\n  console.log(result + values.length + values[0] + values[1] + values[2]);\n  return result + values.length + values[0] + values[1] + values[2];\n}\n"),
    comment: "// a note\n",
    body: ("const unused = 3;", "const unused = 4;\n  const other = 5;"),
    signature: ("run(command: string)", "run(command: string, quiet = false)"),
    added: ("src/names/index.ts", "export function of(name: string): string {\n  return name;\n}\n"),
    shadow: ("src/names.ts", "export function of(name: string): string {\n  return 'ls';\n}\n"),
};

pub const JAVASCRIPT: Language = Language {
    name: "javascript",
    glob: "**/*.js",
    injection: "command-injection",
    fixed: &[],
    sink: ("src/shell.js", "import { exec } from 'child_process';\nimport { of } from './names';\n\nexport function run(command) {\n  const unused = 3;\n  const line = of(command);\n  exec(line);\n}\n\nfunction forgotten() {}\n\nexport function total(values) {\n  let result = 0;\n  for (const value of values) {\n    if (value > 10) {\n      result = result + value * 3;\n    } else if (value < -10) {\n      result = result - value * 5;\n    } else {\n      result = result + 1;\n    }\n  }\n  console.log(result + values.length + values[0] + values[1] + values[2]);\n  return result + values.length + values[0] + values[1] + values[2];\n}\n"),
    caller: ("src/web.js", "import { run } from './shell';\n\nexport function handle(req) {\n  run(req.query.cmd);\n}\n"),
    other: ("src/other.js", "export function total(values) {\n  let result = 0;\n  for (const value of values) {\n    if (value > 10) {\n      result = result + value * 3;\n    } else if (value < -10) {\n      result = result - value * 5;\n    } else {\n      result = result + 1;\n    }\n  }\n  console.log(result + values.length + values[0] + values[1] + values[2]);\n  return result + values.length + values[0] + values[1] + values[2];\n}\n"),
    comment: "// a note\n",
    body: ("const unused = 3;", "const unused = 4;\n  const other = 5;"),
    signature: ("run(command)", "run(command, quiet = false)"),
    added: ("src/names/index.js", "export function of(name) {\n  return name;\n}\n"),
    shadow: ("src/names.js", "export function of(name) {\n  return 'ls';\n}\n"),
};

pub const SWIFT: Language = Language {
    name: "swift",
    glob: "**/*.swift",
    injection: "command-injection",
    fixed: &[],
    sink: ("Sources/Core/Shell.swift", "import Foundation\n\npublic func runCommand(_ command: String) {\n    let unused = 3\n    let line = clean(command)\n    system(line)\n}\n\nprivate func forgotten() {\n}\n\npublic func total(_ values: [Int]) -> Int {\n    var result = 0\n    for value in values {\n        if value > 10 {\n            result = result + value * 3\n        } else if value < -10 {\n            result = result - value * 5\n        } else {\n            result = result + 1\n        }\n    }\n    print(result + values.count + values[0] + values[1] + values[2])\n    return result + values.count + values[0] + values[1] + values[2]\n}\n"),
    caller: ("Sources/App/App.swift", "import Foundation\nimport Core\n\nfunc open(_ url: URL) {\n    runCommand(url.query ?? \"\")\n}\n"),
    other: ("Sources/Core/Other.swift", "public func otherTotal(_ values: [Int]) -> Int {\n    var result = 0\n    for value in values {\n        if value > 10 {\n            result = result + value * 3\n        } else if value < -10 {\n            result = result - value * 5\n        } else {\n            result = result + 1\n        }\n    }\n    print(result + values.count + values[0] + values[1] + values[2])\n    return result + values.count + values[0] + values[1] + values[2]\n}\n"),
    comment: "// a note\n",
    body: ("let unused = 3", "let unused = 4\n    let other = 5"),
    signature: ("runCommand(_ command: String)", "runCommand(_ command: String, quiet: Bool = false)"),
    added: ("Sources/Core/Clean.swift", "func clean(_ text: String) -> String {\n    return text\n}\n"),
    shadow: ("Sources/Core/System.swift", "func system(_ line: String) {\n}\n"),
};

pub const RUST: Language = Language {
    name: "rust",
    glob: "**/*.rs",
    injection: "command-injection",
    fixed: &[("Cargo.toml", "[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2021\"\n")],
    sink: ("src/shell.rs", "use std::process::Command;\nuse std::rc::Rc;\n\npub fn run(text: String) {\n    let unused = 3;\n    let line = crate::names::of(text);\n    Command::new(line).status().unwrap();\n}\n\nfn forgotten() {}\n\npub fn total(values: &[i32]) -> i32 {\n    let mut result = 0;\n    for value in values {\n        if *value > 10 {\n            result += value * 3;\n        } else if *value < -10 {\n            result -= value * 5;\n        } else {\n            result += 1;\n        }\n    }\n    println!(\"{}\", result + values[0] + values[1] + values[2] + values[3]);\n    result + values[0] + values[1] + values[2] + values[3]\n}\n"),
    caller: ("src/main.rs", "mod names;\nmod other;\nmod shell;\n\nfn main() {\n    shell::run(std::env::args().nth(1).unwrap());\n}\n"),
    other: ("src/other.rs", "pub fn total(values: &[i32]) -> i32 {\n    let mut result = 0;\n    for value in values {\n        if *value > 10 {\n            result += value * 3;\n        } else if *value < -10 {\n            result -= value * 5;\n        } else {\n            result += 1;\n        }\n    }\n    println!(\"{}\", result + values[0] + values[1] + values[2] + values[3]);\n    result + values[0] + values[1] + values[2] + values[3]\n}\n"),
    comment: "// a note\n",
    body: ("let unused = 3;", "let unused = 4;\n    let spare = 5;"),
    signature: ("pub fn run(text: String)", "pub(crate) fn run(text: String)"),
    added: ("src/names.rs", "pub fn of(name: String) -> String {\n    name\n}\n"),
    shadow: ("src/names/mod.rs", "pub fn of(_name: String) -> String {\n    String::from(\"ls\")\n}\n"),
};
