use std::hash::{BuildHasher, Hash, Hasher};

pub fn first<S: BuildHasher>(s: &S, v: i32) -> u64 {
    let mut h = s.build_hasher();
    v.hash(&mut h);
    h.finish()
}
