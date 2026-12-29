//! Compiled patterns that equal patterns share. The rules of a run repeat a few hundred patterns,
//! and each compiled one holds its program (#1395).

use super::{JavaRegex, RegexError};
use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

/// The patterns compiled for the holder of this: a copy of one shares its program and keeps its own
/// search memory.
#[derive(Debug, Default)]
pub struct Patterns(Mutex<HashMap<String, JavaRegex>>);

impl Patterns {
    /// `pattern` compiled, once for all who ask for it here.
    ///
    /// # Errors
    /// Fails as [`JavaRegex::new`] does; a pattern that fails is not kept, so each ask reports it.
    pub fn compiled(&self, pattern: &str) -> Result<JavaRegex, RegexError> {
        // the map is changed by one insert, so a holder that panicked leaves it whole
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(found) = held.get(pattern) {
            return Ok(found.clone());
        }
        let regex = JavaRegex::new(pattern)?;
        held.insert(pattern.to_owned(), regex.clone());
        Ok(regex)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_equal_pattern_matches_the_same_and_one_that_fails_reports_it_every_time() {
        let patterns = Patterns::default();
        let (first, again) = (patterns.compiled("a+b").expect("pattern"), patterns.compiled("a+b").expect("pattern"));
        for text in ["aab", "xaby", "b"] {
            assert_eq!((first.is_whole_match(text), first.captures(text).is_some()), (again.is_whole_match(text), again.captures(text).is_some()), "{text}");
        }
        assert_eq!(patterns.compiled("(").map(|_| ()).map_err(|error| error.to_string()), JavaRegex::new("(").map(|_| ()).map_err(|error| error.to_string()));
        assert!(patterns.compiled("(").is_err());
    }
}
