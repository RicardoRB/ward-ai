//! Biome 2.5.15's ARIA role data, read from the text of the mirrored tables: each role with its
//! classes and attributes, the attributes and their values, the event handlers, the element
//! concepts of the roles, and the ordered implicit roles of the HTML elements. The text is parsed
//! here without I/O; the application layer gives it.
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use super::condition::pair;
pub use super::condition::{Condition, ElementFacts};

const ROLE_COLUMNS: usize = 11;
const IMPLICIT_COLUMNS: usize = 3;
const ATTRIBUTE_COLUMNS: usize = 5;
const HANDLER_COLUMNS: usize = 2;
const SEMANTIC_COLUMNS: usize = 4;
const HEADERS: [&str; 5] = ["role\t", "element\t", "attribute\t", "group\t", "#"];

/// A table row that cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableError(String);

impl TableError {
    /// An error with this reason.
    #[must_use]
    pub const fn new(reason: String) -> Self {
        Self(reason)
    }
}

impl fmt::Display for TableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for TableError {}

/// The text of each mirrored table file.
#[derive(Debug, Clone, Copy)]
pub struct TableText<'a> {
    /// `aria-roles.tsv`.
    pub roles: &'a str,
    /// `aria-implicit-roles.tsv`.
    pub implicit: &'a str,
    /// `aria-attributes.tsv`.
    pub attributes: &'a str,
    /// `aria-event-handlers.tsv`.
    pub handlers: &'a str,
    /// `aria-role-elements.tsv`.
    pub semantic: &'a str,
}

/// One role's classes and attributes, as Biome's generated data has them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoleRow {
    /// The role name.
    pub name: String,
    /// Whether the role is abstract.
    pub is_abstract: bool,
    /// The roles it derives from.
    pub superclasses: BTreeSet<String>,
    /// Whether the role is interactive.
    pub interactive: bool,
    /// Whether the role is non-interactive.
    pub non_interactive: bool,
    /// Whether the role is presentational.
    pub presentational: bool,
    /// Whether the role is composite.
    pub composite: bool,
    /// The attributes the role supports.
    pub supported: BTreeSet<String>,
    /// The attributes the role requires.
    pub required: BTreeSet<String>,
    /// The attributes the role prohibits.
    pub prohibited: BTreeSet<String>,
    /// The attributes the role deprecates.
    pub deprecated: BTreeSet<String>,
}

/// One attribute: its value type, and the token values a token attribute accepts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributeRow {
    /// The attribute name.
    pub name: String,
    /// The value type, such as `true/false` or `token list`.
    pub value_type: String,
    /// The tokens a token or token-list attribute accepts.
    pub values: BTreeSet<String>,
}

/// An HTML element a role maps to, and the static attributes it must have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElementConcept {
    /// The element name.
    pub element: String,
    /// The static value each attribute must have.
    pub attributes: BTreeMap<String, String>,
}

/// One implicit-role row: the element, the condition, and the role (empty for none).
#[derive(Debug, Clone, PartialEq, Eq)]
struct ImplicitRow {
    element: String,
    condition: Condition,
    role: String,
}

/// The ARIA role table: the roles, attributes, handlers, element concepts and implicit roles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AriaRoleTable {
    roles: BTreeMap<String, RoleRow>,
    implicit: Vec<ImplicitRow>,
    attributes: BTreeMap<String, AttributeRow>,
    handlers: BTreeMap<String, BTreeSet<String>>,
    semantic: BTreeMap<String, Vec<ElementConcept>>,
}

impl AriaRoleTable {
    /// Parses the text of the five tables; comment lines, blank lines and headers are skipped.
    ///
    /// # Errors
    /// Fails when a row has the wrong number of columns or a value cannot be read.
    pub fn parse(text: TableText<'_>) -> Result<Self, TableError> {
        Ok(Self {
            roles: parse_roles(text.roles)?,
            implicit: parse_implicit(text.implicit)?,
            attributes: parse_attributes(text.attributes)?,
            handlers: parse_handlers(text.handlers)?,
            semantic: parse_semantic(text.semantic)?,
        })
    }

    /// The HTML elements of a role, base and related, with the attributes each one needs.
    #[must_use]
    pub fn semantic_elements(&self, role: &str) -> &[ElementConcept] {
        self.semantic.get(role).map_or(&[], Vec::as_slice)
    }

    /// Whether the attribute is an event handler of one of the groups, as Biome's matches does.
    #[must_use]
    pub fn is_handler(&self, groups: &[&str], attribute: &str) -> bool {
        let lower = attribute.to_lowercase();
        let event = lower.strip_prefix("on").unwrap_or(&lower);
        groups.iter().any(|group| {
            self.handlers
                .get(*group)
                .is_some_and(|events| events.contains(event))
        })
    }

    /// The global attributes: the supported attributes of the abstract `roletype`.
    #[must_use]
    pub fn global_attributes(&self) -> BTreeSet<String> {
        self.role("roletype")
            .map(|row| row.supported.clone())
            .unwrap_or_default()
    }

