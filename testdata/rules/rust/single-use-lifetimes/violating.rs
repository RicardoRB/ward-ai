pub fn name<'a>(value: &'a str) -> usize {
    value.len()
}

impl<'a> Describe for &'a Thing {}
