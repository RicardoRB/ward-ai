use std::borrow::Cow;

pub fn own<'a>(text: &Cow<'a, str>) -> Cow<'a, str> {
    text.to_owned()
}
