//! #1406: what each C# file declares is kept between runs (the types, their parts and members, the
//! global usings). A warm run that reads it reports what a cold run reports after every edit of a
//! sequence, and parses only the edited file for it.

use crate::edited_project::{Edit, Project};

const RULES: &str = "version = 1\n\n[select]\npreset = \"none\"\ninclude = [\"csharp.non-serializable-field\", \"csharp.hidden-explicit-cast-in-source\", \"csharp.internal-type-not-sealed\"]\n";
const CONFIGURATION: &str = "version = 2\n\n[checks.ward]\nuses = \"ward\"\nprofiles = [\"default\"]\n\n[checks.ward.paths]\nmatch = [\"**/*.cs\"]\n";
const PLAIN_PROJECT: &str = "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <TargetFramework>net8.0</TargetFramework>\n  </PropertyGroup>\n</Project>\n";
const USING_PROJECT: &str = "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <TargetFramework>net8.0</TargetFramework>\n  </PropertyGroup>\n  <ItemGroup>\n    <Using Include=\"Lib\" />\n  </ItemGroup>\n</Project>\n";

/// `Item` is not serializable, so the field that holds it is reported.
const ORDER: &str = "using System;\n\nnamespace Shop;\n\n[Serializable]\npublic partial class Order\n{\n    private Item first;\n}\n";
/// `Widget` is known only where a using brings its namespace into scope.
const BASKET: &str = "namespace Shop;\n\n[System.Serializable]\npublic class Basket\n{\n    private Widget widget;\n}\n";
const WIDGET: &str = "namespace Lib;\n\npublic class Widget\n{\n}\n";
const ITEM: &str = "namespace Shop;\n\npublic class Item\n{\n}\n";
const MARKED_ITEM: &str = "namespace Shop;\n\n[System.Serializable]\npublic class Item\n{\n}\n";
const PART: &str = "namespace Shop;\n\npublic partial class Order\n{\n}\n";
const PART_WITH_FIELD: &str = "namespace Shop;\n\npublic partial class Order\n{\n    private Item second;\n}\n";
const TYPES: &str = "namespace Shop;\n\npublic class Base\n{\n}\n\npublic class Derived : Base\n{\n}\n\npublic class Castable\n{\n    public static explicit operator Base(Castable value) => new Base();\n}\n";
const USE: &str = "namespace Shop;\n\npublic class Use\n{\n    public Derived Run(Castable item) => (Derived)item;\n}\n";
/// Sealed or not as the base list of another file says.
const LONELY: &str = "namespace Shop;\n\ninternal class Lonely\n{\n}\n";
const HEIR: &str = "namespace Shop;\n\ninternal sealed class Heir : Lonely\n{\n}\n";

fn project() -> Project {
    Project::new(&[
        ("ward.toml", CONFIGURATION),
        ("ward-rules.toml", RULES),
        ("Shop.csproj", PLAIN_PROJECT),
        ("Order.cs", ORDER),
        ("Order.Part.cs", PART),
        ("Basket.cs", BASKET),
        ("Item.cs", ITEM),
        ("Widget.cs", WIDGET),
        ("Globals.cs", ""),
        ("Types.cs", TYPES),
        ("Use.cs", USE),
        ("Lonely.cs", LONELY),
    ])
}

/// The files the type index parsed in the run that logged `log`.
fn parsed(log: &str) -> usize {
    let events = log.lines().filter(|line| line.contains("event=csharp-declarations "));
    events.filter_map(|line| line.split(" parsed=").nth(1)?.split_whitespace().next()?.parse::<usize>().ok()).sum()
}

/// Applies `edits`, checks warm and cold, and gives how many findings there are and what the warm
/// run logged.
fn step(project: &Project, edits: &[Edit], what: &str) -> (usize, String) {
    edits.iter().for_each(|edit| project.apply(edit));
    let (found, _, log) = project.run();
    let (cold, _) = project.cold().check();
    assert_eq!(found, cold, "{what}: warm and cold differ");
    (found.len(), log)
}

