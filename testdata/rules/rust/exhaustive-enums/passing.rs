#[non_exhaustive]
pub enum Color {
    Red,
    Green,
}

enum Private {
    One,
}

pub(crate) enum Crate {
    One,
}

pub struct Shape;

fn text() -> &'static str {
    "pub enum Color { Red }"
}
// pub enum Color { Red }
