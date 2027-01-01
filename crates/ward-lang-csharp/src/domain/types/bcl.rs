//! The .NET library types the rules name, read from `resources/types/bcl.txt`: a table written
//! from the public .NET API documentation. A type lists the members the rules need, and a
//! method name lists every overload of it, so a call is resolved only when the table knows all
//! the candidates. Entries gated by `since=N` exist from .NET `N` on; a project that targets an
//! older or an unknown framework does not see them.

use super::expr::TypeExpr;
use super::model::{Decl, Level, Library, Member, MemberKind, Param, Part, key};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use ward_analysis_api::domain::types::{ParameterModifier, TypeKind};

/// The first `netcoreapp` version that has the library facts.
const MIN_NETCOREAPP_MAJOR: u32 = 3;

const TABLE: &str = include_str!("../../../resources/types/bcl.txt");

/// The .NET versions a project targets: the lowest and the highest major version, none when a
/// target is not read. A framework older than .NET 5 counts as 0 (`netstandard2.0`, `net48`), and
/// `netcoreapp3.1` as 3. `netstandard2.1` and `netcoreapp` before 3.0 are not read: which of the
/// entries gated by a version they have is not known to the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Framework {
    pub min: Option<u32>,
    pub max: Option<u32>,
}

impl Framework {
    /// The framework of the targets `monikers` name, as `<TargetFramework>` writes them.
    #[must_use]
    pub fn of(monikers: &[String]) -> Self {
        let majors: Vec<Option<u32>> = monikers.iter().map(|moniker| major(moniker)).collect();
        if majors.is_empty() || majors.iter().any(Option::is_none) {
            return Self::default();
        }
        let known = majors.into_iter().flatten();
        Self { min: known.clone().min(), max: known.max() }
    }

    /// Whether the table holds every overload of a method of the frameworks it is looked at in.
    pub(super) fn overloads_settled(self) -> bool {
        self.max.is_some_and(|max| max <= SETTLED_THROUGH)
    }

    /// Whether some target has an entry that exists from .NET `since` on.
    fn has(self, since: Option<u32>) -> bool {
        since.is_none_or(|since| self.max.is_some_and(|max| max >= since))
    }

    /// Whether an entry that exists from .NET `since` on is missing in some target.
    fn varies(self, since: Option<u32>) -> bool {
        since.is_some_and(|since| self.min.is_none_or(|min| min < since))
    }
}

/// The modifier of a member that only some of the targets of the project have.
pub(super) const VARIES: &str = "varies";

/// The last .NET version whose overload sets and namespace contents the table lists in full.
const SETTLED_THROUGH: u32 = 8;

fn major(moniker: &str) -> Option<u32> {
    let moniker = moniker.trim().to_ascii_lowercase();
    let digits = |text: &str| !text.is_empty() && text.chars().all(|c| c.is_ascii_digit());
    if let Some(version) = moniker.strip_prefix("netstandard") {
        return (version == "2.0" || version.starts_with("1.")).then_some(0);
    }
    if let Some(version) = moniker.strip_prefix("netcoreapp") {
        return version.split(['.', '-']).next()?.parse().ok().filter(|major| *major >= MIN_NETCOREAPP_MAJOR);
    }
    let version = moniker.strip_prefix("net")?;
    if digits(version) {
        return Some(0);
    }
    version.split(['.', '-']).next().filter(|major| digits(major))?.parse().ok()
}

/// The library types of a framework.
#[derive(Debug, Default)]
pub(super) struct Bcl {
    pub types: BTreeMap<String, Decl>,
    pub namespaces: BTreeSet<String>,
    /// The namespaces of the shared .NET libraries: those a type not marked `external` or an `N` line names.
    pub framework_namespaces: BTreeSet<String>,
    /// The type names of the namespaces whose content the table lists in full.
    pub names: BTreeMap<String, BTreeSet<String>>,
}

/// The table, for the types `framework` has.
pub(super) fn load(framework: Framework) -> Bcl {
    parse(TABLE, framework).unwrap_or_else(|error| {
        log::error!("event=library-table-invalid reason={error}");
        Bcl::default()
    })
}

pub(super) fn parse(table: &str, framework: Framework) -> Result<Bcl, String> {
    let mut bcl = Bcl::default();
    let mut current: Option<(String, Decl)> = None;
    let mut skipping = false;
    for (number, raw) in table.lines().enumerate() {
        let fail = |what: &str| format!("line {}: {what}", number + 1);
        let line = raw.trim_end();
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("N ") {
            namespace(&mut bcl, rest, framework);
        } else if let Some(rest) = line.strip_prefix("T ") {
            finish(&mut bcl, current.take());
            let (found, since) = declaration(rest).ok_or_else(|| fail("bad type line"))?;
            skipping = !framework.has(since);
            current = (!skipping).then_some(found);
        } else if line.starts_with("  ") {
            if skipping {
                continue;
            }
            let (_, decl) = current.as_mut().ok_or_else(|| fail("member outside a type"))?;
            let interface = decl.kind == TypeKind::Interface;
            let (member, since) = member(line.trim(), interface).ok_or_else(|| fail("bad member line"))?;
            if framework.has(since) {
                let mut member = member;
                if framework.varies(since) {
                    member.mods.insert(VARIES.to_owned());
                }
                decl.parts[0].members.push(member);
            }
        } else {
            return Err(fail("unknown line"));
        }
    }
    finish(&mut bcl, current.take());
    Ok(bcl)
}

