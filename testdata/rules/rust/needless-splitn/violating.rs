fn first(text: &str) -> Option<&str> {
    text.splitn(2, ':').next()
}

fn last(text: &str) -> Option<&str> {
    text.rsplitn(2, ':').next()
}
