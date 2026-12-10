//! A tag scanner over pom.xml that inserts plugin declarations without reformatting the file:
//! children are indented like their siblings, and comments, CDATA and declarations are skipped.

const MALFORMED: &str = "Cannot safely update pom.xml: malformed XML.";
const DEFAULT_UNIT: &str = "  ";
const BUILD: &str = "build";
const PLUGINS: &str = "plugins";
const PLUGIN_MANAGEMENT: &str = "pluginManagement";

struct Tag {
    start: usize,
    end: usize,
    name: String,
    closing: bool,
    self_closing: bool,
}

#[derive(Clone, Copy)]
struct Element {
    open_start: usize,
    open_end: usize,
    close_start: usize,
    self_closing: bool,
}

fn skip_past(xml: &str, from: usize, terminator: &str) -> Result<usize, String> {
    xml[from..].find(terminator).map(|found| from + found + terminator.len()).ok_or_else(|| MALFORMED.to_owned())
}

fn next_tag(xml: &str, from: usize, to: usize) -> Result<Option<Tag>, String> {
    let mut index = from;
    loop {
        let Some(lt) = xml[index..].find('<').map(|found| index + found).filter(|lt| *lt < to) else { return Ok(None) };
        let rest = &xml[lt..];
        if rest.starts_with("<!--") {
            index = skip_past(xml, lt, "-->")?;
        } else if rest.starts_with("<![CDATA[") {
            index = skip_past(xml, lt, "]]>")?;
        } else if rest.starts_with("<!") || rest.starts_with("<?") {
            index = skip_past(xml, lt, ">")?;
        } else {
            let end = skip_past(xml, lt, ">")?;
            let closing = rest.starts_with("</");
            let name: String = xml[if closing { lt + 2 } else { lt + 1 }..].chars().take_while(|c| !c.is_whitespace() && *c != '>' && *c != '/').collect();
            return Ok(Some(Tag { start: lt, end, name, closing, self_closing: xml[lt..end].ends_with("/>") }));
        }
    }
}

fn depth_change(tag: &Tag) -> i32 {
    if tag.closing {
        -1
    } else if tag.self_closing {
        0
    } else {
        1
    }
}

fn element(xml: &str, open: &Tag, parent: Element) -> Result<Element, String> {
    if open.closing {
        return Err(MALFORMED.to_owned());
    }
    if open.self_closing {
        return Ok(Element { open_start: open.start, open_end: open.end, close_start: open.end, self_closing: true });
    }
    let mut depth = 1;
    let mut tag = next_tag(xml, open.end, parent.close_start)?;
    while let Some(current) = tag {
        depth += depth_change(&current);
        if depth == 0 && current.name == open.name {
            return Ok(Element { open_start: open.start, open_end: open.end, close_start: current.start, self_closing: false });
        }
        if depth == 0 {
            break;
        }
        tag = next_tag(xml, current.end, parent.close_start)?;
    }
    Err(MALFORMED.to_owned())
}

fn child(xml: &str, parent: Element, name: &str) -> Result<Option<Element>, String> {
    let mut depth = 0;
    let mut tag = next_tag(xml, parent.open_end, parent.close_start)?;
    while let Some(current) = tag {
        if depth == 0 && !current.closing && current.name == name {
            return element(xml, &current, parent).map(Some);
        }
        depth += depth_change(&current);
        tag = next_tag(xml, current.end, parent.close_start)?;
    }
    Ok(None)
}

fn project(xml: &str) -> Result<Element, String> {
    let document = Element { open_start: 0, open_end: 0, close_start: xml.len(), self_closing: false };
    child(xml, document, "project")?.filter(|element| !element.self_closing).ok_or_else(|| "Cannot safely update pom.xml: missing <project> element.".to_owned())
}

/// `pom` with `plugin` added to the project's `<build><plugins>`, creating the parents it lacks.
pub fn add_plugin(pom: &str, plugin: &str) -> Result<String, String> {
    add_nested(pom, &[BUILD, PLUGINS], plugin)
}

