#[cfg(all(test, unix))]
mod unix_tests {
    #[test]
    fn doubles() {
        assert_eq!(2 * 2, 4);
    }
}

#[cfg(all(feature = "slow", test))]
mod slow_tests {
    #[test]
    fn doubles() {
        assert_eq!(2 * 2, 4);
    }
}
