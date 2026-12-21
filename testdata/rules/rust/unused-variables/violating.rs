pub fn run() {
    let count = 1;
}

pub fn escaped(value: u8) -> String {
    let braces = 1;
    let field = 2;
    let path = 3;
    let dollar = 4;
    let fill = 5;
    let s = Point { x: 0 };
    format!("{{braces}} {value:fill<} {}", s.field + std::path::MAIN_SEPARATOR as u8);
    m!($dollar);
    format!("{value:3$}")
}

pub fn unread_contextual_keywords() {
    let union = 1;
    let auto = 2;
    let default = 3;
}