fn finish(bcl: &mut Bcl, found: Option<(String, Decl)>) {
    let Some((type_key, decl)) = found else { return };
    let external = decl.mods.contains("external");
    let mut prefix = decl.name.as_str();
    while let Some((parent, _)) = prefix.rsplit_once('.') {
        bcl.namespaces.insert(parent.to_owned());
        if !external {
            bcl.framework_namespaces.insert(parent.to_owned());
        }
        prefix = parent;
    }
    bcl.types.insert(type_key, decl);
}

fn namespace(bcl: &mut Bcl, rest: &str, framework: Framework) {
    let (name, names) = rest.split_once('=').map_or((rest, None), |(name, names)| (name, Some(names)));
    bcl.namespaces.insert(name.trim().to_owned());
    bcl.framework_namespaces.insert(name.trim().to_owned());
    if let Some(names) = names.filter(|_| framework.overloads_settled()) {
        bcl.names.insert(name.trim().to_owned(), names.split_whitespace().map(str::to_owned).collect());
    }
}

/// Splits `text` at the commas that are not inside `<>` or `()`.
fn top_level(text: &str) -> Vec<&str> {
    let (mut depth, mut start, mut found) = (0_i32, 0, Vec::new());
    for (at, c) in text.char_indices() {
        match c {
            '<' | '(' => depth += 1,
            '>' | ')' => depth -= 1,
            ',' if depth == 0 => {
                found.push(text[start..at].trim());
                start = at + 1;
            }
            _ => {}
        }
    }
    let last = text[start..].trim();
    if !last.is_empty() {
        found.push(last);
    }
    found
}

/// `Name<A,B>` as the name and the parameters.
fn generic(written: &str) -> (&str, Vec<String>) {
    match written.split_once('<') {
        Some((name, rest)) => (name, top_level(rest.trim_end_matches('>')).into_iter().map(str::to_owned).collect()),
        None => (written, Vec::new()),
    }
}

fn flags(words: &str) -> (BTreeSet<String>, Option<u32>) {
    let mut since = None;
    let mut found = BTreeSet::new();
    for word in words.split_whitespace() {
        match word.strip_prefix("since=") {
            Some(version) => since = version.parse().ok(),
            None => {
                found.insert(word.to_owned());
            }
        }
    }
    (found, since)
}

fn declaration(rest: &str) -> Option<((String, Decl), Option<u32>)> {
    let (head, bases) = rest.split_once(" : ").map_or((rest.trim_end_matches(" :"), ""), |(head, bases)| (head, bases));
    let mut words = head.split_whitespace();
    let (name, params) = generic(words.next()?);
    let kind = match words.next()? {
        "class" => TypeKind::Class,
        "struct" => TypeKind::Struct,
        "interface" => TypeKind::Interface,
        "enum" => TypeKind::Enum,
        "delegate" => TypeKind::Delegate,
        _ => return None,
    };
    let (mut mods, since) = flags(&words.collect::<Vec<_>>().join(" ").replace(['[', ']'], ""));
    let library = if mods.remove("all") { Library::Complete } else { Library::Partial };
    let bases = top_level(bases).into_iter().map(TypeExpr::from_text).collect::<Vec<_>>();
    if bases.iter().any(Option::is_none) {
        return None;
    }
    let part = Part {
        file: String::new(),
        levels: Arc::from([Level::default()]),
        outer: Vec::new(),
        type_params: params.clone(),
        bases,
        members: Vec::new(),
        attributes: Vec::new(),
        primary: Vec::new(),
        converts: false,
        conversions: Vec::new(),
        equates: false,
    };
    let type_key = key(name, params.len());
    Some(((type_key, Decl { name: name.to_owned(), arity: params.len(), kind, mods, parts: vec![part], library, bases: Vec::new() }), since))
}

