//! The languages that are read together (#1406): those of one dependency resolver, and those of one
//! rule that reads other files, whose files it can then follow into each other. No file reads a file
//! of another group, so a check after an edit prepares only the groups of the edited files, and every
//! run makes the keys of a group from the files of that group alone.
use super::symbols::resolver_groups;
use crate::domain::rule::{RuleCapability, RuleDefinition};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_api::domain::port::DependencySupport;

/// The groups of the languages; a language in none is a group of its own.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Partition(Vec<BTreeSet<AnalysisLanguage>>);

impl Partition {
    /// The groups that `dependencies` and `rules` give. A run of the whole project and a check after
    /// an edit give all their rules, so both get the same groups.
    pub(super) fn of(dependencies: &[DependencySupport], rules: &[RuleDefinition]) -> Self {
        let mut groups = Self::default();
        resolver_groups(dependencies).into_iter().for_each(|(_, languages)| groups.join(languages));
        rules.iter().filter(|rule| reads_other_files(rule)).for_each(|rule| groups.join(rule.languages().iter().copied()));
        groups
    }

    /// Makes one group of the groups of `languages`.
    fn join(&mut self, languages: impl IntoIterator<Item = AnalysisLanguage>) {
        let mut joined: BTreeSet<AnalysisLanguage> = languages.into_iter().collect();
        self.0.retain(|group| {
            let apart = group.is_disjoint(&joined);
            if !apart {
                joined.extend(group.iter().copied());
            }
            apart
        });
        self.0.push(joined);
    }

    /// Every language of the groups of `languages`.
    pub(super) fn around(&self, languages: impl IntoIterator<Item = AnalysisLanguage>) -> BTreeSet<AnalysisLanguage> {
        let mut found = BTreeSet::new();
        for language in languages {
            found.insert(language);
            found.extend(self.0.iter().filter(|group| group.contains(&language)).flatten().copied());
        }
        found
    }

    /// The number of the group of each language of `languages`: equal for two languages that are
    /// read together.
    pub(super) fn numbers(&self, languages: &BTreeSet<AnalysisLanguage>) -> BTreeMap<AnalysisLanguage, usize> {
        languages
            .iter()
            .enumerate()
            .map(|(own, language)| (*language, self.0.iter().position(|group| group.contains(language)).unwrap_or(self.0.len() + own)))
            .collect()
    }
}

/// Whether `rule` makes the run read the files that a file depends on: a taint rule, or a
/// TypeScript or JavaScript rule that reads types, whose facts come from the files a file imports.
/// Other rules see those files only when one of these is in the run.
pub(super) fn reads_other_files(rule: &RuleDefinition) -> bool {
    let imported = [AnalysisLanguage::TypeScript, AnalysisLanguage::JavaScript];
    rule.capability() == RuleCapability::Taint || (rule.capability() == RuleCapability::Types && imported.iter().any(|language| rule.languages().contains(language)))
}

/// The languages whose files a check of files of `edited` reads, with the analyses of
/// `dependencies` and all the rules of the run.
#[must_use]
pub fn languages_read_with(dependencies: &[DependencySupport], rules: &[RuleDefinition], edited: impl IntoIterator<Item = AnalysisLanguage>) -> BTreeSet<AnalysisLanguage> {
    Partition::of(dependencies, rules).around(edited)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::AnalysisLanguage::{CSharp, Java, Kotlin, Python, Rust};

    #[test]
    fn groups_that_share_a_language_become_one() {
        let mut groups = Partition::default();
        groups.join([Java, Kotlin]);
        groups.join([Rust]);
        assert_eq!(groups.around([Kotlin]), BTreeSet::from([Java, Kotlin]));
        assert_eq!(groups.around([CSharp]), BTreeSet::from([CSharp]));
        groups.join([Python, Java]);
        assert_eq!(groups.around([Python]), BTreeSet::from([Java, Kotlin, Python]));
        let numbers = groups.numbers(&BTreeSet::from([Java, Kotlin, Python, Rust, CSharp]));
        assert_eq!(numbers[&Java], numbers[&Python]);
        assert_eq!(numbers.values().collect::<BTreeSet<_>>().len(), 3);
    }
}
