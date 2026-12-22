#[cfg(all(unix, not(test)))]
mod shipped {
    #[test]
    fn doubles() {
        assert_eq!(2 * 2, 4);
    }
}

#[cfg(all(any(test, unix)))]
mod sometimes {
    #[test]
    fn doubles() {
        assert_eq!(2 * 2, 4);
    }
}
