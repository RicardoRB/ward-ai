fn describe(flag: bool) -> &'static str {
    match flag {
        true => "yes",
        false => "no",
    }
}

fn describe_wild(flag: bool) -> &'static str {
    match flag {
        true => "yes",
        _ => "no",
    }
}
