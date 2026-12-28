//! Adapters of the Java type facts: the JDK, as the project's release declares it, and the
//! classpath as a [`JvmLibrary`](crate::domain::types::JvmLibrary).
mod classpath;
mod ctsym;
mod jimage;

pub use classpath::ClasspathLibrary;
pub use ctsym::{jdk_for_release, ReleaseLibrary};
pub use jimage::JdkImage;

#[cfg(test)]
mod corpus_index_tests;
#[cfg(test)]
mod index_tests;
