//! #1415: the places a C# rule leaves out because of another file of the project (a filter for the
//! whole application, a global using, a `DbSet` declared elsewhere, a derived attribute), after an
//! edit that adds or takes away what exempts them.
use crate::configuration;
use crate::edited_project::{Edit, Project};

const PROJECT: &str = "<Project Sdk=\"Microsoft.NET.Sdk.Web\">\n  <PropertyGroup>\n    <TargetFramework>net8.0</TargetFramework>\n  </PropertyGroup>\n  <ItemGroup>\n    <Using Include=\"Xunit\" />\n  </ItemGroup>\n</Project>\n";
const NO_USING: &str = "<Project Sdk=\"Microsoft.NET.Sdk.Web\">\n  <PropertyGroup>\n    <TargetFramework>net8.0</TargetFramework>\n  </PropertyGroup>\n</Project>\n";
const CONTROLLER: &str = "using Microsoft.AspNetCore.Mvc;\n\npublic class AccountsController : Controller\n{\n    [HttpPost]\n    public IActionResult Transfer(string to)\n    {\n        return Ok();\n    }\n}\n";
const TESTS: &str = "namespace Shop;\n\npublic class Sums\n{\n    [Fact]\n    public void Adds_numbers()\n    {\n    }\n}\n";
const PLAIN_STARTUP: &str = "public static class Startup\n{\n    public static void Configure(IServiceCollection services, bool strict)\n    {\n        services.AddControllersWithViews(options => { });\n    }\n}\n";
const FILTERED_STARTUP: &str = "public static class Startup\n{\n    public static void Configure(IServiceCollection services, bool strict)\n    {\n        services.AddControllersWithViews(options => options.Filters.Add(new AutoValidateAntiforgeryTokenAttribute()));\n    }\n}\n";
const CONDITIONAL_STARTUP: &str = "public static class Startup\n{\n    public static void Configure(IServiceCollection services, bool strict)\n    {\n        services.AddControllersWithViews(options => { if (strict) options.Filters.Add(new AutoValidateAntiforgeryTokenAttribute()); });\n    }\n}\n";
const GENERIC_STARTUP: &str = "public static class Startup\n{\n    public static void Configure(IServiceCollection services, bool strict)\n    {\n        services.AddControllersWithViews(options => { options.Filters.Add<AutoValidateAntiforgeryTokenAttribute>(); });\n    }\n}\n";
const TYPEOF_STARTUP: &str = "public static class Startup\n{\n    public static void Configure(IServiceCollection services, bool strict)\n    {\n        services.AddControllersWithViews(options => options.Filters.Add(typeof(AutoValidateAntiforgeryTokenAttribute)));\n    }\n}\n";
const IGNORING_STARTUP: &str = "public static class Startup\n{\n    public static void Configure(IServiceCollection services, bool strict)\n    {\n        services.AddControllersWithViews(options => options.Filters.Add(new IgnoreAntiforgeryTokenAttribute()));\n    }\n}\n";
const RETURNING_STARTUP: &str = "public static class Startup\n{\n    public static void Configure(IServiceCollection services, bool strict)\n    {\n        services.AddControllersWithViews(options => { if (strict) return; options.Filters.Add(new AutoValidateAntiforgeryTokenAttribute()); });\n    }\n}\n";
const OTHER_STARTUP: &str = "public static class Startup\n{\n    public static void Configure(IServiceCollection services, bool strict)\n    {\n        services.AddCache(options => options.Filters.Add(new AutoValidateAntiforgeryTokenAttribute()));\n    }\n}\n";
const VENDOR_STARTUP: &str = "public static class Startup\n{\n    public static void Configure(IServiceCollection services, bool strict)\n    {\n        services.AddControllersWithViews(options => options.Filters.Add(new Vendor.ValidateAntiForgeryTokenAttribute()));\n    }\n}\n";
const CLEARING_STARTUP: &str = "public static class Startup\n{\n    public static void Configure(IServiceCollection services, bool strict)\n    {\n        services.AddControllersWithViews(options => { options.Filters.Add(new AutoValidateAntiforgeryTokenAttribute()); options.Filters.Clear(); });\n    }\n}\n";
const HOSTS_STARTUP: &str = "public static class Startup\n{\n    public static void Configure(IServiceCollection services, bool strict)\n    {\n        services.AddControllersWithViews(options => options.Filters.Add(new AutoValidateAntiforgeryTokenAttribute()));\n    }\n}\npublic static class Two\n{\n    public static void Start()\n    {\n        WebApplication.CreateBuilder();\n        WebApplication.CreateBuilder();\n    }\n}\n";
const QUERIED: &str = "namespace Shop;\n\npublic class Context\n{\n    public DbSet<User> Users { get; set; }\n}\n";
const LISTED: &str = "namespace Shop;\n\npublic class Context\n{\n    public List<User> Users { get; set; }\n}\n";
const SEARCH: &str = "namespace Shop;\n\npublic class Search\n{\n    private readonly Context context;\n\n    public void Find(string name)\n    {\n        var found = context.Users.Where(u => u.Name.ToLower() == name);\n    }\n}\n";
const FAMILY: &str = "using System;\n\nnamespace Shop;\n\npublic class FamilyAttribute : Attribute\n{\n}\n";
const MEMBER: &str = "namespace Shop;\n\npublic sealed class MemberAttribute : FamilyAttribute\n{\n}\n";
const ALONE: &str = "namespace Shop;\n\npublic sealed class MemberAttribute\n{\n}\n";
const RULES: &str = "csharp.action-missing-antiforgery\", \"csharp.identifier-underscore\", \"csharp.case-conversion-before-comparison\", \"csharp.unsealed-public-attribute";

