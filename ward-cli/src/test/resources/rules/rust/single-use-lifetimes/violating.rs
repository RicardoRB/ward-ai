pub struct Holder<'a>(pub &'a str);

pub fn length<'a>(text: &'a str) -> usize {
    text.len()
}

pub fn elided_result<'a>(text: &'a str) -> &str {
    text
}

pub fn listed<'a>(texts: Vec<&'a str>) -> usize {
    texts.len()
}

impl<'a> Holder<'a> {
    pub fn size(&self) -> usize {
        self.0.len()
    }
}

pub fn both<'a, 'b>(left: &'a str, right: &'b str) -> usize {
    left.len() + right.len()
}
