//! The folders of a Swift project's targets, read from `Package.swift` and every
//! `*.xcodeproj/project.pbxproj` at the root without running Swift or Xcode, as 0.12.x reads them.

use regex::Regex;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

const GENERATED: [&str; 5] = [".build", ".ward", "DerivedData", "Pods", "Carthage"];

/// The folders of every target, generated folders left out, sorted and without duplicates.
pub fn target_directories(root: &Path) -> Vec<String> {
    let mut directories: Vec<String> = package_targets(root);
    for project in xcode_projects(root) {
        match fs::read_to_string(&project).ok().and_then(|text| xcode_targets(&text)) {
            Some(found) => directories.extend(found),
            None => log::warn!("event=swift-layout status=unreadable-xcode-project"),
        }
    }
    directories.retain(|directory| !directory.split('/').any(|part| GENERATED.contains(&part)));
    directories.sort();
    directories.dedup();
    directories
}

fn package_targets(root: &Path) -> Vec<String> {
    let Ok(manifest) = fs::read_to_string(root.join("Package.swift")) else { return Vec::new() };
    manifest_targets(&manifest).unwrap_or_else(|| {
        log::warn!("event=swift-layout status=computed-package-targets");
        Vec::new()
    })
}

fn xcode_projects(root: &Path) -> Vec<std::path::PathBuf> {
    let Ok(entries) = fs::read_dir(root) else { return Vec::new() };
    let mut projects: Vec<std::path::PathBuf> = entries.flatten().filter(|entry| entry.file_name().to_string_lossy().ends_with(".xcodeproj")).map(|entry| entry.path().join("project.pbxproj")).filter(|file| file.is_file()).collect();
    projects.sort();
    projects
}

/// The folder of each target a literal manifest declares; none for a computed one, whose targets
/// only `swift package dump-package` could tell.
fn manifest_targets(manifest: &str) -> Option<Vec<String>> {
    let pattern = |text: &str| Regex::new(text).ok();
    let text = pattern("//[^\n]*")?.replace_all(manifest, "").into_owned();
    let list = pattern(r"\Atargets:\s*\[")?;
    let literal = text.find("targets:").is_none_or(|start| list.is_match(&text[start..]));
    if pattern(r"\bfor\s+\w+\s+in\b|\+=|\.map\b|\.append\(|\.filter\b")?.is_match(&text) || !literal {
        return None;
    }
    let (call, name, path) = (pattern(r"\.(target|executableTarget|testTarget|macro)\(")?, pattern("name:\\s*\"([^\"]+)\"")?, pattern("path:\\s*\"([^\"]+)\"")?);
    let mut directories = Vec::new();
    let mut from = 0;
    while let Some(found) = call.captures_at(&text, from) {
        let (kind, end) = (found.get(1)?.as_str(), found.get(0)?.end());
        let arguments = arguments_from(&text, end);
        let target = name.captures(arguments)?[1].to_owned();
        directories.push(match path.captures(arguments) {
            Some(path) => normalized(&path[1]),
            None => format!("{}/{target}", if kind == "testTarget" { "Tests" } else { "Sources" }),
        });
        // A target named in another target's dependencies is not a declaration of its own.
        from = end + arguments.len();
    }
    Some(directories)
}

/// The text from `start` to the parenthesis that closes the call opened before it.
fn arguments_from(text: &str, start: usize) -> &str {
    let mut depth = 1;
    let end = text[start..]
        .char_indices()
        .find(|(_, current)| {
            match current {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => {}
            }
            depth == 0
        })
        .map_or(text.len(), |(index, _)| start + index + 1);
    &text[start..end]
}

fn normalized(path: &str) -> String {
    let trimmed = path.strip_prefix("./").unwrap_or(path);
    trimmed.strip_suffix('/').unwrap_or(trimmed).to_owned()
}

/// One value of an old-style property list.
#[derive(Debug, Clone, PartialEq)]
enum Plist {
    Text(String),
    List(Vec<Plist>),
    Dictionary(Vec<(String, Plist)>),
}

impl Plist {
    fn get(&self, key: &str) -> Option<&Plist> {
        match self {
            Plist::Dictionary(entries) => entries.iter().find(|(name, _)| name == key).map(|(_, value)| value),
            _ => None,
        }
    }

