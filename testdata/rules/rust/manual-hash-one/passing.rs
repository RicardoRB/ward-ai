use std::collections::hash_map::DefaultHasher;
use std::hash::{BuildHasher, Hash, Hasher};

fn digest(value: &str, other: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    other.hash(&mut hasher);
    hasher.finish()
}

fn keyed(value: &str, build: impl BuildHasher) -> u64 {
    build.hash_one(value)
}

fn show() -> &'static str {
    // let mut hasher = DefaultHasher::new(); value.hash(&mut hasher); hasher.finish()
    "let mut hasher = DefaultHasher::new(); value.hash(&mut hasher); hasher.finish()"
}
