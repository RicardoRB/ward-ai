//! The native targets of an Xcode project and the Swift files they compile, as
//! `XcodeProjectTargets` and `XcodeTargetDirectories` read them.
use super::plist::{self, Value};
use std::collections::HashMap;
use ward_lang_swift::domain::dependency::SwiftTarget;

/// The targets of the `project.pbxproj` text, or why it could not be read.
pub(super) fn read(pbxproj: &str) -> Result<Vec<SwiftTarget>, String> {
    let root = plist::parse(pbxproj)?;
    let entries = match root.get("objects") {
        Some(Value::Dictionary(entries)) => entries.as_slice(),
        _ => &[],
    };
    Ok(Project::new(entries).targets())
}

struct Project<'a> {
    entries: &'a [(String, Value)],
    objects: HashMap<&'a str, &'a Value>,
    parent_of: HashMap<&'a str, &'a str>,
}

impl<'a> Project<'a> {
    fn new(entries: &'a [(String, Value)]) -> Self {
        let objects: HashMap<&str, &Value> = entries.iter().map(|(id, value)| (id.as_str(), value)).collect();
        let mut parent_of = HashMap::new();
        for (id, value) in entries {
            if value.text("isa") == "PBXGroup" {
                for child in value.items("children") {
                    if let Value::Text(child) = child {
                        parent_of.insert(child.as_str(), id.as_str());
                    }
                }
            }
        }
        Self { entries, objects, parent_of }
    }

    fn object(&self, id: &Value) -> Option<&'a Value> {
        match id {
            Value::Text(id) => self.objects.get(id.as_str()).copied(),
            _ => None,
        }
    }

    fn targets(&self) -> Vec<SwiftTarget> {
        self.entries
            .iter()
            .map(|(_, object)| object)
            .filter(|object| object.text("isa") == "PBXNativeTarget" && !object.text("name").is_empty())
            .map(|object| self.target_of(object))
            .collect()
    }

    fn target_of(&self, target: &Value) -> SwiftTarget {
        let mut files = Vec::new();
        for phase in target.items("buildPhases").iter().filter_map(|id| self.object(id)) {
            if phase.text("isa") == "PBXSourcesBuildPhase" {
                for build_file in phase.items("files").iter().filter_map(|id| self.object(id)) {
                    files.extend(self.path_of(build_file.text("fileRef")).filter(|path| path.ends_with(".swift")));
                }
            }
        }
        let mut directories: Vec<String> = target
            .items("fileSystemSynchronizedGroups")
            .iter()
            .filter_map(|group| match group {
                Value::Text(id) => self.path_of(id).filter(|path| !path.is_empty()),
                _ => None,
            })
            .collect();
        directories.extend(common_directory(&files));
        let dependencies = target
            .items("dependencies")
            .iter()
            .filter_map(|id| self.object(id))
            .filter_map(|dependency| self.objects.get(dependency.text("target")))
            .map(|referenced| referenced.text("name").to_owned())
            .filter(|name| !name.is_empty())
            .collect();
        SwiftTarget { name: target.text("name").to_owned(), directories, files, dependencies }
    }

    /// The path of the file or group `id` from the project root, or none when it lies outside.
    fn path_of(&self, id: &str) -> Option<String> {
        let mut current = Some(id);
        let mut resolved = String::new();
        for _ in 0..=self.objects.len() {
            let Some(id) = current else {
                return Some(resolved);
            };
            let object = self.objects.get(id);
            let tree = object.map_or("", |o| o.text("sourceTree"));
            let own = object.map_or("", |o| o.text("path"));
            if tree == "SOURCE_ROOT" {
                return Some(join(own, &resolved));
            }
            if !tree.is_empty() && tree != "<group>" {
                return None;
            }
            resolved = join(own, &resolved);
            current = self.parent_of.get(id).copied();
        }
        current.is_none().then_some(resolved)
    }
}

fn join(first: &str, second: &str) -> String {
    match (first.is_empty(), second.is_empty()) {
        (true, _) => second.to_owned(),
        (false, true) => first.to_owned(),
        (false, false) => format!("{first}/{second}"),
    }
}

/// The deepest directory that holds every one of `files`, if any.
fn common_directory(files: &[String]) -> Option<String> {
    let mut common = directory_of(files.first()?);
    for file in files {
        while !common.is_empty() && !file.starts_with(&format!("{common}/")) {
            common = directory_of(common);
        }
    }
    (!common.is_empty()).then(|| common.to_owned())
}

fn directory_of(path: &str) -> &str {
    path.rfind('/').map_or("", |separator| &path[..separator])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_target_owns_its_swift_sources_their_common_folder_and_its_synchronized_groups() {
        let pbxproj = r#"{ objects = {
            G0 = { isa = PBXGroup; children = (G1, G3); sourceTree = "<group>"; };
            G1 = { isa = PBXGroup; children = (F1, F2); path = Shop; sourceTree = "<group>"; };
            F1 = { isa = PBXFileReference; path = Cart/Cart.swift; sourceTree = "<group>"; };
            F2 = { isa = PBXFileReference; path = Cart/Item.swift; sourceTree = "<group>"; };
            G3 = { isa = PBXFileSystemSynchronizedRootGroup; path = Kit; sourceTree = "<group>"; };
            B1 = { isa = PBXBuildFile; fileRef = F1; };
            B2 = { isa = PBXBuildFile; fileRef = F2; };
            P1 = { isa = PBXSourcesBuildPhase; files = (B1, B2); };
            T1 = { isa = PBXNativeTarget; name = Shop; buildPhases = (P1); dependencies = (D1); fileSystemSynchronizedGroups = (G3); };
            T2 = { isa = PBXNativeTarget; name = Kit; buildPhases = (); };
            D1 = { isa = PBXTargetDependency; target = T2; };
        }; }"#;
        let targets = read(pbxproj).expect("project");
        assert_eq!(targets[0].name, "Shop");
        assert_eq!(targets[0].files, ["Shop/Cart/Cart.swift", "Shop/Cart/Item.swift"]);
        assert_eq!(targets[0].directories, ["Kit", "Shop/Cart"]);
        assert_eq!(targets[0].dependencies, ["Kit"]);
        assert_eq!(targets[1].name, "Kit");
        assert!(read("{ objects = ").is_err());
    }
}