    /// The first token that names a concrete role, as Biome's `from_roles` reads it.
    #[must_use]
    pub fn first_concrete<'t>(&self, tokens: &'t [String]) -> Option<&'t str> {
        tokens
            .iter()
            .map(String::as_str)
            .find(|token| self.is_concrete(token))
    }

    /// Whether the first concrete token names a non-interactive role.
    #[must_use]
    pub fn non_interactive_role(&self, tokens: &[String]) -> bool {
        self.first_concrete(tokens)
            .and_then(|name| self.role(name))
            .is_some_and(|row| row.non_interactive)
    }

    /// Whether the first concrete token names an interactive role.
    #[must_use]
    pub fn interactive_role(&self, tokens: &[String]) -> bool {
        self.first_concrete(tokens)
            .and_then(|name| self.role(name))
            .is_some_and(|row| row.interactive)
    }

    /// The attribute row by name, if the table has the attribute.
    #[must_use]
    pub fn attribute(&self, name: &str) -> Option<&AttributeRow> {
        self.attributes.get(name)
    }

    /// Whether the name is a concrete (non-abstract) role of the table.
    #[must_use]
    pub fn is_concrete(&self, name: &str) -> bool {
        self.roles.get(name).is_some_and(|row| !row.is_abstract)
    }

    /// The role row by name, if the table has it.
    #[must_use]
    pub fn role(&self, name: &str) -> Option<&RoleRow> {
        self.roles.get(name)
    }

    /// The implicit role of an element, as Biome's `get_implicit_role`: the first row for the
    /// element whose condition holds; `None` when the element has no implicit role.
    #[must_use]
    pub fn implicit_role(&self, element: &str, facts: &ElementFacts) -> Option<&str> {
        self.implicit
            .iter()
            .filter(|row| row.element == element)
            .find(|row| row.condition.holds(facts))
            .map(|row| row.role.as_str())
            .filter(|role| !role.is_empty())
    }
}

fn data(text: &str) -> impl Iterator<Item = &str> {
    text.lines().filter(|line| {
        !line.trim().is_empty() && !HEADERS.iter().any(|header| line.starts_with(header))
    })
}

fn columns(line: &str, expected: usize) -> Result<Vec<&str>, TableError> {
    let found: Vec<&str> = line.split('\t').collect();
    if found.len() == expected {
        Ok(found)
    } else {
        Err(TableError(format!("{expected} columns expected: {line}")))
    }
}

fn rows(text: &str, expected: usize) -> Result<Vec<Vec<&str>>, TableError> {
    data(text).map(|line| columns(line, expected)).collect()
}

fn words(text: &str) -> BTreeSet<String> {
    text.split(' ')
        .filter(|word| !word.trim().is_empty())
        .map(str::to_owned)
        .collect()
}

fn flag(text: &str) -> bool {
    text.eq_ignore_ascii_case("true")
}

fn parse_roles(text: &str) -> Result<BTreeMap<String, RoleRow>, TableError> {
    let mut roles = BTreeMap::new();
    for c in rows(text, ROLE_COLUMNS)? {
        let row = RoleRow {
            name: c[0].to_owned(),
            is_abstract: flag(c[1]),
            superclasses: words(c[2]),
            interactive: flag(c[3]),
            non_interactive: flag(c[4]),
            presentational: flag(c[5]),
            composite: flag(c[6]),
            supported: words(c[7]),
            required: words(c[8]),
            prohibited: words(c[9]),
            deprecated: words(c[10]),
        };
        roles.entry(row.name.clone()).or_insert(row);
    }
    Ok(roles)
}

fn parse_implicit(text: &str) -> Result<Vec<ImplicitRow>, TableError> {
    rows(text, IMPLICIT_COLUMNS)?
        .into_iter()
        .map(|c| {
            Ok(ImplicitRow {
                element: c[0].to_owned(),
                condition: Condition::parse(c[1])?,
                role: if c[2] == "-" { "" } else { c[2] }.to_owned(),
            })
        })
        .collect()
}

fn parse_attributes(text: &str) -> Result<BTreeMap<String, AttributeRow>, TableError> {
    let mut attributes = BTreeMap::new();
    for c in rows(text, ATTRIBUTE_COLUMNS)? {
        let row = AttributeRow {
            name: c[0].to_owned(),
            value_type: c[2].to_owned(),
            values: words(c[3]),
        };
        attributes.entry(row.name.clone()).or_insert(row);
    }
    Ok(attributes)
}

fn parse_handlers(text: &str) -> Result<BTreeMap<String, BTreeSet<String>>, TableError> {
    let mut handlers: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for c in rows(text, HANDLER_COLUMNS)? {
        handlers
            .entry(c[0].to_owned())
            .or_default()
            .insert(c[1].to_owned());
    }
    Ok(handlers)
}

fn parse_semantic(text: &str) -> Result<BTreeMap<String, Vec<ElementConcept>>, TableError> {
    let mut semantic: BTreeMap<String, Vec<ElementConcept>> = BTreeMap::new();
    for c in rows(text, SEMANTIC_COLUMNS)? {
        let concept = ElementConcept {
            element: c[2].to_owned(),
            attributes: concept_attributes(c[3])?,
        };
        semantic.entry(c[0].to_owned()).or_default().push(concept);
    }
    Ok(semantic)
}

