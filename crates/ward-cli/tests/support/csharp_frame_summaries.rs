//! The C# frame protection rule after an edit: it reads a stored summary of each unchanged file,
//! the project files and which files exist.
use crate::configuration;
use crate::edited_project::{Edit, Project};

const PROGRAM: &str = "using Microsoft.AspNetCore.Builder;\n\nvar builder = WebApplication.CreateBuilder(args);\nvar app = builder.Build();\napp.MapStatus();\napp.Run();\n";
const JSON: &str = "using Microsoft.AspNetCore.Builder;\nusing Microsoft.AspNetCore.Routing;\n\npublic static class Status\n{\n    public static void MapStatus(this IEndpointRouteBuilder routes) => routes.MapGet(\"/status\", () => 1);\n}\n";
const HTML: &str = "using Microsoft.AspNetCore.Builder;\nusing Microsoft.AspNetCore.Http;\nusing Microsoft.AspNetCore.Routing;\n\npublic static class Status\n{\n    public static void MapStatus(this IEndpointRouteBuilder routes) => routes.MapGet(\"/status\", () => Results.Content(\"<p>up</p>\", \"text/html\"));\n}\n";
const ALONE: &str = "<Project Sdk=\"Microsoft.NET.Sdk.Web\">\n</Project>\n";
const REFERENCING: &str = "<Project Sdk=\"Microsoft.NET.Sdk.Web\">\n  <ItemGroup>\n    <ProjectReference Include=\"Admin\\Admin.csproj\" />\n  </ItemGroup>\n</Project>\n";

/// An edit of a page file, of another source or of the project file gives what a cold run gives.
#[test]
fn csharp_frame_protection_follows_the_pages_and_the_project_files() {
    let project = Project::new(&[
        ("Program.cs", PROGRAM),
        ("Status.cs", JSON),
        ("App.csproj", ALONE),
        ("Admin/Admin.csproj", ALONE),
        ("Admin/Pages/Users.razor", "<h1>Users</h1>\n"),
    ]);
    for (path, text) in &configuration("**/*.cs", "csharp.missing-frame-protection") {
        project.write(path, text);
    }
    assert!(project.check().0.is_empty(), "a project that serves only JSON");
    let steps = [
        ("a view is added", Edit::Write("Views/Home/Index.cshtml", "<h1>Home</h1>\n"), 1),
        ("the view is removed", Edit::Remove("Views/Home/Index.cshtml"), 0),
        ("another file returns HTML", Edit::Write("Status.cs", HTML), 1),
        ("the HTML is gone", Edit::Write("Status.cs", JSON), 0),
        ("a project with a page is referenced", Edit::Write("App.csproj", REFERENCING), 1),
        ("the reference is gone", Edit::Write("App.csproj", ALONE), 0),
        ("a source that does not parse", Edit::Write("Broken.cs", "public class Broken { void M( { }\n"), 1),
    ];
    for (name, edit, reported) in steps {
        project.apply(&edit);
        let (warm, _) = project.check();
        assert_eq!(warm, project.cold().check().0, "{name}: warm and cold differ");
        let framed = warm.iter().filter(|finding| finding.contains("missing-frame-protection")).count();
        assert_eq!(framed, reported, "{name}: {warm:?}");
    }
    let (found, _) = project.check();
    assert!(found.iter().any(|f| f.contains("missing-frame-protection") && f.contains("\"certainty\":\"low\"")), "a source that was not read leaves doubt: {found:?}");
}

const PAGES: &str = "using Microsoft.AspNetCore.Builder;\nusing Microsoft.Extensions.DependencyInjection;\n\nvar builder = WebApplication.CreateBuilder(args);\nbuilder.Services.AddControllersWithViews();\nvar app = builder.Build();\napp.MapControllers();\napp.Run();\n";
const GUARD: &str = "using Microsoft.AspNetCore.Mvc.Filters;\n\npublic class DenyFramingAttribute : ActionFilterAttribute\n{\n    public override void OnResultExecuting(ResultExecutingContext context)\n    {\n        context.HttpContext.Response.Headers[\"X-Frame-Options\"] = \"DENY\";\n    }\n}\n";
const WEAK_GUARD: &str = "using Microsoft.AspNetCore.Mvc.Filters;\n\npublic class DenyFramingAttribute : ActionFilterAttribute\n{\n    public override void OnResultExecuting(ResultExecutingContext context)\n    {\n        context.HttpContext.Response.Headers[\"X-Frame-Options\"] = \"ALLOWALL\";\n    }\n}\n";
const GUARDED: &str = "using Microsoft.AspNetCore.Mvc;\n\n[DenyFraming]\npublic class HomeController : Controller\n{\n    public IActionResult Index() => View();\n}\n";
const BARE: &str = "using Microsoft.AspNetCore.Mvc;\n\npublic class HomeController : Controller\n{\n    public IActionResult Index() => View();\n}\n";

/// An edit of the filter attribute or of a controller that carries it gives what a cold run gives.
#[test]
fn csharp_frame_protection_follows_the_attribute_that_guards_the_controllers() {
    let project = Project::new(&[("Program.cs", PAGES), ("Guard.cs", GUARD), ("HomeController.cs", GUARDED), ("App.csproj", ALONE)]);
    for (path, text) in &configuration("**/*.cs", "csharp.missing-frame-protection") {
        project.write(path, text);
    }
    assert!(project.check().0.is_empty(), "every view is guarded");
    // With the header named and nothing proven, the finding is low and hidden from the report.
    let steps = [
        ("the controller loses the attribute", Edit::Write("HomeController.cs", BARE), 1),
        ("it gets it back", Edit::Write("HomeController.cs", GUARDED), 0),
        ("the filter allows every site", Edit::Write("Guard.cs", WEAK_GUARD), 1),
        ("the filter is gone", Edit::Remove("Guard.cs"), 1),
    ];
    for (name, edit, reported) in steps {
        project.apply(&edit);
        let (warm, _) = project.check();
        assert_eq!(warm, project.cold().check().0, "{name}: warm and cold differ");
        let framed = warm.iter().filter(|finding| finding.contains("missing-frame-protection")).count();
        assert_eq!(framed, reported, "{name}: {warm:?}");
    }
}
