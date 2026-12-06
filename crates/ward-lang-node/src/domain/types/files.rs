//! The files the type facts read declarations from: the project's own, the `.d.ts` files of its
//! packages and the library of the installed `typescript` package.

/// Reads files of a project by their path from its root, as 0.12.x `DeclarationFiles` does; a path
/// outside the project reads as missing.
pub trait DeclarationFiles: Send + Sync {
    /// The text of the file at `path`.
    fn read(&self, path: &str) -> Option<String>;

    /// Whether `path` is a file.
    fn exists(&self, path: &str) -> bool;

    /// The names in `directory`, sorted.
    fn list(&self, directory: &str) -> Vec<String>;

    /// A hash of the manifest and declaration files of the package at `directory`, which changes
    /// when the package does; none when it cannot be read.
    fn package_hash(&self, directory: &str) -> Option<String>;
}

/// Keeps the declarations of package files between runs, by a key that holds the package's hash.
pub trait DeclarationCache: Send + Sync {
    /// The bytes stored under `key`.
    fn load(&self, key: &str) -> Option<Vec<u8>>;

    /// Stores `bytes` under `key`.
    fn store(&self, key: &str, bytes: &[u8]);
}