fn concept_attributes(text: &str) -> Result<BTreeMap<String, String>, TableError> {
    text.split(' ')
        .filter(|item| !item.trim().is_empty())
        .map(pair)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROLES: &str = "# comment\nrole\tabstract\tsuperclasses\tinteractive\tnonInteractive\t\
presentational\tcomposite\tsupported\trequired\tprohibited\tdeprecated\n\
roletype\ttrue\t\tfalse\tfalse\tfalse\tfalse\taria-label aria-hidden\t\t\t\n\
button\tfalse\tcommand\ttrue\tfalse\tfalse\tfalse\taria-pressed\t\t\t\n\
article\tfalse\tdocument\tfalse\ttrue\tfalse\tfalse\t\t\t\t\n\
slider\tfalse\tinput\ttrue\tfalse\tfalse\tfalse\taria-valuenow\taria-valuenow\t\t\n";
    const IMPLICIT: &str = "element\tcondition\trole\n\
a\thas:href\tlink\na\t-\tgeneric\nimg\talt-blank\tpresentation\nimg\t-\timg\n\
select\tselect-single\tcombobox\nselect\t-\tlistbox\n\
input\teq:type=button\tbutton\ninput\teqany:type=text|search\ttextbox\ndiv\t-\t-\n";
    const ATTRIBUTES: &str = "attribute\ttype\tvalueType\tvalues\tdeprecated\n\
aria-hidden\tstate\ttrue/false/undefined\t\tfalse\n\
aria-sort\tproperty\ttoken\tascending descending none other\tfalse\n";
    const HANDLERS: &str = "group\tevent\nmouse\tclick\nkeyboard\tkeydown\n";
    const SEMANTIC: &str = "role\tkind\telement\tattributes\nbutton\tbase\tbutton\t\n\
button\trelated\tinput\ttype=button\n";

    fn table() -> AriaRoleTable {
        AriaRoleTable::parse(TableText {
            roles: ROLES,
            implicit: IMPLICIT,
            attributes: ATTRIBUTES,
            handlers: HANDLERS,
            semantic: SEMANTIC,
        })
        .expect("the sample tables parse")
    }

    fn facts(present: &[&str], literals: &[(&str, &str)]) -> ElementFacts {
        ElementFacts {
            present: present.iter().map(|name| (*name).to_owned()).collect(),
            literals: literals
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .collect(),
        }
    }

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| (*item).to_owned()).collect()
    }

    #[test]
    fn roles_are_read_with_their_classes_and_attributes() {
        let table = table();
        assert!(!table.is_concrete("roletype"));
        assert!(table.is_concrete("button"));
        assert!(table.interactive_role(&strings(&["unknown", "button"])));
        assert!(table.non_interactive_role(&strings(&["article"])));
        assert_eq!(
            table.first_concrete(&strings(&["x", "slider"])),
            Some("slider")
        );
        assert!(
            table
                .role("slider")
                .is_some_and(|row| row.required.contains("aria-valuenow"))
        );
        assert!(table.global_attributes().contains("aria-hidden"));
    }

    #[test]
    fn the_first_implicit_row_whose_condition_holds_wins() {
        let table = table();
        assert_eq!(
            table.implicit_role("a", &facts(&["href"], &[])),
            Some("link")
        );
        assert_eq!(table.implicit_role("a", &facts(&[], &[])), Some("generic"));
        let blank = facts(&["alt"], &[("alt", " ")]);
        assert_eq!(table.implicit_role("img", &blank), Some("presentation"));
        let multiple = facts(&["multiple"], &[]);
        assert_eq!(table.implicit_role("select", &multiple), Some("listbox"));
        let small = facts(&["size"], &[("size", "1")]);
        assert_eq!(table.implicit_role("select", &small), Some("combobox"));
        let search = facts(&["type"], &[("type", "search")]);
        assert_eq!(table.implicit_role("input", &search), Some("textbox"));
        assert_eq!(table.implicit_role("div", &facts(&[], &[])), None);
    }

    #[test]
    fn attributes_handlers_and_concepts_are_read() {
        let table = table();
        assert!(
            table
                .attribute("aria-sort")
                .is_some_and(|row| row.values.contains("none"))
        );
        assert!(table.is_handler(&["mouse"], "onClick"));
        assert!(!table.is_handler(&["focus"], "onClick"));
        let concepts = table.semantic_elements("button");
        assert_eq!(concepts.len(), 2);
        assert_eq!(
            concepts[1].attributes.get("type").map(String::as_str),
            Some("button")
        );
    }

    #[test]
    fn a_row_with_the_wrong_number_of_columns_is_refused() {
        let broken = TableText {
            roles: "button\tfalse\n",
            implicit: "",
            attributes: "",
            handlers: "",
            semantic: "",
        };
        assert!(AriaRoleTable::parse(broken).is_err());
        assert!(Condition::parse("unknown").is_err());
    }
}
