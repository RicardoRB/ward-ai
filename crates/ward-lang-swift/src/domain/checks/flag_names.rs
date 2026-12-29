//! The type of a plain name: what the declaration that gives it writes or creates.
use super::flag_callers::{Index, enclosing_type};
use super::flag_facts::{Frame, Says};
use super::flag_types::agreed;

impl Index<'_> {
    /// The type of the plain name `name`: what the calling function declares, else the property of
    /// its type, else the global constant or variable.
    pub(super) fn named(&self, name: &str, above: &[&Frame], depth: usize) -> Option<String> {
        // A name may be declared by way of itself: only following one counts.
        let depth = depth.checked_sub(1)?;
        if name == "$0" {
            return self.element(above, depth);
        }
        let scope = above.iter().rev().find_map(|frame| match frame {
            Frame::Scope(scope) => self.scopes.get(*scope),
            _ => None,
        });
        if let Some(said) = scope.and_then(|scope| scope.get(name)) {
            return self.agreed_on(said, above, depth);
        }
        if let Some(owner) = enclosing_type(above)
            && let Some(of_property) = self.property(owner, name, depth)
        {
            return Some(of_property);
        }
        self.agreed_on(self.globals.get(name)?.iter().copied(), &[], depth)
    }

    /// The one type that all the declarations of a name say.
    pub(super) fn agreed_on<'s>(&self, said: impl IntoIterator<Item = &'s Says>, above: &[&Frame], depth: usize) -> Option<String> {
        agreed(&said.into_iter().map(|says| self.says(says, above, depth)).collect::<Vec<_>>())
    }

    fn says(&self, says: &Says, above: &[&Frame], depth: usize) -> Option<String> {
        match says {
            Says::Nothing => None,
            Says::Written(written) => Some(written.clone()),
            Says::Element(path) => {
                let around: Vec<&Frame> = above.iter().copied().chain(path).collect();
                self.element(&around, depth)
            }
            Says::Value(value) => self.type_of(value, above, depth),
        }
    }

    /// The element type of the array whose per-element method takes the closure that holds `above`.
    pub(super) fn element(&self, above: &[&Frame], depth: usize) -> Option<String> {
        let at = above.iter().rposition(|frame| matches!(frame, Frame::Closure))?;
        let receiver = above[..at].iter().rev().find_map(|frame| match frame {
            Frame::Postfix(receiver) => Some(receiver.as_deref()),
            _ => None,
        })??;
        let array = self.type_of(receiver, above.get(..at)?, depth)?;
        Some(array.strip_prefix('[')?.strip_suffix(']')?.trim_end_matches(['?', '!']).to_owned())
    }
}