#[test]
fn csharp_declarations_give_a_warm_run_what_a_cold_run_finds() {
    let project = project();
    let (base, _) = step(&project, &[], "base");
    assert!(base >= 3, "the field, the cast and the lone class: {base}");

    let (found, log) = step(&project, &[Edit::Prepend("Item.cs", "// a note\n")], "comment");
    assert_eq!((found, parsed(&log)), (base, 1), "only the edited file is parsed: {log}");

    let changes = [
        ("a mark in another file", "Item.cs", MARKED_ITEM, ITEM),
        ("a field in another part", "Order.Part.cs", PART_WITH_FIELD, PART),
        ("a conversion operator removed", "Types.cs", "namespace Shop;\n\npublic class Base\n{\n}\n\npublic class Derived : Base\n{\n}\n\npublic class Castable\n{\n}\n", TYPES),
        ("a base class in another file", "Heir.cs", HEIR, ""),
        ("a global using", "Globals.cs", "global using Lib;\n", ""),
    ];
    for (what, path, changed, restored) in changes {
        let (found, _) = step(&project, &[Edit::Write(path, changed)], what);
        assert_ne!(found, base, "{what}: the findings change");
        let (found, _) = step(&project, &[Edit::Write(path, restored)], what);
        assert_eq!(found, base, "{what}: restored");
    }

    let (found, _) = step(&project, &[Edit::Write("Shop.csproj", USING_PROJECT)], "a using of the project file");
    assert_ne!(found, base, "a using of the project file: the findings change");
    step(&project, &[Edit::Write("Shop.csproj", PLAIN_PROJECT)], "no using of the project file");

    step(&project, &[Edit::Write("Item.cs", "namespace Shop;\n\npublic class Item {{{ )\n")], "a file that stops parsing");
    let (found, _) = step(&project, &[Edit::Write("Item.cs", ITEM)], "the file repaired");
    assert_eq!(found, base, "the file repaired");
}

const CSHARP_VERSIONED: &str = "using System;\nusing System.Collections.Generic;\n\nnamespace Shop;\n\npublic class Service\n{\n    private readonly string name;\n\n    public Service(string name)\n    {\n        this.name = name;\n    }\n\n    public void Run(object other)\n    {\n        if (other == null)\n            throw new ArgumentNullException(nameof(other));\n    }\n\n    public string Kind() => nameof(List<int>);\n}\n";

/// A project file, or a `Directory.Build.props`, with these properties.
fn msbuild(sdk: &str, properties: &str) -> String {
    format!("<Project{sdk}>\n  <PropertyGroup>\n    {properties}\n  </PropertyGroup>\n</Project>\n")
}

/// #1375: the target framework and the language version decide what these rules suggest, so an edit
/// that changes only them, in the project file or in the props file above it, changes what a warm
/// run reports as it changes what a cold run reports.
#[test]
fn csharp_target_framework_and_language_version_are_part_of_the_cache_key() {
    const SDK: &str = " Sdk=\"Microsoft.NET.Sdk\"";
    const RULES: [&str; 3] = ["null-guard-throw-helper", "primary-constructor-preferred", "unbound-generic-in-nameof"];
    let net8 = msbuild(SDK, "<TargetFramework>net8.0</TargetFramework>");
    let warm = Project::new(&[("src/App/App.csproj", net8.as_str()), ("src/App/Service.cs", CSHARP_VERSIONED)]);
    warm.write("ward.toml", CONFIGURATION);
    let included = RULES.map(|rule| format!("\"csharp.{rule}\"")).join(", ");
    warm.write("ward-rules.toml", &format!("version = 1\n\n[select]\npreset = \"none\"\ninclude = [{included}]\n"));
    let steps: [(&str, &str, &str, [bool; 3]); 28] = [
        ("net8.0", "<TargetFramework>net8.0</TargetFramework>", "", [true, true, false]),
        ("net5.0", "<TargetFramework>net5.0</TargetFramework>", "", [false, false, false]),
        ("net10.0", "<TargetFramework>net10.0</TargetFramework>", "", [true, true, true]),
        ("language 13", "<TargetFramework>net10.0</TargetFramework><LangVersion>13</LangVersion>", "", [true, true, false]),
        ("language 11", "<TargetFramework>net10.0</TargetFramework><LangVersion>11</LangVersion>", "", [true, false, false]),
        ("language 14 on net5.0", "<TargetFramework>net5.0</TargetFramework><LangVersion>14</LangVersion>", "", [false, true, true]),
        ("several targets", "<TargetFrameworks>net8.0;netstandard2.0</TargetFrameworks>", "", [false, false, false]),
        ("props net10.0", "", "<TargetFramework>net10.0</TargetFramework>", [true, true, true]),
        ("props language 11", "", "<TargetFramework>net10.0</TargetFramework><LangVersion>11</LangVersion>", [true, false, false]),
        ("props net48", "", "<TargetFramework>net48</TargetFramework>", [false, false, false]),
        ("props net8.0", "", "<TargetFramework>net8.0</TargetFramework>", [true, true, false]),
        ("a computed language", "<TargetFramework>net10.0</TargetFramework><LangVersion>$(Lang)</LangVersion>", "<LangVersion>14</LangVersion>", [true, false, false]),
        ("a computed props language", "<TargetFramework>net10.0</TargetFramework>", "<LangVersion>14.$(Minor)</LangVersion>", [true, false, false]),
        ("a computed target", "<TargetFramework>$(Tfm)</TargetFramework>", "<TargetFramework>net10.0</TargetFramework>", [false, false, false]),
        ("computed targets", "<TargetFrameworks>net10.0;$(Extra)</TargetFrameworks><TargetFramework>net10.0</TargetFramework>", "", [false, false, false]),
        ("a computed props target", "", "<TargetFramework>$(Tfm)</TargetFramework>", [false, false, false]),
        ("a condition added in the project", "<TargetFramework>net10.0</TargetFramework><LangVersion Condition=\"'$(Old)' == 'true'\">11</LangVersion>", "", [true, false, false]),
        ("the condition removed in the project", "<TargetFramework>net10.0</TargetFramework>", "", [true, true, true]),
        ("a condition added in the props file", "", "<TargetFramework Condition=\"'$(Old)' == 'true'\">net10.0</TargetFramework>", [false, false, false]),
        ("the condition removed in the props file", "", "<TargetFramework>net10.0</TargetFramework>", [true, true, true]),
        ("a conditional language", "<TargetFramework>net8.0</TargetFramework><LangVersion Condition=\"'$(Configuration)' == 'Debug'\">9</LangVersion>", "", [true, false, false]),
        ("a conditional target over a props target", "<TargetFramework Condition=\"'$(Legacy)' == 'true'\">net48</TargetFramework>", "<TargetFramework>net10.0</TargetFramework>", [false, false, false]),
        ("a conditional language group", "<TargetFramework>net8.0</TargetFramework></PropertyGroup><PropertyGroup Condition=\"'$(Preview)' == 'true'\"><LangVersion>14</LangVersion>", "", [true, false, false]),
        ("a conditional target group", "</PropertyGroup><PropertyGroup Condition=\"'$(Modern)' == 'true'\"><TargetFramework>net10.0</TargetFramework>", "", [false, false, false]),
        ("a condition that adds a target", "<TargetFrameworks>net10.0</TargetFrameworks><TargetFrameworks Condition=\"'$(Win)' == 'true'\">$(TargetFrameworks);net10.0-windows</TargetFrameworks>", "", [true, true, true]),
        ("a condition that adds an old target", "<TargetFrameworks>net10.0</TargetFrameworks><TargetFrameworks Condition=\"'$(Win)' == 'true'\">$(TargetFrameworks);net472</TargetFrameworks>", "", [false, false, false]),
        ("the adding condition removed", "<TargetFrameworks>net10.0</TargetFrameworks>", "", [true, true, true]),
        ("unknown", "", "", [false, false, false]),
    ];
    for (name, properties, inherited, reported) in steps {
        warm.write("src/App/App.csproj", &msbuild(SDK, properties));
        warm.write("Directory.Build.props", &msbuild("", inherited));
        let (found, _) = warm.check();
        let (cold, _) = warm.cold().check();
        assert_eq!(found, cold, "{name}: warm and cold differ");
        assert_eq!(RULES.map(|rule| found.iter().any(|finding| finding.contains(rule))), reported, "{name}: {found:?}");
    }
}

