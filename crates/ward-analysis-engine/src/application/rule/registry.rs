//! The declarative checks of every provider, found by name.
use super::body::{BodyError, RuleBody};
use crate::domain::check::{ModifierTable, ProjectCheck, RuleCheck};
use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

/// A check as a factory builds it: per unit, or over the whole project.
pub enum BuiltCheck {
    /// Runs over the tree of each unit.
    Unit(Box<dyn RuleCheck>),
    /// Runs once over the trees of every file.
    Project(Box<dyn ProjectCheck>),
}

type Build = dyn Fn(&RuleBody, &ModifierTable) -> Result<BuiltCheck, BodyError> + Send + Sync;

/// Builds one named check from the parameters of a rule body.
#[derive(Clone)]
pub struct CheckFactory(Arc<Build>);

impl CheckFactory {
    /// A factory that calls `build`.
    pub fn new(
        build: impl Fn(&RuleBody) -> Result<BuiltCheck, BodyError> + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(move |body, _| build(body)))
    }

    /// A factory whose check reads modifier names through the table of the rule's language.
    pub fn with_modifiers(
        build: impl Fn(&RuleBody, &ModifierTable) -> Result<BuiltCheck, BodyError>
            + Send
            + Sync
            + 'static,
    ) -> Self {
        Self(Arc::new(build))
    }

    /// The check that `body` describes, with no modifier table.
    ///
    /// # Errors
    /// Fails when a parameter is missing or unusable.
    pub fn create(&self, body: &RuleBody) -> Result<BuiltCheck, BodyError> {
        self.create_with(body, &ModifierTable::none())
    }

    /// The check that `body` describes, reading modifiers through `table`.
    ///
    /// # Errors
    /// Fails when a parameter is missing or unusable.
    pub fn create_with(
        &self,
        body: &RuleBody,
        table: &ModifierTable,
    ) -> Result<BuiltCheck, BodyError> {
        (self.0)(body, table)
    }
}

/// Contributes the declarative checks of one language module. Each name must be registered by
/// exactly one provider.
pub trait CheckProvider {
    /// The name of the provider, which a clash names.
    fn name(&self) -> &str;

    /// The factories of this provider's checks, by the `check` name of a rule body.
    fn checks(&self) -> BTreeMap<String, CheckFactory>;
}

/// Two providers, or two maps of one provider, registered one check name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryError(String);

impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for RegistryError {}

/// The declarative checks of every provider, found by name.
#[derive(Clone, Default)]
pub struct CheckRegistry {
    factories: BTreeMap<String, CheckFactory>,
}

impl CheckRegistry {
    /// A registry with no check.
    #[must_use]
    pub fn empty() -> Self {
        Self::default()
    }

    /// Joins the checks of `providers`.
    ///
    /// # Errors
    /// Fails, naming the check and both providers, when two providers register the same name.
    pub fn new(providers: Vec<Box<dyn CheckProvider>>) -> Result<Self, RegistryError> {
        let mut owners: BTreeMap<String, String> = BTreeMap::new();
        let mut factories = BTreeMap::new();
        for provider in &providers {
            for (name, factory) in provider.checks() {
                if let Some(previous) = owners.insert(name.clone(), provider.name().to_owned()) {
                    return Err(RegistryError(format!(
                        "check '{name}' is registered by both {previous} and {}",
                        provider.name()
                    )));
                }
                factories.insert(name, factory);
            }
        }
        log::debug!(
            "event=check-registry checks={} providers={}",
            factories.len(),
            providers.len()
        );
        Ok(Self { factories })
    }

    /// Joins check maps of one provider.
    ///
    /// # Errors
    /// Fails, naming the check, when two maps hold the same name.
    pub fn union(
        parts: Vec<BTreeMap<String, CheckFactory>>,
    ) -> Result<BTreeMap<String, CheckFactory>, RegistryError> {
        let mut all = BTreeMap::new();
        for (name, factory) in parts.into_iter().flatten() {
            if all.insert(name.clone(), factory).is_some() {
                return Err(RegistryError(format!("check '{name}' is registered twice")));
            }
        }
        Ok(all)
    }

    /// The factory of the check named `name`.
    #[must_use]
    pub fn find(&self, name: &str) -> Option<&CheckFactory> {
        self.factories.get(name)
    }

    /// The names of all registered checks, sorted.
    #[must_use]
    pub fn names(&self) -> Vec<&str> {
        self.factories.keys().map(String::as_str).collect()
    }
}
