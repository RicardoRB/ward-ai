//! Pinned requirements files (`name==version`, as `pip freeze` and `pip-compile` write them), with
//! their `-r` includes and the `# via` notes that tell a transitive package from a declared one.

use super::names::normalize;
use regex::Regex;
use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;

static PIN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([A-Za-z0-9][A-Za-z0-9._-]*)\s*(?:\[[^\]]*\])?\s*(?:===|==)\s*([^\s,;*]+)$").expect("pin pattern"));
static HASH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s--hash[= ]\S+").expect("hash pattern"));
static INCLUDE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:-r|--requirement|-c|--constraint)\s*=?\s*(\S+)$").expect("include pattern"));
const VIA: &str = "via";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    pub name: String,
    pub version: String,
    pub file: String,
    pub transitive: bool,
}

struct Logical {
    number: usize,
    text: String,
}

/// The `.` and `..` of a path resolved by name, as `Path.normalize` does.
pub fn normalized(path: &Path) -> PathBuf {
    let mut result = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                if !result.pop() {
                    result.push("..");
                }
            }
            Component::CurDir => {}
            other => result.push(other),
        }
    }
    result
}

/// Every pin of `file` and of the files it includes with `-r`, in reading order.
pub fn read(root: &Path, file: &Path) -> Result<Vec<Pin>, String> {
    let mut reader = Reader { root: normalized(root), pins: Vec::new(), visited: HashSet::new() };
    reader.file(&normalized(file))?;
    Ok(reader.pins)
}

struct Reader {
    root: PathBuf,
    pins: Vec<Pin>,
    visited: HashSet<PathBuf>,
}

impl Reader {
    fn file(&mut self, file: &Path) -> Result<(), String> {
        if !self.visited.insert(file.to_path_buf()) {
            return Ok(());
        }
        let label = file.strip_prefix(&self.root).map(|rest| rest.to_string_lossy().replace('\\', "/")).unwrap_or_default();
        let text = std::fs::read_to_string(file).map_err(|_| format!("{label} cannot be read"))?;
        let lines: Vec<&str> = text.lines().collect();
        let mut last: Option<usize> = None;
        let mut in_via = false;
        let mut via: Vec<String> = Vec::new();
        for logical in logical_lines(&lines) {
            if logical.text.starts_with('#') {
                in_via = annotation(logical.text[1..].trim(), in_via, &mut via);
                continue;
            }
            self.flush(last, &via);
            via.clear();
            last = if logical.text.is_empty() { None } else { self.requirement(file, &label, &logical, &mut via)? };
            in_via = last.is_some() && (!via.is_empty() || logical.text.contains("# via"));
        }
        self.flush(last, &via);
        Ok(())
    }

    fn flush(&mut self, last: Option<usize>, via: &[String]) {
        let transitive = !via.is_empty() && via.iter().all(|item| !item.starts_with("-r") && !item.starts_with("-c"));
        if let Some(index) = last {
            self.pins[index].transitive = transitive;
        }
    }

    fn requirement(&mut self, file: &Path, label: &str, logical: &Logical, via: &mut Vec<String>) -> Result<Option<usize>, String> {
        let inline = comment(&logical.text, via);
        let text = HASH.replace_all(inline, "").trim().to_owned();
        if text.is_empty() {
            return Ok(None);
        }
        if text.starts_with('-') {
            self.option(file, label, logical.number, &text)?;
            return Ok(None);
        }
        let requirement = text.split(';').next().unwrap_or("").trim();
        let Some(pin) = PIN.captures(requirement) else {
            return Err(format!("{label} line {}: '{requirement}' is not an exact version (use name==version)", logical.number));
        };
        self.pins.push(Pin { name: normalize(&pin[1]), version: pin[2].to_owned(), file: label.to_owned(), transitive: false });
        Ok(Some(self.pins.len() - 1))
    }

    fn option(&mut self, file: &Path, label: &str, number: usize, text: &str) -> Result<(), String> {
        if text.starts_with("-e") || text.starts_with("--editable") {
            return Err(format!("{label} line {number}: an editable requirement is not an exact version"));
        }
        let Some(include) = INCLUDE.captures(text) else { return Ok(()) };
        let target = self.include(file, label, number, &include[1])?;
        if text.starts_with("-r") || text.starts_with("--requirement") {
            self.file(&target)?;
        }
        Ok(())
    }

    fn include(&self, file: &Path, label: &str, number: usize, name: &str) -> Result<PathBuf, String> {
        let target = normalized(&file.parent().unwrap_or(Path::new("")).join(name));
        if target.starts_with(&self.root) && target.is_file() {
            Ok(target)
        } else {
            Err(format!("{label} line {number}: the included file {name} is not in the project"))
        }
    }
}

