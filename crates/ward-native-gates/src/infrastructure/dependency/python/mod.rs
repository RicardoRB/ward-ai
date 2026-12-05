//! The Python inventory: pinned requirements for pip, `uv.lock` and `poetry.lock` for the others.

mod lock;
mod manifest;
mod names;
mod pip;
mod poetry;
mod requirements;
mod source;
mod uv;
mod workspace;

pub use source::PythonDependencySource;
