mod helpers;

#[cfg(test)]
mod tests {
    #[test]
    fn works() {}
}

// mod helpers { }
pub fn described() -> &'static str {
    "mod helpers { }"
}

#[cfg(all(test, unix))]
mod unix_tests {
    pub fn helper() {}
}

#[cfg(all(test, not(loom), not(miri)))]
mod guarded_tests {
    pub fn helper() {}
}
