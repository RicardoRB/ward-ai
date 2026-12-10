//! The build tool checks of each toolchain.

use super::ToolchainPorts;
use crate::domain::doctor::{android, java_warning, node_warning, python_incompatibility, xcode_incompatibility, EnvironmentFacts, Finding};
use crate::domain::project::{BuildTool, Framework, Project, Toolchain};

/// `gates` are the gate types ward.toml enables.
pub fn findings(project: &Project, facts: &EnvironmentFacts, ports: &ToolchainPorts, gates: &[String]) -> Vec<Finding> {
    match project.build_tool.toolchain() {
        Toolchain::Jvm => jvm(project, facts, ports, gates),
        Toolchain::Node => node(project, facts),
        Toolchain::Python => python(project, facts),
        Toolchain::Rust => vec![required(facts, "cargo", "cargo is required on PATH; install Rust with rustup (https://rustup.rs).")],
        Toolchain::Dotnet => vec![required(facts, "dotnet", "dotnet is required on PATH; install the .NET SDK from https://dotnet.microsoft.com/download.")],
        Toolchain::Swift => swift(project, facts, ports),
        Toolchain::Go | Toolchain::None => {
            let tool = project.build_tool.display_name();
            vec![Finding::warning(&tool.to_lowercase(), &format!("Ward does not check the {tool} toolchain yet."))]
        }
    }
}

fn executable(facts: &EnvironmentFacts, name: &str) -> Finding {
    required(facts, name, &format!("{name} is required on PATH."))
}

fn required(facts: &EnvironmentFacts, name: &str, missing: &str) -> Finding {
    if facts.has_executable(name) { Finding::ok(name, &format!("{name} available.")) } else { Finding::error(name, missing) }
}

fn unsupported(tool: BuildTool) -> Finding {
    Finding::warning(&tool.display_name().to_lowercase(), &format!("Ward does not support {} yet.", tool.display_name()))
}

fn jvm(project: &Project, facts: &EnvironmentFacts, ports: &ToolchainPorts, gates: &[String]) -> Vec<Finding> {
    let gradle = project.build_tool == BuildTool::Gradle;
    let tool = project.build_tool.display_name();
    let wrapper = facts.flag(if gradle { "gradleWrapperAvailable" } else { "mavenWrapperAvailable" });
    let message = if wrapper { format!("{} available.", if gradle { "Gradle Wrapper" } else { "Maven Wrapper" }) } else { format!("System {tool} is required.") };
    let usable = wrapper || facts.has_executable(project.build_tool.executable());
    let mut findings = vec![if usable { Finding::ok(&tool.to_lowercase(), &message) } else { Finding::error(&tool.to_lowercase(), &message) }];
    let jdk = ports.runtime_jdk.runtime_jdk(project);
    findings.push(match jdk {
        None => Finding::warning("jdk", "The runtime JDK could not be determined: neither the build tool nor its wrapper reported a Java version."),
        Some(jdk) => java_warning(jdk).map_or_else(|| Finding::ok("jdk", &format!("JDK {jdk} runs the build.")), |message| Finding::warning("jdk", &message)),
    });
    if let Some(jdk) = jdk {
        findings.extend(ports.pins.unsupported(project, gates, jdk).into_iter().map(|(gate, reason)| Finding::warning(&gate, &format!("{reason}."))));
    }
    findings.push(if facts.has_executable("javac") {
        Finding::ok("java-type-inputs", "A JDK is available for native Java type resolution. Set java-classpath to a file of library jars to resolve library types.")
    } else {
        Finding::warning("java-type-inputs", "hint: native Java type resolution reads a JDK image; install a JDK and put javac on PATH.")
    });
    if project.framework == Framework::Android {
        findings.push(android_sdk(facts));
        let plugin = facts.value("androidGradlePluginVersion");
        if !plugin.is_empty() {
            findings.push(android_plugin(plugin, facts.value("gradleVersion"), jdk));
        }
    }
    findings
}

