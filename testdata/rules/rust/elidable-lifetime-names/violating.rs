pub struct Parser<'a>(&'a str);
pub struct Reader<'a>(&'a str);

pub fn one<'a>(input: Parser<'a>) {}

pub fn many<'a, T>(input: Parser<'a>, other: T) {}

pub fn shorter<'a>(input: Parser<'a>) -> &'a str {
    ""
}

impl<'a> Reader<'a> {
    pub fn len(&self) -> usize {
        0
    }
}

impl<'a> Iterator for Reader<'a> {
    type Item = u8;
    fn next(&mut self) -> Option<u8> {
        None
    }
}

pub trait Tag {}
impl<'a, 'b> Tag for (&'a Reader<'b>, u8) {}
