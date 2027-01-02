//! Each import checked against an ordered list of allow and disallow rules. The first rule that
//! matches decides; an import that no rule matches is not allowed. A pattern is either an exact
//! name, or a package with a trailing `.*` that admits every name below it. The check runs only on
//! files whose path matches `path`, and does nothing when there are no rules.
use crate::domain::checks::imports::import_declarations::declarations;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_engine::domain::regex::JavaRegex;

/// One rule: `allow <pattern>` or `disallow <pattern>`.
struct Rule {
    allowed: bool,
    pattern: String,
}

impl Rule {
    fn parse(entry: &str) -> Result<Self, String> {
        let written = entry.trim();
        let (keyword, pattern) = written
            .split_once(' ')
            .map_or((written, ""), |(k, p)| (k, p.trim()));
        let allowed = match keyword {
            "allow" => true,
            "disallow" => false,
            _ => {
                return Err(format!(
                    "an import control rule starts with allow or disallow: '{entry}'"
                ));
            }
        };
        if pattern.trim().is_empty() {
            return Err("an import control rule names no pattern".to_owned());
        }
        Ok(Self {
            allowed,
            pattern: pattern.to_owned(),
        })
    }

    fn matches(&self, name: &str) -> bool {
        self.pattern.strip_suffix('*').map_or_else(
            || name == self.pattern,
            |prefix| self.pattern.ends_with(".*") && name.starts_with(prefix),
        )
    }
}

/// The finder of the `import-control` check; `{value}` is the imported name.
pub fn import_control(entries: &[String], path: &str) -> Result<FindBoxed, String> {
    let rules = entries
        .iter()
        .map(|entry| Rule::parse(entry))
        .collect::<Result<Vec<_>, _>>()?;
    let path = JavaRegex::new(path).map_err(|error| error.reason().to_owned())?;
    Ok(Box::new(move |root, unit| {
        if rules.is_empty() || !path.is_match(unit.path()) {
            return Vec::new();
        }
        declarations(root)
            .into_iter()
            .filter(|import| !permitted(&rules, &import.full_name()))
            .map(|import| Hit::with(import.span, import.full_name()))
            .collect()
    }))
}

fn permitted(rules: &[Rule], name: &str) -> bool {
    rules
        .iter()
        .find(|rule| rule.matches(name))
        .is_some_and(|rule| rule.allowed)
}
