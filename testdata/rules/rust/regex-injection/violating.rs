use regex::Regex;

fn search(text: &str) -> bool {
    let pattern = std::env::args().nth(1).unwrap();
    let re = Regex::new(&pattern).unwrap();
    re.is_match(text)
}
