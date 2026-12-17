pub struct Parser<'a>(&'a str);
pub struct Reader<'a>(&'a str);

pub fn already<'a>(input: Parser<'_>) {}

pub fn named_twice<'a>(input: Parser<'a>, other: Parser<'a>) {}

pub fn two_inputs<'a>(input: Parser<'a>, other: &str) -> Parser<'a> {
    input
}

pub fn used_in_body<'a>(input: Parser<'a>) {
    let kept: Parser<'a> = input;
}

pub fn on_a_reference<'a>(input: &'a str) {}

pub fn bounded<'a, 'b: 'a>(input: Parser<'b>) {}

impl Reader<'_> {
    pub fn through_self<'a>(&self, input: Parser<'a>) -> Parser<'a> {
        input
    }
}

impl<'a> Reader<'a> {
    pub fn text(&self) -> &'a str {
        self.0
    }
}

impl<'a> From<&'a str> for Reader<'a> {
    fn from(text: &'a str) -> Self {
        Reader(text)
    }
}

impl Reader<'_> {
    pub fn size(&self) -> usize {
        0
    }
}
