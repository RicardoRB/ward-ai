use std::hash::{BuildHasher, Hash, Hasher};

pub fn hash_one<S: BuildHasher>(s: &S, v: i32) -> u64 {
    s.hash_one(v)
}

pub fn two_values<S: BuildHasher>(s: &S, v: i32, w: i32) -> u64 {
    let mut h = s.build_hasher();
    v.hash(&mut h);
    w.hash(&mut h);
    h.finish()
}
