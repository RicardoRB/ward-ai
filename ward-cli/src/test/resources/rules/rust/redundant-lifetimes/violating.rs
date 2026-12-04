pub fn eternal<'a: 'static>(text: &'a str) -> &'a str {
    text
}

pub fn spelled<'a>(text: &'a str) -> &'a str
where
    'a: 'static,
{
    text
}

pub struct Holder<'a: 'static>(pub &'a str);

impl<'a: 'static> Holder<'a> {
    pub fn text(&self) -> &'a str {
        self.0
    }
}
