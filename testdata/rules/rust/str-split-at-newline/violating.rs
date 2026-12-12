fn rows(text: &str) -> Vec<&str> {
    text.trim().split('\n').collect()
}

fn windows(text: &str) -> Vec<&str> {
    text.trim().split("\r\n").collect()
}
