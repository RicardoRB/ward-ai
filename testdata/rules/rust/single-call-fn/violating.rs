pub fn run(input: &str) -> usize {
    inner(input) + 1
}

fn inner(input: &str) -> usize {
    input.len()
}

pub fn pair(input: &str) -> usize {
    nested(input)
}

fn nested(input: &str) -> usize {
    fn deepest(value: usize) -> usize {
        value * 2
    }
    deepest(input.len())
}

mod parts {
    pub fn all(input: &str) -> usize {
        helper(input)
    }

    #[inline]
    fn helper(input: &str) -> usize {
        input.len()
    }
}