fn android_sdk(facts: &EnvironmentFacts) -> Finding {
    if facts.flag("androidSdkHome") {
        Finding::ok("android-sdk", "Android SDK found through ANDROID_HOME.")
    } else if facts.flag("androidSdkRoot") {
        Finding::ok("android-sdk", "Android SDK found through ANDROID_SDK_ROOT.")
    } else {
        Finding::warning("android-sdk", "No Android SDK found: set ANDROID_HOME or ANDROID_SDK_ROOT to an existing directory.")
    }
}

/// Names the JDK or Gradle the plugin needs when the build's Gradle or JDK is older.
fn android_plugin(plugin: &str, gradle: &str, jdk: Option<u32>) -> Finding {
    const NAME: &str = "android-gradle-plugin";
    if let (Some(need), Some(jdk)) = (android::minimum_jdk(plugin), jdk)
        && jdk < need
    {
        return Finding::warning(NAME, &format!("Android Gradle Plugin {plugin} needs JDK {need} or newer, and the build runs on JDK {jdk}."));
    }
    if let Some(need) = android::minimum_gradle(plugin)
        && !gradle.is_empty()
        && android::older(gradle, need)
    {
        return Finding::warning(NAME, &format!("Android Gradle Plugin {plugin} needs Gradle {need} or newer, and the wrapper pins Gradle {gradle}."));
    }
    Finding::ok(NAME, &format!("Android Gradle Plugin {plugin} runs on this Gradle and JDK."))
}

fn node(project: &Project, facts: &EnvironmentFacts) -> Vec<Finding> {
    let mut findings = Vec::new();
    if project.build_tool != BuildTool::Bun {
        findings.push(executable(facts, "node"));
    }
    findings.push(executable(facts, project.build_executable()));
    if let Some(message) = node_warning(project) {
        findings.push(Finding::warning("node-version", &message));
    }
    findings.push(if facts.flag("typescriptResolvable") {
        Finding::ok("typescript-type-inputs", "typescript resolves from node_modules, so native TypeScript type resolution has its declarations.")
    } else {
        Finding::warning("typescript-type-inputs", "hint: native TypeScript type resolution reads node_modules; declare typescript in the project and install its dependencies.")
    });
    findings
}

fn python(project: &Project, facts: &EnvironmentFacts) -> Vec<Finding> {
    let mut findings = vec![if facts.has_executable("python3") || facts.has_executable("python") {
        Finding::ok("python", "Python interpreter available.")
    } else if project.build_tool == BuildTool::Uv {
        Finding::warning("python", "python3 is not on PATH; uv installs its own interpreter.")
    } else {
        Finding::error("python", "python3 or python is required on PATH.")
    }];
    match project.build_tool {
        BuildTool::Uv | BuildTool::Poetry => findings.push(executable(facts, project.build_executable())),
        BuildTool::Pdm | BuildTool::Hatch => findings.push(unsupported(project.build_tool)),
        BuildTool::Pip if project.wrapper => findings.push(Finding::ok("venv", ".venv available.")),
        BuildTool::Pip => findings.push(Finding::warning("venv", "No .venv in the project root; create one with 'python3 -m venv .venv'.")),
        _ => {}
    }
    if let Some(message) = python_incompatibility(project) {
        findings.push(Finding::error("python-version", &message));
    }
    findings
}

