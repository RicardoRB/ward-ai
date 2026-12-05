//! The in-process gates. The rule engine, the Python checks and the formatter plug in here; until
//! they exist every native gate reports itself as not available, never as passed.

mod unavailable;

pub use unavailable::UnavailableNativeGates;
