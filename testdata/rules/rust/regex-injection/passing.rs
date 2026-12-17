use regex::Regex;

fn search(text: &str) -> bool {
    let word = std::env::args().nth(1).unwrap();
    let re = Regex::new(&regex::escape(&word)).unwrap();
    re.is_match(text)
}

fn fixed(text: &str) -> bool {
    Regex::new("^[a-z]+$").unwrap().is_match(text)
}
