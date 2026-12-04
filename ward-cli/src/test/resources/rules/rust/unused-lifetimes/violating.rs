pub struct Holder<'a>(pub &'a str);

pub fn nothing<'a>() {}

impl<'a> Holder<'static> {
    pub fn fresh() {}
}

pub fn pair<'a, 'b>(first: &'a str) -> &'a str {
    first
}