/// Lines joined where a `\` ends them, each with the number of its first physical line.
fn logical_lines(lines: &[&str]) -> Vec<Logical> {
    let mut result = Vec::new();
    let mut joined = String::new();
    let mut first = 0;
    for (index, raw) in lines.iter().enumerate() {
        let continued = raw.ends_with('\\');
        joined.push_str(if continued { &raw[..raw.len() - 1] } else { raw });
        joined.push(' ');
        if first == 0 {
            first = index + 1;
        }
        if !continued {
            result.push(Logical { number: first, text: joined.trim().to_owned() });
            joined.clear();
            first = 0;
        }
    }
    result
}

/// Collects the `via` lines of a `pip-compile` annotation; returns whether one is still open.
fn annotation(text: &str, in_via: bool, via: &mut Vec<String>) -> bool {
    if let Some(rest) = text.strip_prefix(VIA) {
        let rest = rest.trim();
        if !rest.is_empty() {
            via.push(rest.to_owned());
        }
        return true;
    }
    if in_via && !text.is_empty() {
        via.push(text.to_owned());
        return true;
    }
    in_via
}

/// The requirement without a trailing ` # via ...` note, which joins `via`.
fn comment<'a>(line: &'a str, via: &mut Vec<String>) -> &'a str {
    let Some(hash) = line.find(" #") else { return line };
    let note = line[hash + 2..].trim();
    if note.starts_with(VIA) {
        annotation(note, false, via);
    }
    &line[..hash]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn project(files: &[(&str, &str)]) -> PathBuf {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!("ward-req-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        for (name, content) in files {
            fs::write(root.join(name), content).unwrap();
        }
        root
    }

    fn pins(files: &[(&str, &str)]) -> Result<Vec<String>, String> {
        let root = project(files);
        let result = read(&root, &root.join(files[0].0));
        let _ = fs::remove_dir_all(&root);
        result.map(|pins| pins.iter().map(|pin| format!("{} {} {} {}", pin.name, pin.version, pin.file, pin.transitive)).collect())
    }

    #[test]
    fn via_notes_mark_transitive_pins_unless_they_name_a_requirements_file() {
        let text = "a==1\n    # via b\nb==2\n    # via\n    #   -r requirements.in\n    #   c\nc==3 # via a\nd==4  # via -c constraints.txt\n";
        assert_eq!(pins(&[("r.txt", text)]).unwrap(), ["a 1 r.txt true", "b 2 r.txt false", "c 3 r.txt true", "d 4 r.txt false"]);
    }

    #[test]
    fn hashes_markers_and_continuations_are_ignored() {
        let text = "Requests[socks]==2.0 ; python_version >= \"3.8\" \\\n    --hash=sha256:abc \\\n    --hash=sha256:def\n\n# comment\nx_y===1.0\n";
        assert_eq!(pins(&[("r.txt", text)]).unwrap(), ["requests 2.0 r.txt false", "x-y 1.0 r.txt false"]);
    }

    #[test]
    fn includes_are_followed_once_and_constraints_are_not() {
        let files = [("r.txt", "-r base.txt\n-r base.txt\n-c cons.txt\n--requirement=base.txt\na==1\n"), ("base.txt", "-r r.txt\nb==2\n"), ("cons.txt", "z==9\n")];
        assert_eq!(pins(&files).unwrap(), ["b 2 base.txt false", "a 1 r.txt false"]);
    }

    #[test]
    fn a_requirement_that_is_not_pinned_names_its_line() {
        assert_eq!(pins(&[("r.txt", "a==1\nb>=2\n")]).unwrap_err(), "r.txt line 2: 'b>=2' is not an exact version (use name==version)");
        assert_eq!(pins(&[("r.txt", "c==1.*\n")]).unwrap_err(), "r.txt line 1: 'c==1.*' is not an exact version (use name==version)");
    }

    #[test]
    fn editable_and_missing_includes_are_errors() {
        assert_eq!(pins(&[("r.txt", "-e .\n")]).unwrap_err(), "r.txt line 1: an editable requirement is not an exact version");
        assert_eq!(pins(&[("r.txt", "--editable=.\n")]).unwrap_err(), "r.txt line 1: an editable requirement is not an exact version");
        assert_eq!(pins(&[("r.txt", "-r gone.txt\n")]).unwrap_err(), "r.txt line 1: the included file gone.txt is not in the project");
        assert_eq!(pins(&[("r.txt", "-r ../outside.txt\n")]).unwrap_err(), "r.txt line 1: the included file ../outside.txt is not in the project");
        assert_eq!(pins(&[("r.txt", "--index-url https://x\na==1\n")]).unwrap(), ["a 1 r.txt false"]);
    }

    #[test]
    fn an_unreadable_file_is_named() {
        let root = project(&[]);
        let error = read(&root, &root.join("none.txt")).unwrap_err();
        let _ = fs::remove_dir_all(&root);
        assert_eq!(error, "none.txt cannot be read");
    }

    #[test]
    fn dots_in_paths_resolve_by_name() {
        assert_eq!(normalized(Path::new("/a/./b/../c")), PathBuf::from("/a/c"));
        assert_eq!(normalized(Path::new("../a")), PathBuf::from("../a"));
    }
}