fn swift(project: &Project, facts: &EnvironmentFacts, ports: &ToolchainPorts) -> Vec<Finding> {
    let mut findings = vec![executable(facts, "swift")];
    if project.build_tool != BuildTool::SwiftPm {
        findings.push(executable(facts, "xcodebuild"));
        findings.push(executable(facts, "xcrun"));
    }
    findings.push(if !ports.xcode.mac_os() {
        Finding::warning("platform", "Ward verifies Swift projects on macOS only.")
    } else {
        match ports.xcode.xcode_version() {
            None => Finding::warning("xcode", "Could not read the Xcode version."),
            Some(version) => xcode_incompatibility(&version).map_or_else(|| Finding::ok("xcode", &format!("Xcode {version} selected.")), |message| Finding::error("xcode", &message)),
        }
    });
    match project.build_tool {
        BuildTool::Tuist | BuildTool::XcodeGen => findings.push(unsupported(project.build_tool)),
        BuildTool::Xcode if project.wrapper => findings.push(Finding::warning("cocoapods", "CocoaPods trunk is read-only; Ward does not install pods.")),
        _ => {}
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::doctor::{PinnedTools, RuntimeJdk, XcodeInspection};
    use crate::domain::project::Language;
    use std::path::PathBuf;

    struct Jdk(Option<u32>);

    impl RuntimeJdk for Jdk {
        fn runtime_jdk(&self, _: &Project) -> Option<u32> {
            self.0
        }
    }

    struct Xcode(bool, Option<&'static str>);

    impl XcodeInspection for Xcode {
        fn mac_os(&self) -> bool {
            self.0
        }
        fn xcode_version(&self) -> Option<String> {
            self.1.map(str::to_owned)
        }
    }

    struct Pins;

    impl PinnedTools for Pins {
        fn unsupported(&self, _: &Project, gates: &[String], jdk: u32) -> Vec<(String, String)> {
            gates.iter().map(|gate| (gate.clone(), format!("pitest-maven 1.17.4 runs on JDK 8 to 10; this project builds on JDK {jdk}"))).collect()
        }
    }

    fn ports(jdk: Option<u32>, xcode: Xcode) -> ToolchainPorts {
        ToolchainPorts { runtime_jdk: Box::new(Jdk(jdk)), xcode: Box::new(xcode), pins: Box::new(Pins) }
    }

    #[test]
    fn a_pinned_tool_the_jdk_cannot_run_is_a_warning_after_the_jdk() {
        let found = lines(&findings(&project(BuildTool::Maven, Framework::None), &facts(&["javac"], &[("mavenWrapperAvailable", "true")]), &ports(Some(21), Xcode(true, None)), &["mutation".to_owned()]));
        assert_eq!(found[1..3], ["[OK] jdk JDK 21 runs the build.".to_owned(), "[WARNING] mutation pitest-maven 1.17.4 runs on JDK 8 to 10; this project builds on JDK 21.".to_owned()]);
    }

    fn facts(executables: &[&str], values: &[(&str, &str)]) -> EnvironmentFacts {
        EnvironmentFacts { executables: executables.iter().map(|name| (*name).to_owned()).collect(), values: values.iter().map(|(key, value)| ((*key).to_owned(), (*value).to_owned())).collect() }
    }

    fn lines(findings: &[Finding]) -> Vec<String> {
        findings.iter().map(|finding| format!("[{}] {} {}", finding.status.name(), finding.name, finding.message)).collect()
    }

    fn project(tool: BuildTool, framework: Framework) -> Project {
        Project::new(PathBuf::from("/p"), Language::Java, tool, framework)
    }

    #[test]
    fn a_maven_project_needs_maven_and_a_jdk() {
        let found = findings(&project(BuildTool::Maven, Framework::None), &facts(&["javac"], &[("mavenWrapperAvailable", "true")]), &ports(Some(25), Xcode(true, None)), &[]);
        assert_eq!(lines(&found)[..2], ["[OK] maven Maven Wrapper available.".to_owned(), "[OK] jdk JDK 25 runs the build.".to_owned()]);
        let bare = findings(&project(BuildTool::Gradle, Framework::None), &facts(&[], &[]), &ports(None, Xcode(true, None)), &[]);
        assert_eq!(lines(&bare)[0], "[ERROR] gradle System Gradle is required.");
        assert!(lines(&bare)[1].starts_with("[WARNING] jdk The runtime JDK could not be determined"));
        assert!(lines(&bare)[2].starts_with("[WARNING] java-type-inputs hint:"));
    }

    #[test]
    fn an_android_project_checks_the_sdk_and_the_plugin() {
        let values = [("androidSdkRoot", "true"), ("androidGradlePluginVersion", "8.9.0"), ("gradleVersion", "8.10")];
        let found = lines(&findings(&project(BuildTool::Gradle, Framework::Android), &facts(&["gradle"], &values), &ports(Some(21), Xcode(true, None)), &[]));
        assert_eq!(found[3], "[OK] android-sdk Android SDK found through ANDROID_SDK_ROOT.");
        assert_eq!(found[4], "[WARNING] android-gradle-plugin Android Gradle Plugin 8.9.0 needs Gradle 8.11.1 or newer, and the wrapper pins Gradle 8.10.");
        let old_jdk = lines(&findings(&project(BuildTool::Gradle, Framework::Android), &facts(&[], &values), &ports(Some(11), Xcode(true, None)), &[]));
        assert!(old_jdk[4].contains("needs JDK 17 or newer, and the build runs on JDK 11."));
    }

    #[test]
    fn node_python_swift_and_other_toolchains() {
        let npm = Project { language_version: "20".to_owned(), ..project(BuildTool::Npm, Framework::None) };
        assert_eq!(lines(&findings(&npm, &facts(&["node"], &[]), &ports(None, Xcode(true, None)), &[]))[..3], ["[OK] node node available.".to_owned(), "[ERROR] npm npm is required on PATH.".to_owned(), "[WARNING] node-version Ward supports Node 22 and 24; the project uses Node 20, and Ward may not work with it.".to_owned()]);
        let uv = Project { language_version: "3.10".to_owned(), ..project(BuildTool::Uv, Framework::None) };
        assert_eq!(lines(&findings(&uv, &facts(&["uv"], &[]), &ports(None, Xcode(true, None)), &[])), ["[WARNING] python python3 is not on PATH; uv installs its own interpreter.", "[OK] uv uv available.", "[ERROR] python-version Python 3.10 is INCOMPATIBLE; Ward supports Python 3.11 to 3.14."]);
        assert_eq!(lines(&findings(&project(BuildTool::Hatch, Framework::None), &facts(&["python3"], &[]), &ports(None, Xcode(true, None)), &[]))[1], "[WARNING] hatch Ward does not support Hatch yet.");
        let xcode = Project { wrapper: true, ..project(BuildTool::Xcode, Framework::None) };
        assert_eq!(lines(&findings(&xcode, &facts(&["swift", "xcodebuild", "xcrun"], &[]), &ports(None, Xcode(true, Some("16.4"))), &[]))[3..], ["[ERROR] xcode Xcode 16.4 is INCOMPATIBLE; Ward needs Xcode 26.0 or newer.".to_owned(), "[WARNING] cocoapods CocoaPods trunk is read-only; Ward does not install pods.".to_owned()]);
        assert_eq!(lines(&findings(&project(BuildTool::SwiftPm, Framework::None), &facts(&[], &[]), &ports(None, Xcode(false, None)), &[]))[1], "[WARNING] platform Ward verifies Swift projects on macOS only.");
        assert_eq!(lines(&findings(&project(BuildTool::Go, Framework::None), &facts(&[], &[]), &ports(None, Xcode(true, None)), &[])), ["[WARNING] go Ward does not check the Go toolchain yet."]);
        assert_eq!(lines(&findings(&project(BuildTool::Cargo, Framework::None), &facts(&["cargo"], &[]), &ports(None, Xcode(true, None)), &[])), ["[OK] cargo cargo available."]);
        assert_eq!(lines(&findings(&project(BuildTool::Dotnet, Framework::None), &facts(&[], &[]), &ports(None, Xcode(true, None)), &[])), ["[ERROR] dotnet dotnet is required on PATH; install the .NET SDK from https://dotnet.microsoft.com/download."]);
    }
}
