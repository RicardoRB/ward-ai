//! The help texts. They are the 0.12.x output byte for byte (`tests/golden`), so they are files
//! rather than a printer that could drift.

use super::args::Topic;

const ROOT: &str = include_str!("help/root.txt");
const CHECK: &str = include_str!("help/check.txt");
const FORMAT: &str = include_str!("help/format.txt");
const DETECT: &str = include_str!("help/detect.txt");
const SBOM: &str = include_str!("help/sbom.txt");
const LICENSES: &str = include_str!("help/licenses.txt");

pub fn text(topic: Topic) -> &'static str {
    match topic {
        Topic::Root => ROOT,
        Topic::Check => CHECK,
        Topic::Format => FORMAT,
        Topic::Detect => DETECT,
        Topic::Sbom => SBOM,
        Topic::Licenses => LICENSES,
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
        assert!(text(Topic::Sbom).starts_with("Usage: ward sbom "));
        assert!(text(Topic::Licenses).starts_with("Usage: ward licenses "));
    }
}