/// `pom` with `plugin` added to `<build><pluginManagement><plugins>`.
pub fn add_managed_plugin(pom: &str, plugin: &str) -> Result<String, String> {
    add_nested(pom, &[BUILD, PLUGIN_MANAGEMENT, PLUGINS], plugin)
}

fn add_nested(pom: &str, path: &[&str], block: &str) -> Result<String, String> {
    let mut parent = project(pom)?;
    let mut name = "project";
    for (depth, step) in path.iter().enumerate() {
        match child(pom, parent, step)? {
            Some(found) => {
                parent = found;
                name = step;
            }
            None => {
                let wrapped = path[depth..].iter().rev().fold(block.to_owned(), |inner, outer| wrap(outer, &inner));
                return Ok(insert_child(pom, parent, name, &wrapped));
            }
        }
    }
    Ok(insert_child(pom, parent, name, block))
}

fn insert_child(xml: &str, parent: Element, name: &str, block: &str) -> String {
    let parent_indent = line_indent(xml, parent.open_start);
    let content = indent(block, &format!("{parent_indent}{}", indent_unit(xml)));
    if parent.self_closing {
        let open_tag = xml[parent.open_start..parent.open_end - 2].trim_end();
        return format!("{}{open_tag}>\n{content}{parent_indent}</{name}>{}", &xml[..parent.open_start], &xml[parent.open_end..]);
    }
    let line_start = xml[..parent.close_start].rfind('\n').map_or(0, |found| found + 1);
    if xml[line_start..parent.close_start].trim().is_empty() {
        return format!("{}{content}{}", &xml[..line_start], &xml[line_start..]);
    }
    format!("{}\n{content}{parent_indent}{}", &xml[..parent.close_start], &xml[parent.close_start..])
}

fn line_indent(xml: &str, position: usize) -> &str {
    let line_start = xml[..position].rfind('\n').map_or(0, |found| found + 1);
    let prefix = &xml[line_start..position];
    if prefix.trim().is_empty() { prefix } else { "" }
}

/// The indentation of the first indented line that starts a tag.
fn indent_unit(xml: &str) -> &str {
    xml.lines().map(|line| &line[..line.len() - line.trim_start().len()]).find(|prefix| !prefix.is_empty() && xml.contains(&format!("\n{prefix}<"))).unwrap_or(DEFAULT_UNIT)
}

fn wrap(name: &str, block: &str) -> String {
    format!("<{name}>\n{}</{name}>\n", indent(block, DEFAULT_UNIT))
}

fn indent(block: &str, prefix: &str) -> String {
    let lines: Vec<&str> = block.lines().filter(|line| !line.trim().is_empty()).collect();
    let common = lines.iter().map(|line| line.len() - line.trim_start().len()).min().unwrap_or(0);
    lines.iter().map(|line| format!("{prefix}{}\n", line[common..].trim_end())).collect()
}

/// `pom` with the version of `artifact` in the project-level `<build><plugins>` moved from
/// `current` to `selected`; `None` when the plugin is not declared there.
pub fn replace_plugin_version(pom: &str, artifact: &str, current: &str, selected: &str) -> Result<Option<String>, String> {
    let Some(plugins) = child(pom, project(pom)?, BUILD)?.map(|build| child(pom, build, PLUGINS)).transpose()?.flatten() else { return Ok(None) };
    let mut tag = next_tag(pom, plugins.open_end, plugins.close_start)?;
    while let Some(open) = tag {
        let plugin = element(pom, &open, plugins)?;
        if child(pom, plugin, "artifactId")?.is_some_and(|id| text(pom, id) == artifact) {
            let version = child(pom, plugin, "version")?.filter(|version| text(pom, *version) == current).ok_or_else(|| format!("Could not safely update managed Maven plugin {artifact}."))?;
            return Ok(Some(format!("{}{selected}{}", &pom[..version.open_end], &pom[version.close_start..])));
        }
        let end = if plugin.self_closing { plugin.open_end } else { skip_past(pom, plugin.close_start, ">")? };
        tag = next_tag(pom, end, plugins.close_start)?;
    }
    Ok(None)
}

