pub fn splits_nothing(s: &str) -> usize {
    s.splitn(1, ',').count()
}

pub fn splits_into_zero(s: String) -> usize {
    s.splitn(0, ',').count()
}

pub fn from_the_right(s: &str) -> Option<&str> {
    s.rsplitn(1, '.').next()
}

pub fn through_a_field(line: Line) -> usize {
    line.text.splitn(1, ' ').count()
}

pub struct Line {
    text: String,
}
