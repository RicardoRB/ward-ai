//! What the nullness annotations of a declaration say.

/// Whether a value may be null.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Nullness {
    /// May be null.
    Nullable,
    /// Is never null.
    NonNull,
    /// Nothing says.
    Unknown,
}

fn declared(name: &str) -> Option<Nullness> {
    match name {
        "dev.ward.kotlin.NonNull"
        | "org.jspecify.annotations.NonNull"
        | "javax.annotation.Nonnull"
        | "org.checkerframework.checker.nullness.qual.NonNull"
        | "androidx.annotation.NonNull"
        | "android.support.annotation.NonNull"
        | "org.jetbrains.annotations.NotNull"
        | "org.eclipse.jdt.annotation.NonNull"
        | "edu.umd.cs.findbugs.annotations.NonNull" => Some(Nullness::NonNull),
        "dev.ward.kotlin.Nullable"
        | "org.jspecify.annotations.Nullable"
        | "javax.annotation.Nullable"
        | "javax.annotation.CheckForNull"
        | "org.checkerframework.checker.nullness.qual.Nullable"
        | "androidx.annotation.Nullable"
        | "android.support.annotation.Nullable"
        | "org.jetbrains.annotations.Nullable"
        | "org.eclipse.jdt.annotation.Nullable"
        | "edu.umd.cs.findbugs.annotations.Nullable" => Some(Nullness::Nullable),
        _ => None,
    }
}

fn scoped(name: &str) -> Option<Nullness> {
    match name {
        "org.jspecify.annotations.NullMarked"
        | "javax.annotation.ParametersAreNonnullByDefault"
        | "org.eclipse.jdt.annotation.NonNullByDefault"
        | "org.springframework.lang.NonNullApi"
        | "org.springframework.lang.NonNullFields" => Some(Nullness::NonNull),
        "org.jspecify.annotations.NullUnmarked" => Some(Nullness::Unknown),
        _ => None,
    }
}

/// The nullness of a declaration: the first of its own annotations that says, else the first
/// enclosing scope annotation that says, else unknown.
#[must_use]
pub fn nullness_of(own: &[String], scopes: &[String]) -> Nullness {
    own.iter()
        .find_map(|name| declared(name))
        .or_else(|| scopes.iter().find_map(|name| scoped(name)))
        .unwrap_or(Nullness::Unknown)
}
