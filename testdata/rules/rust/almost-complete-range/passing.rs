fn lower() -> std::ops::RangeInclusive<char> {
    'a'..='z'
}

fn partial() -> std::ops::Range<char> {
    'a'..'y'
}

fn numbers() -> std::ops::Range<u32> {
    0..9
}

fn text() -> &'static str {
    "'a'..'z'"
}
// 'a'..'z'
