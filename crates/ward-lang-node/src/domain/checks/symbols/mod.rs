//! The checks that follow a name to what it binds: qualifiers inside their own namespace, hook
//! dependencies, Qwik's rules about `$` and `use*`, and writes that outlive an `await`.
pub mod array_sort;
pub mod atomic;
pub mod effects;
pub mod hooks;
pub mod keys;
pub mod props;
pub mod qualifier;
pub mod qwik;
mod react;
pub mod render;
mod stability;
mod tree;
