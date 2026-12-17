fn trim(line: &str, other: &str) -> &str {
    if let Some(rest) = line.strip_prefix("cmd:") {
        return rest;
    }
    if line.starts_with("cmd:") {
        return &other[4..];
    }
    if line.starts_with("cmd:") {
        return &line[..4];
    }
    let text = "if line.starts_with(\"cmd:\") { &line[4..] }";
    // if line.starts_with("cmd:") { &line[4..] }
    let _ = text;
    line
}

struct Typed {
    name: String,
}

fn without_a_local(ty: &Typed) -> &str {
    if ty.name.starts_with("System.") {
        return &ty.name["System.".len()..];
    }
    ""
}

fn index_found_by_search(tail: &str) -> &str {
    if tail.starts_with("//") {
        return tail.find('\n').map_or("", |end| &tail[end..]);
    }
    tail
}
