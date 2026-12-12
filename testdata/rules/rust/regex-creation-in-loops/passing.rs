use regex::Regex;

fn matches(lines: &[&str]) -> usize {
    let pattern = Regex::new("a+").unwrap();
    let mut count = 0;
    for line in lines {
        if pattern.is_match(line) {
            count += 1;
        }
    }
    let text = "Regex::new(\"a+\")";
    // Regex::new("a+")
    let _ = text;
    count
}
