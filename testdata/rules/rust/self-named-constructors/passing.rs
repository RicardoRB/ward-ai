pub struct Parser;

impl Parser {
    pub fn new() -> Self {
        Parser
    }

    pub fn parser(&self) -> u32 {
        1
    }

    fn private() -> Self {
        Parser
    }
}

pub fn parser() -> Parser {
    Parser
}

pub fn text() -> &'static str {
    // pub fn parser() -> Self
    "pub fn parser() -> Self"
}