/// Whether the project-level `<build><plugins>` declares `artifact`.
pub fn has_project_plugin(pom: &str, artifact: &str) -> Result<bool, String> {
    let Some(plugins) = child(pom, project(pom)?, BUILD)?.map(|build| child(pom, build, PLUGINS)).transpose()?.flatten() else { return Ok(false) };
    let mut tag = next_tag(pom, plugins.open_end, plugins.close_start)?;
    while let Some(open) = tag {
        let plugin = element(pom, &open, plugins)?;
        if child(pom, plugin, "artifactId")?.is_some_and(|id| text(pom, id) == artifact) {
            return Ok(true);
        }
        let end = if plugin.self_closing { plugin.open_end } else { skip_past(pom, plugin.close_start, ">")? };
        tag = next_tag(pom, end, plugins.close_start)?;
    }
    Ok(false)
}

fn text(xml: &str, element: Element) -> &str {
    xml[element.open_end..element.close_start].trim()
}

/// Whether the pom declares `artifact` anywhere.
pub fn declares(pom: &str, artifact: &str) -> bool {
    pom.contains(&format!("<artifactId>{artifact}</artifactId>"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLUGIN: &str = "<plugin>\n  <artifactId>a</artifactId>\n</plugin>\n";

    #[test]
    fn inserts_with_the_indentation_of_the_file() {
        let pom = "<?xml version=\"1.0\"?>\n<project>\n    <modelVersion>4.0.0</modelVersion>\n</project>\n";
        assert_eq!(add_plugin(pom, PLUGIN).unwrap(), "<?xml version=\"1.0\"?>\n<project>\n    <modelVersion>4.0.0</modelVersion>\n    <build>\n      <plugins>\n        <plugin>\n          <artifactId>a</artifactId>\n        </plugin>\n      </plugins>\n    </build>\n</project>\n");
        let existing = "<project>\n  <build>\n    <plugins><!-- <plugins> --></plugins>\n  </build>\n</project>\n";
        assert_eq!(add_managed_plugin(existing, PLUGIN).unwrap(), "<project>\n  <build>\n    <plugins><!-- <plugins> --></plugins>\n    <pluginManagement>\n      <plugins>\n        <plugin>\n          <artifactId>a</artifactId>\n        </plugin>\n      </plugins>\n    </pluginManagement>\n  </build>\n</project>\n");
        assert_eq!(add_plugin("<project>\n  <build/>\n</project>\n", PLUGIN).unwrap(), "<project>\n  <build>\n    <plugins>\n      <plugin>\n        <artifactId>a</artifactId>\n      </plugin>\n    </plugins>\n  </build>\n</project>\n");
        assert_eq!(add_plugin("<project/>", PLUGIN), Err("Cannot safely update pom.xml: missing <project> element.".to_owned()));
        assert_eq!(add_plugin("<project><build></project>", PLUGIN), Err(MALFORMED.to_owned()));
        assert!(declares("<artifactId>a</artifactId>", "a"));
        let pinned = "<project>\n  <build>\n    <plugins>\n      <plugin><artifactId>b</artifactId></plugin>\n      <plugin><artifactId>a</artifactId><version>1</version></plugin>\n    </plugins>\n  </build>\n</project>\n";
        assert_eq!(replace_plugin_version(pinned, "a", "1", "2").unwrap().unwrap(), pinned.replace("<version>1<", "<version>2<"));
        assert_eq!(replace_plugin_version(pinned, "a", "9", "2"), Err("Could not safely update managed Maven plugin a.".to_owned()));
        assert_eq!(replace_plugin_version(pinned, "c", "1", "2"), Ok(None));
        assert_eq!((has_project_plugin(pinned, "a"), has_project_plugin(pinned, "c"), has_project_plugin("<project/>", "a")), (Ok(true), Ok(false), Err("Cannot safely update pom.xml: missing <project> element.".to_owned())));
    }
}
