//! The Swift inventory: `Package.resolved` for the pins, `Package.swift` or the Xcode project for
//! what the project declares.

mod locations;
mod manifest;
mod resolved;
mod source;

pub use source::SwiftDependencySource;
