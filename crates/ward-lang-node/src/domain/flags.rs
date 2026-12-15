//! A set of on/off options, one bit each, in place of a struct of booleans.

/// The options that are switched on; each option is one bit that its owner names.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Flags(u16);

impl Flags {
    /// Whether the option `flag` is on.
    #[must_use]
    pub const fn has(self, flag: u16) -> bool {
        self.0 & flag != 0
    }

    /// The options read from `options`, each given as its key, its bit and its default, with
    /// `read` giving the value of a key.
    ///
    /// # Errors
    /// The error of the first `read` that fails.
    pub fn read<E>(
        options: &[(&str, u16, bool)],
        mut read: impl FnMut(&str, bool) -> Result<bool, E>,
    ) -> Result<Self, E> {
        let mut bits = 0;
        for (key, flag, default) in options {
            if read(key, *default)? {
                bits |= flag;
            }
        }
        Ok(Self(bits))
    }
}
