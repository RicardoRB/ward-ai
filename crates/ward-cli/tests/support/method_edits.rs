//! #1406: for each language that follows data into another file, a file that calls a method of
//! a second file, and what that file holds through a sequence of edits: the shared project pass must
//! give a warm run, and a check after an edit, what a cold run gives.

pub struct MethodEdits {
    pub name: &'static str,
    pub glob: &'static str,
    pub rule: &'static str,
    pub fixed: &'static [(&'static str, &'static str)],
    /// The file that passes a source to `outer` and its result to a sink; in Kotlin `outer` reads
    /// the source itself.
    pub caller: (&'static str, &'static str),
    /// The file of `outer`, which calls `inner`, and `inner`.
    pub steps: &'static str,
    pub base: &'static str,
    /// What the steps file holds after each edit, in order.
    pub edits: [(&'static str, &'static str); 7],
}

/// The edit that leaves no flow: `inner` gives a constant.
pub const CLEAN: &str = "changed";

pub const METHOD_EDITS: [MethodEdits; 6] = [
    MethodEdits {
        name: "python",
        glob: "**/*.py",
        rule: "python.path-injection",
        fixed: &[],
        caller: ("web.py", "from flask import request\n\nfrom steps import outer\n\n\ndef read():\n    with open(outer(request.args.get(\"file\"))) as handle:\n        return handle.read()\n"),
        steps: "steps.py",
        base: "def outer(value):\n    return inner(value)\n\n\ndef inner(value):\n    return value\n",
        edits: [
            ("added", "def outer(value):\n    return inner(value)\n\n\ndef inner(value):\n    return value\n\n\ndef spare(value):\n    return value\n"),
            ("changed", "def outer(value):\n    return inner(value)\n\n\ndef inner(value):\n    return \"fixed\"\n"),
            ("restored", "def outer(value):\n    return inner(value)\n\n\ndef inner(value):\n    return value\n"),
            ("cycle closed", "def outer(value):\n    return inner(value)\n\n\ndef inner(value):\n    if value == \"again\":\n        return outer(value)\n    return value\n"),
            ("cycle opened", "def outer(value):\n    return inner(value)\n\n\ndef inner(value):\n    return value\n"),
            ("renamed", "def outer(value):\n    return moved(value)\n\n\ndef moved(value):\n    return value\n"),
            ("removed", "def outer(value):\n    return inner(value)\n"),
        ],
    },
    MethodEdits {
        name: "java",
        glob: "**/*.java",
        rule: "java.command-injection",
        fixed: &[],
        caller: ("src/main/java/shop/Web.java", "package shop;\n\nimport javax.servlet.http.HttpServletRequest;\n\npublic class Web {\n    public void handle(HttpServletRequest request) throws Exception {\n        Runtime.getRuntime().exec(Steps.outer(request.getParameter(\"cmd\")));\n    }\n}\n"),
        steps: "src/main/java/shop/Steps.java",
        base: "package shop;\n\npublic class Steps {\n    public static String outer(String value) {\n        return Steps.inner(value);\n    }\n\n    public static String inner(String value) {\n        return value;\n    }\n}\n",
        edits: [
            ("added", "package shop;\n\npublic class Steps {\n    public static String outer(String value) {\n        return Steps.inner(value);\n    }\n\n    public static String inner(String value) {\n        return value;\n    }\n\n    public static String spare(String value) {\n        return value;\n    }\n}\n"),
            ("changed", "package shop;\n\npublic class Steps {\n    public static String outer(String value) {\n        return Steps.inner(value);\n    }\n\n    public static String inner(String value) {\n        return \"ls\";\n    }\n}\n"),
            ("restored", "package shop;\n\npublic class Steps {\n    public static String outer(String value) {\n        return Steps.inner(value);\n    }\n\n    public static String inner(String value) {\n        return value;\n    }\n}\n"),
            ("cycle closed", "package shop;\n\npublic class Steps {\n    public static String outer(String value) {\n        return Steps.inner(value);\n    }\n\n    public static String inner(String value) {\n        if (value.isEmpty()) {\n            return outer(value);\n        }\n        return value;\n    }\n}\n"),
            ("cycle opened", "package shop;\n\npublic class Steps {\n    public static String outer(String value) {\n        return Steps.inner(value);\n    }\n\n    public static String inner(String value) {\n        return value;\n    }\n}\n"),
            ("renamed", "package shop;\n\npublic class Steps {\n    public static String outer(String value) {\n        return Steps.moved(value);\n    }\n\n    public static String moved(String value) {\n        return value;\n    }\n}\n"),
            ("removed", "package shop;\n\npublic class Steps {\n    public static String outer(String value) {\n        return Steps.inner(value);\n    }\n}\n"),
        ],
    },
    MethodEdits {
        name: "kotlin",
        glob: "**/*.kt",
        rule: "kotlin.command-injection",
        fixed: &[],
        caller: ("src/main/kotlin/shop/Web.kt", "package shop\n\nimport javax.servlet.http.HttpServletRequest\n\nclass Web {\n    fun handle(request: HttpServletRequest) {\n        Runtime.getRuntime().exec(Steps.outer(request))\n    }\n}\n"),
        steps: "src/main/kotlin/shop/Steps.kt",
        base: "package shop\n\nimport javax.servlet.http.HttpServletRequest\n\nobject Steps {\n    fun outer(request: HttpServletRequest): String {\n        return request.getParameter(\"cmd\")\n    }\n}\n",
        edits: [
            ("added", "package shop\n\nimport javax.servlet.http.HttpServletRequest\n\nobject Steps {\n    fun outer(request: HttpServletRequest): String {\n        return request.getParameter(\"cmd\")\n    }\n\n    fun spare(request: HttpServletRequest): String {\n        return request.getParameter(\"cmd\")\n    }\n}\n"),
            ("changed", "package shop\n\nimport javax.servlet.http.HttpServletRequest\n\nobject Steps {\n    fun outer(request: HttpServletRequest): String {\n        return \"ls\"\n    }\n}\n"),
            ("restored", "package shop\n\nimport javax.servlet.http.HttpServletRequest\n\nobject Steps {\n    fun outer(request: HttpServletRequest): String {\n        return request.getParameter(\"cmd\")\n    }\n}\n"),
            ("cycle closed", "package shop\n\nimport javax.servlet.http.HttpServletRequest\n\nobject Steps {\n    fun outer(request: HttpServletRequest): String {\n        if (request.method == \"GET\") {\n            return Steps.inner(request)\n        }\n        return request.getParameter(\"cmd\")\n    }\n\n    fun inner(request: HttpServletRequest): String {\n        return Steps.outer(request)\n    }\n}\n"),
            ("cycle opened", "package shop\n\nimport javax.servlet.http.HttpServletRequest\n\nobject Steps {\n    fun outer(request: HttpServletRequest): String {\n        return request.getParameter(\"cmd\")\n    }\n}\n"),
            ("renamed", "package shop\n\nimport javax.servlet.http.HttpServletRequest\n\nobject Steps {\n    fun moved(request: HttpServletRequest): String {\n        return request.getParameter(\"cmd\")\n    }\n}\n"),
            ("removed", "package shop\n\nimport javax.servlet.http.HttpServletRequest\n\nobject Steps {\n    fun spare(request: HttpServletRequest): String {\n        return request.getParameter(\"cmd\")\n    }\n}\n"),
        ],
    },
    MethodEdits {
        name: "csharp",
        glob: "**/*.cs",
        rule: "csharp.command-injection",
        fixed: &[("Shop.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <TargetFramework>net8.0</TargetFramework>\n  </PropertyGroup>\n</Project>\n")],
        caller: ("Web.cs", "using System.Diagnostics;\nusing Microsoft.AspNetCore.Mvc;\n\nnamespace Shop;\n\npublic class Web : ControllerBase\n{\n    public void Run()\n    {\n        Process.Start(\"tar\", \"-cf backup.tar \" + Steps.Outer(Request.Query[\"folder\"]));\n    }\n}\n"),
        steps: "Steps.cs",
        base: "namespace Shop;\n\npublic static class Steps\n{\n    public static string Outer(string value)\n    {\n        return Steps.Inner(value);\n    }\n\n    public static string Inner(string value)\n    {\n        return value;\n    }\n}\n",
        edits: [
            ("added", "namespace Shop;\n\npublic static class Steps\n{\n    public static string Outer(string value)\n    {\n        return Steps.Inner(value);\n    }\n\n    public static string Inner(string value)\n    {\n        return value;\n    }\n\n    public static string Spare(string value)\n    {\n        return value;\n    }\n}\n"),
            ("changed", "namespace Shop;\n\npublic static class Steps\n{\n    public static string Outer(string value)\n    {\n        return Steps.Inner(value);\n    }\n\n    public static string Inner(string value)\n    {\n        return \"all\";\n    }\n}\n"),
            ("restored", "namespace Shop;\n\npublic static class Steps\n{\n    public static string Outer(string value)\n    {\n        return Steps.Inner(value);\n    }\n\n    public static string Inner(string value)\n    {\n        return value;\n    }\n}\n"),
            ("cycle closed", "namespace Shop;\n\npublic static class Steps\n{\n    public static string Outer(string value)\n    {\n        return Steps.Inner(value);\n    }\n\n    public static string Inner(string value)\n    {\n        if (value == \"\")\n        {\n            return Outer(value);\n        }\n        return value;\n    }\n}\n"),
            ("cycle opened", "namespace Shop;\n\npublic static class Steps\n{\n    public static string Outer(string value)\n    {\n        return Steps.Inner(value);\n    }\n\n    public static string Inner(string value)\n    {\n        return value;\n    }\n}\n"),
            ("renamed", "namespace Shop;\n\npublic static class Steps\n{\n    public static string Outer(string value)\n    {\n        return Steps.Moved(value);\n    }\n\n    public static string Moved(string value)\n    {\n        return value;\n    }\n}\n"),
            ("removed", "namespace Shop;\n\npublic static class Steps\n{\n    public static string Outer(string value)\n    {\n        return Steps.Inner(value);\n    }\n}\n"),
        ],
    },
    MethodEdits {
        name: "typescript",
        glob: "**/*.ts",
        rule: "typescript.command-injection",
        fixed: &[],
        caller: ("src/web.ts", "import { exec } from 'child_process';\nimport { outer } from './steps';\n\nexport function handle(req: any) {\n  exec(outer(req.query.cmd));\n}\n"),
        steps: "src/steps.ts",
        base: "export function outer(value: string): string {\n  return inner(value);\n}\n\nexport function inner(value: string): string {\n  return value;\n}\n",
        edits: [
            ("added", "export function outer(value: string): string {\n  return inner(value);\n}\n\nexport function inner(value: string): string {\n  return value;\n}\n\nexport function spare(value: string): string {\n  return value;\n}\n"),
            ("changed", "export function outer(value: string): string {\n  return 'ls';\n}\n\nexport function inner(value: string): string {\n  return value;\n}\n"),
            ("restored", "export function outer(value: string): string {\n  return inner(value);\n}\n\nexport function inner(value: string): string {\n  return value;\n}\n"),
            ("cycle closed", "export function outer(value: string): string {\n  return inner(value);\n}\n\nexport function inner(value: string): string {\n  if (value === 'again') {\n    return outer(value);\n  }\n  return value;\n}\n"),
            ("cycle opened", "export function outer(value: string): string {\n  return inner(value);\n}\n\nexport function inner(value: string): string {\n  return value;\n}\n"),
            ("renamed", "export function outer(value: string): string {\n  return moved(value);\n}\n\nexport function moved(value: string): string {\n  return value;\n}\n"),
            ("removed", "export function outer(value: string): string {\n  return inner(value);\n}\n"),
        ],
    },
    MethodEdits {
        name: "javascript",
        glob: "**/*.js",
        rule: "javascript.command-injection",
        fixed: &[],
        caller: ("src/web.js", "import { exec } from 'child_process';\nimport { outer } from './steps';\n\nexport function handle(req) {\n  exec(outer(req.query.cmd));\n}\n"),
        steps: "src/steps.js",
        base: "export function outer(value) {\n  return inner(value);\n}\n\nexport function inner(value) {\n  return value;\n}\n",
        edits: [
            ("added", "export function outer(value) {\n  return inner(value);\n}\n\nexport function inner(value) {\n  return value;\n}\n\nexport function spare(value) {\n  return value;\n}\n"),
            ("changed", "export function outer(value) {\n  return 'ls';\n}\n\nexport function inner(value) {\n  return value;\n}\n"),
            ("restored", "export function outer(value) {\n  return inner(value);\n}\n\nexport function inner(value) {\n  return value;\n}\n"),
            ("cycle closed", "export function outer(value) {\n  return inner(value);\n}\n\nexport function inner(value) {\n  if (value === 'again') {\n    return outer(value);\n  }\n  return value;\n}\n"),
            ("cycle opened", "export function outer(value) {\n  return inner(value);\n}\n\nexport function inner(value) {\n  return value;\n}\n"),
            ("renamed", "export function outer(value) {\n  return moved(value);\n}\n\nexport function moved(value) {\n  return value;\n}\n"),
            ("removed", "export function outer(value) {\n  return inner(value);\n}\n"),
        ],
    },
];