/// #1375: an `==` of the project stops the null guard rule, wherever the type or its base class is
/// declared, so an edit of another file changes what a warm run reports.
#[test]
fn csharp_equality_operators_of_other_files_are_part_of_the_cache_key() {
    const GUARD: &str = "using System;\n\nnamespace Shop;\n\npublic class Guard\n{\n    public void Run(Price price)\n    {\n        if (price == null)\n            throw new ArgumentNullException(nameof(price));\n    }\n}\n";
    const PRICE: &str = "namespace Shop;\n\npublic partial class Price : Amount\n{\n}\n";
    const AMOUNT: &str = "namespace Shop;\n\npublic class Amount\n{\n}\n";
    const AMOUNT_EQUAL: &str = "namespace Shop;\n\npublic class Amount\n{\n    public static bool operator ==(Amount a, Amount b) => true;\n\n    public static bool operator !=(Amount a, Amount b) => false;\n}\n";
    const PART_EQUAL: &str = "namespace Shop;\n\npublic partial class Price\n{\n    public static bool operator ==(Price a, Price b) => true;\n\n    public static bool operator !=(Price a, Price b) => false;\n}\n";
    let net8 = msbuild(" Sdk=\"Microsoft.NET.Sdk\"", "<TargetFramework>net8.0</TargetFramework>");
    let project = Project::new(&[("App.csproj", net8.as_str()), ("Guard.cs", GUARD), ("Price.cs", PRICE), ("Amount.cs", AMOUNT)]);
    project.write("ward.toml", CONFIGURATION);
    project.write("ward-rules.toml", "version = 1\n\n[select]\npreset = \"none\"\ninclude = [\"csharp.null-guard-throw-helper\"]\n");
    assert_eq!(step(&project, &[], "no operator").0, 1);
    for (path, changed, restored) in [("Amount.cs", AMOUNT_EQUAL, AMOUNT), ("Price.Equality.cs", PART_EQUAL, "")] {
        assert_eq!(step(&project, &[Edit::Write(path, changed)], path).0, 0, "{path}: declared");
        assert_eq!(step(&project, &[Edit::Write(path, restored)], path).0, 1, "{path}: removed");
    }
}