fn member(line: &str, interface: bool) -> Option<(Member, Option<u32>)> {
    // The flags stand after a space; an array rank (`byte[]`) ends the line without one.
    let (body, flag_text) = match line.rsplit_once(" [") {
        Some((body, tail)) if tail.ends_with(']') => (body.trim(), tail.trim_end_matches(']')),
        _ => (line, ""),
    };
    let (mut mods, since) = flags(flag_text);
    let extension = mods.remove("ext");
    if extension {
        mods.insert("static".to_owned());
    }
    if !["protected", "private", "internal"].iter().any(|word| mods.contains(*word)) {
        mods.insert("public".to_owned());
    }
    let (kind, rest) = body.split_once(' ').unwrap_or((body, ""));
    let (signature, returns) = rest.split_once("->").map_or((rest.trim(), None), |(signature, returns)| (signature.trim(), Some(returns.trim())));
    let ty = returns.map(TypeExpr::from_text);
    if ty.as_ref().is_some_and(Option::is_none) {
        return None;
    }
    let ty = ty.flatten();
    let (head, args) = match signature.split_once('(') {
        Some((head, args)) => (head.trim(), Some(args.strip_suffix(')')?)),
        None => (signature, None),
    };
    let (name, type_params) = generic(head);
    let params = args.map_or(Some(Vec::new()), |args| top_level(args).into_iter().enumerate().map(|(at, written)| parameter(written, extension && at == 0)).collect::<Option<Vec<_>>>())?;
    let (kind, name) = match kind {
        "m" => (MemberKind::Method, name.to_owned()),
        "p" => (MemberKind::Property, name.to_owned()),
        "c" => (MemberKind::Constructor, ".ctor".to_owned()),
        _ => return None,
    };
    let bodyless = interface && kind == MemberKind::Method;
    Some((Member { kind, name, mods, ty, params, type_params, attributes: Vec::new(), bodyless, value: None }, since))
}

fn parameter(written: &str, is_this: bool) -> Option<Param> {
    let mut modifier = None;
    let mut optional = false;
    let mut rest = written.trim();
    loop {
        let (word, tail) = rest.split_once(' ').unwrap_or((rest, ""));
        match word {
            "params" => modifier = Some(ParameterModifier::Params),
            "out" => modifier = Some(ParameterModifier::Out),
            "ref" => modifier = Some(ParameterModifier::Ref),
            "in" => modifier = Some(ParameterModifier::In),
            "opt" => optional = true,
            "this" => {}
            _ => break,
        }
        rest = tail.trim();
    }
    Some(Param { name: String::new(), ty: Some(TypeExpr::from_text(rest)?), modifier, is_this, optional, attributes: Vec::new() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frameworks_are_read_from_their_monikers() {
        let of = |text: &[&str]| Framework::of(&text.iter().map(|t| (*t).to_owned()).collect::<Vec<_>>());
        assert_eq!(of(&["net8.0"]), Framework { min: Some(8), max: Some(8) });
        assert_eq!(of(&["net6.0-windows", "net48"]), Framework { min: Some(0), max: Some(6) });
        assert_eq!(of(&["netcoreapp3.1"]).min, Some(3));
        assert_eq!(of(&["netstandard2.0"]).min, Some(0));
        assert_eq!(of(&["netstandard2.1"]), Framework::default());
        assert_eq!(of(&["netcoreapp2.1"]), Framework::default());
        assert_eq!(of(&["net8.0", "weird"]), Framework::default());
        assert_eq!(of(&[]), Framework::default());
    }

    #[test]
    fn the_committed_table_is_well_formed_and_closed_under_its_own_names() {
        let bcl = parse(TABLE, Framework { min: Some(8), max: Some(8) }).expect("table");
        assert!(bcl.types.contains_key("System.String`0"));
        assert!(bcl.types.contains_key("System.Collections.Generic.List`1"));
        for (type_key, decl) in &bcl.types {
            assert_eq!(&key(&decl.name, decl.arity), type_key);
            if let Some((namespace, name)) = decl.name.rsplit_once('.').filter(|(ns, _)| bcl.names.contains_key(*ns)) {
                assert!(bcl.names[namespace].contains(name), "{type_key} is not in the names of {namespace}");
            }
        }
    }

    #[test]
    fn every_base_of_the_table_is_a_type_of_the_table() {
        let bcl = parse(TABLE, Framework { min: Some(9), max: Some(9) }).expect("table");
        for line in TABLE.lines().filter(|line| line.starts_with("T ")) {
            let Some((_, bases)) = line.split_once(" : ") else { continue };
            for base in top_level(bases) {
                let (name, params) = generic(base);
                assert!(bcl.types.contains_key(&key(name, params.len())), "{line}: the base {base} is not a type of the table");
            }
        }
    }

    #[test]
    fn an_entry_only_some_targets_have_is_marked() {
        let table = "T N.A class\n  m F() -> int\n  m G() -> int [since=6]\n";
        let mixed = parse(table, Framework { min: Some(3), max: Some(8) }).expect("table");
        let members = &mixed.types["N.A`0"].parts[0].members;
        assert!(!members[0].mods.contains(VARIES) && members[1].mods.contains(VARIES));
    }

    #[test]
    fn an_entry_after_the_targeted_framework_is_left_out() {
        let table = "T N.A class\n  m F() -> int\n  m G() -> int [since=6]\nT N.B class [since=9]\n";
        let old = parse(table, Framework { min: Some(0), max: Some(0) }).expect("table");
        assert_eq!(old.types["N.A`0"].parts[0].members.len(), 1);
        assert!(!old.types.contains_key("N.B`0"));
        let new = parse(table, Framework { min: Some(9), max: Some(9) }).expect("table");
        assert_eq!(new.types["N.A`0"].parts[0].members.len(), 2);
        assert!(new.types.contains_key("N.B`0"));
        assert_eq!(parse("junk", Framework::default()).expect_err("junk is not a line"), "line 1: unknown line");
    }
}
