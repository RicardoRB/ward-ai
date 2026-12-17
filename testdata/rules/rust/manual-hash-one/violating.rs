use std::collections::hash_map::DefaultHasher;
use std::hash::{BuildHasher, Hash, Hasher};

fn digest(value: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

fn keyed(value: &str, build: impl BuildHasher) -> u64 {
    let mut state = build.build_hasher();
    value.hash(&mut state);
    let code = state.finish();
    code + 1
}