    fn text(&self, key: &str) -> &str {
        match self.get(key) {
            Some(Plist::Text(text)) => text,
            _ => "",
        }
    }

    fn items(&self, key: &str) -> &[Plist] {
        match self.get(key) {
            Some(Plist::List(items)) => items,
            _ => &[],
        }
    }

    fn as_text(&self) -> &str {
        if let Plist::Text(text) = self { text } else { "" }
    }
}

/// Parses the old-style (NeXTSTEP) property list of a `project.pbxproj`.
struct PlistParser<'a> {
    text: &'a [u8],
    position: usize,
}

impl PlistParser<'_> {
    fn parse(text: &str) -> Option<Plist> {
        PlistParser { text: text.as_bytes(), position: 0 }.dictionary()
    }

    fn dictionary(&mut self) -> Option<Plist> {
        self.consume(b'{')?;
        let mut entries = Vec::new();
        while self.peek()? != b'}' {
            let key = self.string()?;
            self.consume(b'=')?;
            entries.push((key, self.value()?));
            self.consume(b';')?;
        }
        self.consume(b'}')?;
        Some(Plist::Dictionary(entries))
    }

    fn list(&mut self) -> Option<Plist> {
        self.consume(b'(')?;
        let mut items = Vec::new();
        while self.peek()? != b')' {
            items.push(self.value()?);
            if self.peek()? == b',' {
                self.position += 1;
            }
        }
        self.consume(b')')?;
        Some(Plist::List(items))
    }

    fn value(&mut self) -> Option<Plist> {
        match self.peek()? {
            b'{' => self.dictionary(),
            b'(' => self.list(),
            _ => self.string().map(Plist::Text),
        }
    }

    fn string(&mut self) -> Option<String> {
        self.skip_space()?;
        if self.text.get(self.position) == Some(&b'"') {
            return self.quoted();
        }
        let start = self.position;
        while self.text.get(self.position).is_some_and(|current| current.is_ascii_alphanumeric() || b"_$/:.-+".contains(current)) {
            self.position += 1;
        }
        (start < self.position).then(|| String::from_utf8_lossy(&self.text[start..self.position]).into_owned())
    }

    fn quoted(&mut self) -> Option<String> {
        let mut value = Vec::new();
        self.position += 1;
        while let Some(&current) = self.text.get(self.position).filter(|current| **current != b'"') {
            if current == b'\\' && self.position + 1 < self.text.len() {
                self.position += 1;
            }
            value.push(self.text[self.position]);
            self.position += 1;
        }
        self.consume(b'"')?;
        Some(String::from_utf8_lossy(&value).into_owned())
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_space()?;
        self.text.get(self.position).copied()
    }

    fn consume(&mut self, expected: u8) -> Option<()> {
        (self.peek()? == expected).then(|| self.position += 1)
    }

    /// Skips white space and comments; none when a block comment never ends.
    fn skip_space(&mut self) -> Option<()> {
        while let Some(&current) = self.text.get(self.position) {
            let rest = &self.text[self.position..];
            if current.is_ascii_whitespace() {
                self.position += 1;
            } else if rest.starts_with(b"//") {
                self.position = rest.iter().position(|byte| *byte == b'\n').map_or(self.text.len(), |end| self.position + end + 1);
            } else if rest.starts_with(b"/*") {
                self.position += rest.windows(2).position(|pair| pair == b"*/")? + 2;
            } else {
                break;
            }
        }
        Some(())
    }
}

