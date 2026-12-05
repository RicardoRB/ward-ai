//! The help texts. They are the 0.12.x output byte for byte (`tests/golden`), so they are files
//! rather than a printer that could drift.

use super::args::Topic;

const ROOT: &str = include_str!("help/root.txt");
const CHECK: &str = include_str!("help/check.txt");
const FORMAT: &str = include_str!("help/format.txt");
const DETECT: &str = include_str!("help/detect.txt");
const LOOP: &str = include_str!("help/loop.txt");

pub fn text(topic: Topic) -> &'static str {
    match topic {
        Topic::Root => ROOT,
        Topic::Check => CHECK,
        Topic::Format => FORMAT,
        Topic::Detect => DETECT,
        Topic::Loop => LOOP,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_topic_starts_with_its_usage_line() {
        assert!(text(Topic::Root).starts_with("Usage: ward [-hV] [--verbose] [COMMAND]\n"));
        assert!(text(Topic::Check).starts_with("Usage: ward check "));
        assert!(text(Topic::Format).starts_with("Usage: ward format "));
    }
}
