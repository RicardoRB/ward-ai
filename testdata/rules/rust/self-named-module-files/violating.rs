mod lexer;
mod tokens;

pub fn parse(input: &str) -> usize {
    lexer::count(input)
}