/// The folders of each native target of a `project.pbxproj`: its synchronized folders, then the
/// folder its Swift sources share.
fn xcode_targets(pbxproj: &str) -> Option<Vec<String>> {
    let root = PlistParser::parse(pbxproj)?;
    let Some(Plist::Dictionary(objects)) = root.get("objects") else { return Some(Vec::new()) };
    let object = |id: &str| objects.iter().find(|(key, _)| key == id).map(|(_, value)| value);
    let mut parent: HashMap<&str, &str> = HashMap::new();
    for (id, value) in objects.iter().filter(|(_, value)| value.text("isa") == "PBXGroup") {
        value.items("children").iter().for_each(|child| {
            parent.insert(child.as_text(), id);
        });
    }
    let path_of = |id: &str| -> Option<String> {
        let (mut current, mut resolved) = (Some(id), String::new());
        for _ in 0..=objects.len() {
            let Some(id) = current else { break };
            let entry = object(id);
            let (tree, own) = entry.map_or(("", ""), |entry| (entry.text("sourceTree"), entry.text("path")));
            if tree == "SOURCE_ROOT" {
                return Some(join(own, &resolved));
            }
            if !tree.is_empty() && tree != "<group>" {
                return None;
            }
            resolved = join(own, &resolved);
            current = parent.get(id).copied();
        }
        current.is_none().then_some(resolved)
    };
    let mut directories = Vec::new();
    for (_, target) in objects.iter().filter(|(_, value)| value.text("isa") == "PBXNativeTarget" && !value.text("name").is_empty()) {
        let files: Vec<String> = target
            .items("buildPhases")
            .iter()
            .filter_map(|phase| object(phase.as_text()).filter(|phase| phase.text("isa") == "PBXSourcesBuildPhase"))
            .flat_map(|phase| phase.items("files"))
            .filter_map(|file| path_of(object(file.as_text())?.text("fileRef")))
            .filter(|path| path.ends_with(".swift"))
            .collect();
        directories.extend(target.items("fileSystemSynchronizedGroups").iter().filter_map(|group| path_of(group.as_text())).filter(|path| !path.is_empty()));
        directories.extend(common_directory(&files));
    }
    Some(directories)
}

fn join(first: &str, second: &str) -> String {
    match (first.is_empty(), second.is_empty()) {
        (true, _) => second.to_owned(),
        (_, true) => first.to_owned(),
        _ => format!("{first}/{second}"),
    }
}

/// The deepest folder every file is in, if any.
fn common_directory(files: &[String]) -> Option<String> {
    let parent = |path: &str| path.rfind('/').map_or(String::new(), |end| path[..end].to_owned());
    let mut common = parent(files.first()?);
    for file in files {
        while !common.is_empty() && !file.starts_with(&format!("{common}/")) {
            common = parent(&common);
        }
    }
    (!common.is_empty()).then_some(common)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_literal_manifest_names_the_folder_of_each_target() {
        let manifest = "// swift-tools-version:5.9\nlet package = Package(name: \"App\", targets: [.target(name: \"App\", dependencies: [\"Core\", .product(name: \"X\", package: \"x\")]), .target(name: \"Core\", path: \"./Lib/Core/\"), .testTarget(name: \"AppTests\")])\n";
        assert_eq!(manifest_targets(manifest), Some(vec!["Sources/App".to_owned(), "Lib/Core".to_owned(), "Tests/AppTests".to_owned()]));
        assert_eq!(manifest_targets("let names = [\"A\"]\nlet package = Package(targets: names.map { .target(name: $0) })\n"), None);
    }

    #[test]
    fn an_xcode_project_names_its_synchronized_and_source_folders() {
        let pbxproj = "// !$*UTF8*$!\n{ objects = {\n G1 = { isa = PBXGroup; children = ( G2 ); sourceTree = \"<group>\"; };\n G2 = { isa = PBXGroup; path = App; children = ( F1, F2 ); sourceTree = \"<group>\"; };\n F1 = { isa = PBXFileReference; path = \"Domain/A.swift\"; sourceTree = \"<group>\"; };\n F2 = { isa = PBXFileReference; path = Domain/B.swift; sourceTree = \"<group>\"; };\n B1 = { isa = PBXBuildFile; fileRef = F1; };\n B2 = { isa = PBXBuildFile; fileRef = F2; };\n P1 = { isa = PBXSourcesBuildPhase; files = ( B1, B2, ); };\n S1 = { isa = PBXFileSystemSynchronizedRootGroup; path = Widgets; sourceTree = SOURCE_ROOT; };\n T1 = { isa = PBXNativeTarget; name = App; buildPhases = ( P1 ); fileSystemSynchronizedGroups = ( S1 ); };\n /* a comment */ };\n rootObject = X; }\n";
        assert_eq!(xcode_targets(pbxproj), Some(vec!["Widgets".to_owned(), "App/Domain".to_owned()]));
        assert_eq!(xcode_targets("{ objects = { A = { isa = PBXGroup; "), None);
    }
}
