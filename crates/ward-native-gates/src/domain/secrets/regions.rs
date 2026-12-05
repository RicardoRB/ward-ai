//! The windows of a file a rule runs on: each line, or windows around keyword hits for a long
//! line or a multi-line rule. Offsets are byte offsets on char boundaries.

pub const LONG_LINE: usize = 4096;
const OVERLAP: usize = 256;
const TEXT_OVERLAP: usize = 4096;
const TEXT_WINDOW: usize = 16 * 1024;
const LEAD: usize = 512;

type Region = (usize, usize);

struct Bounds {
    floor: usize,
    limit: usize,
    size: usize,
    overlap: usize,
}

fn boundary(text: &str, mut at: usize) -> usize {
    while at < text.len() && !text.is_char_boundary(at) {
        at += 1;
    }
    at.min(text.len())
}

fn hits(lower: &str, keywords: &[String]) -> Vec<usize> {
    let mut found: Vec<usize> = keywords
        .iter()
        .flat_map(|keyword| lower.match_indices(keyword.as_str()).map(|(at, _)| at).collect::<Vec<_>>())
        .collect();
    found.sort_unstable();
    found
}

/// The windows of `text` for a rule; `lower` is the lower-cased text the keywords are found in.
pub fn of(text: &str, lower: &str, keywords: &[String], multiline: bool) -> Vec<Region> {
    let found = hits(lower, keywords);
    let keyed = !keywords.is_empty();
    if multiline {
        text_windows(text, &found, keyed)
    } else {
        lines(text, &found, keyed)
    }
}

fn text_windows(text: &str, found: &[usize], keyed: bool) -> Vec<Region> {
    if keyed {
        windows(text, found, 0, &Bounds { floor: 0, limit: text.len(), size: TEXT_WINDOW, overlap: TEXT_OVERLAP })
    } else {
        slide(text, 0, text.len(), TEXT_WINDOW)
    }
}

fn lines(text: &str, found: &[usize], keyed: bool) -> Vec<Region> {
    let mut regions = Vec::new();
    let mut next = 0;
    let mut start = 0;
    while start < text.len() {
        let end = text[start..].find('\n').map_or(text.len(), |newline| start + newline + 1);
        if end - start <= LONG_LINE {
            regions.push((start, end));
        } else {
            while next < found.len() && found[next] < start {
                next += 1;
            }
            regions.extend(long_line(text, (start, end), found, next, keyed));
        }
        start = end;
    }
    regions
}

fn long_line(text: &str, (start, end): Region, found: &[usize], from: usize, keyed: bool) -> Vec<Region> {
    if keyed {
        windows(text, found, from, &Bounds { floor: start, limit: end, size: LONG_LINE, overlap: OVERLAP })
    } else {
        slide(text, start, end, LONG_LINE)
    }
}

fn windows(text: &str, found: &[usize], from: usize, span: &Bounds) -> Vec<Region> {
    let mut out = Vec::new();
    let mut next = from;
    while next < found.len() && found[next] < span.limit {
        let start = boundary(text, span.floor.max(found[next].saturating_sub(LEAD)));
        let end = boundary(text, span.limit.min(start + span.size));
        out.push((start, end));
        let resume = end.saturating_sub(span.overlap);
        while next < found.len() && found[next] < resume && end < span.limit {
            next += 1;
        }
        if end >= span.limit {
            break;
        }
    }
    out
}

fn slide(text: &str, start: usize, end: usize, size: usize) -> Vec<Region> {
    let mut out = Vec::new();
    let mut at = start;
    while at < end {
        out.push((boundary(text, at), boundary(text, end.min(at + size))));
        if at + size >= end {
            break;
        }
        at += size - OVERLAP;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_lines_are_one_region_each_with_their_newline() {
        assert_eq!(of("ab\ncd", "ab\ncd", &[], false), [(0, 3), (3, 5)]);
    }

    #[test]
    fn a_long_line_without_keywords_slides_with_an_overlap() {
        let text = "x".repeat(5000);
        assert_eq!(of(&text, &text, &[], false), [(0, 4096), (3840, 5000)]);
    }

    #[test]
    fn a_long_line_with_keywords_is_cut_around_the_hits() {
        let text = format!("{}key{}", "x".repeat(4000), "y".repeat(2000));
        let regions = of(&text, &text, &["key".to_owned()], false);
        assert_eq!(regions, [(3488, 6003)].map(|(a, b)| (a, b.min(4096 + 3488))));
    }

    #[test]
    fn multiline_rules_use_windows_of_the_whole_text() {
        let text = "y".repeat(20000);
        assert_eq!(of(&text, &text, &[], true), [(0, 16384), (16128, 20000)]);
        let keyed = format!("{}key", "y".repeat(100));
        assert_eq!(of(&keyed, &keyed, &["key".to_owned()], true), [(0, 103)]);
        assert_eq!(of("é\né", "é\né", &[], false), [(0, 3), (3, 5)]);
    }
}
