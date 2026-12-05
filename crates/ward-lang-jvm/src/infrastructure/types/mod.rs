//! Adapters of the Java type facts: the JDK and the classpath as a
//! [`JvmLibrary`](crate::domain::types::JvmLibrary).
mod classpath;
mod jimage;

pub use classpath::ClasspathLibrary;
pub use jimage::JdkImage;
