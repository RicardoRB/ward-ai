pub struct Holder<'a>(pub &'a str);

impl<'a> Holder<'a> {
    pub fn text(&self) -> &'a str {
        self.0
    }
}

pub fn inside_body<'a>() {
    let _text: &'a str = "";
}

pub fn only_in_bound<'a, 'b: 'a>(second: &'b str) -> &'b str {
    second
}

pub trait Source<'a> {
    fn read(&self, from: &'a str);
}

pub fn through_macro<'a>() {
    let _items: Vec<&'a str> = vec![];
}
