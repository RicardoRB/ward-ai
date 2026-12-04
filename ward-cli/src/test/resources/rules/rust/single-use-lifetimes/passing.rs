pub struct Holder<'a>(pub &'a str);

pub fn same<'a>(text: &'a str) -> &'a str {
    text
}

pub fn only_in_result<'a>() -> &'a str {
    ""
}

pub fn in_bound<'a, T: 'a>(value: T) -> T {
    value
}

pub fn in_body<'a>() {
    let _text: &'a str = "";
}

pub fn in_impl_trait<'a>(items: impl Iterator<Item = &'a str>) -> usize {
    items.count()
}

pub fn in_dyn<'a>(items: Box<dyn Iterator<Item = &'a str> + 'a>) -> usize {
    items.count()
}

pub fn in_closure_bound<'a>(call: &dyn Fn(&'a str) -> usize) -> usize {
    call("")
}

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
