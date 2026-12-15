pub struct Reader {
    tokens: Vec<char>,
    at: usize,
}

impl Reader {
    fn expect(&mut self, wanted: char) -> Result<(), String> {
        if self.tokens.get(self.at) == Some(&wanted) {
            self.at += 1;
            Ok(())
        } else {
            Err(format!("expected {wanted}"))
        }
    }

    pub fn pair(&mut self) -> Result<(), String> {
        self.expect('(')?;
        self.expect(')')
    }
}
