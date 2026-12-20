fn first(items: Vec<u32>) -> Option<u32> {
    items.into_iter().next().map(|x| x + 1)
}

fn small(items: Vec<u32>) -> Option<u32> {
    items.into_iter().find_map(|x| if x < 3 { Some(x) } else { None })
}

fn text() -> &'static str {
    ".find_map(|x| Some(x))"
}
// .find_map(|x| Some(x))

fn parse(text: &str) -> Option<u32> {
    text.parse().ok()
}

fn first_number(lines: Vec<&str>) -> Option<u32> {
    lines.into_iter().find_map(|line| Some(parse(line)?))
}
