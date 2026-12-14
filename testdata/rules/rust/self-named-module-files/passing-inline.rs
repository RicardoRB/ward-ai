mod helpers {
    pub fn count(input: &str) -> usize {
        input.len()
    }
}

#[path = "other/lexer.rs"]
mod lexer;
