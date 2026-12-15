pub fn pick<'a>(left: &'a str, right: &'a str) -> &'a str {
    if left.len() > right.len() { left } else { right }
}

pub fn elided(items: &[u32]) -> &u32 {
    &items[0]
}

pub fn bounded<'a, T: 'a>(item: &'a T) -> &'a T {
    item
}

pub struct Parser<'a> {
    source: &'a str,
}

pub fn inside<'a>(parser: &Parser<'a>) -> &'a str {
    parser.source
}

pub fn text<'a>(_unused: &'a str) -> &'static str {
    "fn f<'a>(x: &'a str) -> &'a str"
}
// fn f<'a>(x: &'a str) -> &'a str

struct Holder<'a> {
    text: &'a str,
}

fn text_of<'p>(holder: &'p Holder<'_>) -> &'p str {
    holder.text
}

struct Access<'a> {
    node: &'a str,
}

pub fn access<'a>(node: &'a str) -> Access<'a> {
    Access { node }
}

pub fn lifetime_of_a_path<'a>(items: &'a [u32]) -> Parser<'a> {
    Parser { source: "" }
}
