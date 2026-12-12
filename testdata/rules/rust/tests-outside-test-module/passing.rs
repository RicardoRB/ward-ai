pub fn double(value: u32) -> u32 {
    value * 2
}

#[cfg(test)]
mod tests {
    use super::double;

    #[test]
    fn doubles() {
        assert_eq!(double(2), 4);
    }

    mod nested {
        #[test]
        fn deeper() {}
    }
}

pub fn text() -> &'static str {
    // #[test] fn t() {}
    "#[test] fn t() {}"
}
