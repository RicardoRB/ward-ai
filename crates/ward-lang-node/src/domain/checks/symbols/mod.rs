//! The checks that follow a name to what it binds: qualifiers inside their own namespace, hook
//! dependencies, Qwik's rules about `$` and `use*`, and writes that outlive an `await`.
pub mod atomic;
pub mod hooks;
pub mod qualifier;
pub mod qwik;
mod stability;
mod tree;
