pub fn shorter<'a, 'b: 'a>(long: &'b str, short: &'a str) -> &'a str {
    if long.is_empty() { short } else { long }
}

pub fn fixed(text: &'static str) -> &'static str {
    text
}

pub struct Holder<'a>(pub &'a str);

impl<'a> Holder<'a> {
    pub fn text(&self) -> &'a str {
        self.0
    }
}

pub fn through_where<'a, 'b>(left: &'a str, right: &'b str) -> usize
where
    'b: 'a,
{
    left.len() + right.len()
}
