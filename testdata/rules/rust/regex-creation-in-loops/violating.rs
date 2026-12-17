use regex::Regex;

fn matches(lines: &[&str]) -> usize {
    let mut count = 0;
    for line in lines {
        let pattern = Regex::new("a+").unwrap();
        if pattern.is_match(line) {
            count += 1;
        }
    }
    let mut n = 0;
    while n < 3 {
        let again = Regex::new("b").unwrap();
        let _ = again;
        n += 1;
    }
    count
}
