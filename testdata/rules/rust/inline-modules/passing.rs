mod helpers;

// mod helpers { }
pub fn described() -> &'static str {
    "mod helpers { }"
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {}
}

#[cfg(all(test, unix))]
mod unix_tests {
    pub fn helper() {}
}

#[cfg(all(test, not(loom), not(miri)))]
mod guarded_tests {
    pub fn helper() {}
}

#[cfg(test)]
mod nested_tests {
    mod helpers_of_tests {
        pub fn helper() {}
    }
}