#[test]
fn csharp_exemptions_follow_the_other_files_of_the_project() {
    let project = Project::new(&[
        ("src/App.csproj", PROJECT),
        ("src/AccountsController.cs", CONTROLLER),
        ("src/Sums.cs", TESTS),
        ("src/Startup.cs", PLAIN_STARTUP),
        ("src/Context.cs", QUERIED),
        ("src/Search.cs", SEARCH),
        ("src/Family.cs", FAMILY),
        ("src/Member.cs", MEMBER),
    ]);
    for (path, text) in &configuration("**/*.cs", RULES) {
        project.write(path, text);
    }
    // Only the action: the test name, the query and the base attribute are all left out.
    assert_eq!(project.check().0.len(), 1, "{:?}", project.check().0);
    let steps = [
        ("a filter for the whole application is added", Edit::Write("src/Startup.cs", FILTERED_STARTUP), 0),
        ("the filter is named as a type argument", Edit::Write("src/Startup.cs", GENERIC_STARTUP), 0),
        ("the filter ignores the token", Edit::Write("src/Startup.cs", IGNORING_STARTUP), 1),
        ("the filter is named with typeof", Edit::Write("src/Startup.cs", TYPEOF_STARTUP), 0),
        ("the filter depends on a condition", Edit::Write("src/Startup.cs", CONDITIONAL_STARTUP), 1),
        ("the filter is added again", Edit::Write("src/Startup.cs", FILTERED_STARTUP), 0),
        ("a return comes before it", Edit::Write("src/Startup.cs", RETURNING_STARTUP), 1),
        ("another call takes the lambda", Edit::Write("src/Startup.cs", OTHER_STARTUP), 1),
        ("the attribute is of another namespace", Edit::Write("src/Startup.cs", VENDOR_STARTUP), 1),
        ("the filters are cleared", Edit::Write("src/Startup.cs", CLEARING_STARTUP), 1),
        ("the project has two hosts", Edit::Write("src/Startup.cs", HOSTS_STARTUP), 1),
        ("the filter stands in a test file", Edit::Write("src/StartupTests.cs", FILTERED_STARTUP), 1),
        ("the filter is in place", Edit::Write("src/Startup.cs", TYPEOF_STARTUP), 0),
        ("the filter depends on a condition again", Edit::Write("src/Startup.cs", CONDITIONAL_STARTUP), 1),
        ("the set becomes a list", Edit::Write("src/Context.cs", LISTED), 2),
        ("nothing derives from the attribute", Edit::Write("src/Member.cs", ALONE), 3),
        ("the global using is gone", Edit::Write("src/App.csproj", NO_USING), 4),
    ];
    for (name, edit, reported) in steps {
        project.apply(&edit);
        let (warm, _) = project.check();
        assert_eq!(warm, project.cold().check().0, "{name}: warm and cold differ");
        assert_eq!(warm.len(), reported, "{name}: {warm:?}");
    }
}
