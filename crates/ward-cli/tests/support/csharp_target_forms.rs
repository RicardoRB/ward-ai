//! #1411: the C# rules that propose a newer form after an edit of a project file: the targets and
//! the language version are part of the cache key.
use crate::configuration;
use crate::edited_project::{Edit, Project};

const SOURCE: &str = "using System.Text;\n\nnamespace Shop\n{\n    public class Bytes\n    {\n        public byte[] Get() => Encoding.UTF8.GetBytes(\"hello\");\n#if NET8_0_OR_GREATER\n        public byte[] Other() => Encoding.UTF8.GetBytes(\"there\");\n#endif\n    }\n}\n";
const NEW: &str = "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <TargetFramework>net8.0</TargetFramework>\n  </PropertyGroup>\n</Project>\n";
const BOTH: &str = "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <TargetFrameworks>net8.0;netstandard2.0</TargetFrameworks>\n    <LangVersion>12</LangVersion>\n  </PropertyGroup>\n</Project>\n";
const PINNED: &str = "<Project>\n  <PropertyGroup>\n    <LangVersion>9</LangVersion>\n  </PropertyGroup>\n</Project>\n";
const EMPTY: &str = "<Project>\n</Project>\n";
const RULES: &str = "csharp.utf8-string-literal\", \"csharp.file-scoped-namespace";

/// An edit of the project file, or of a props file above it, gives what a cold run gives.
#[test]
fn csharp_newer_forms_follow_the_project_files() {
    let project = Project::new(&[("src/Bytes.cs", SOURCE), ("src/App.csproj", NEW), ("Directory.Build.props", EMPTY)]);
    for (path, text) in &configuration("**/*.cs", RULES) {
        project.write(path, text);
    }
    // The namespace, the call and the call under `#if`.
    assert_eq!(project.check().0.len(), 3, "a .NET 8 project has both forms");
    let steps = [
        // netstandard2.0 has no span type: the namespace and the call of the .NET 8 branch are left.
        ("an older target is added", Edit::Write("src/App.csproj", BOTH), 2),
        ("the target is new again", Edit::Write("src/App.csproj", NEW), 3),
        ("a props file above pins the version", Edit::Write("src/Directory.Build.props", PINNED), 0),
        ("the pin is gone", Edit::Remove("src/Directory.Build.props"), 3),
        ("the project file is gone", Edit::Remove("src/App.csproj"), 0),
    ];
    for (name, edit, reported) in steps {
        project.apply(&edit);
        let (warm, _) = project.check();
        assert_eq!(warm, project.cold().check().0, "{name}: warm and cold differ");
        assert_eq!(warm.len(), reported, "{name}: {warm:?}");
    }
}
