//! The narrowest of a set of spans that contains a span, without reading the whole set for each.
use super::typer::Key;

/// Spans sorted by their start, under a tree that holds the furthest end of each half of them.
pub(super) struct Enclosing {
    spans: Vec<Key>,
    furthest: Vec<usize>,
}

impl Enclosing {
    pub(super) fn of(spans: impl IntoIterator<Item = Key>) -> Self {
        let mut spans: Vec<Key> = spans.into_iter().collect();
        spans.sort_unstable();
        let mut furthest = vec![0; 4 * spans.len()];
        if !spans.is_empty() {
            fill(&spans, &mut furthest, 1);
        }
        Self { spans, furthest }
    }

    /// The shortest span that starts at or before `start` and ends at or after `end`.
    pub(super) fn narrowest(&self, start: usize, end: usize) -> Option<Key> {
        let before = self.spans.partition_point(|span| span.0 <= start);
        let mut found = None;
        if before > 0 {
            self.search(1, &(0..self.spans.len()), before, end, &mut found);
        }
        found
    }

    /// Looks at the spans of `range` before `before`, in the halves where one reaches `end`.
    fn search(&self, node: usize, range: &std::ops::Range<usize>, before: usize, end: usize, found: &mut Option<Key>) {
        if range.start >= before || self.furthest[node] < end {
            return;
        }
        if range.len() == 1 {
            let span = self.spans[range.start];
            if found.is_none_or(|(start, stop)| span.1 - span.0 < stop - start) {
                *found = Some(span);
            }
            return;
        }
        let middle = range.start + range.len() / 2;
        self.search(2 * node, &(range.start..middle), before, end, found);
        self.search(2 * node + 1, &(middle..range.end), before, end, found);
    }
}

fn fill(spans: &[Key], furthest: &mut [usize], node: usize) {
    furthest[node] = if let [only] = spans {
        only.1
    } else {
        let (left, right) = spans.split_at(spans.len() / 2);
        fill(left, furthest, 2 * node);
        fill(right, furthest, 2 * node + 1);
        furthest[2 * node].max(furthest[2 * node + 1])
    };
}

#[cfg(test)]
mod tests {
    use super::Enclosing;

    #[test]
    fn gives_what_a_look_at_every_span_gives() {
        // nested, side by side and equal starts
        let spans = [(0, 100), (0, 40), (2, 10), (2, 5), (12, 30), (13, 14), (20, 29), (41, 90), (50, 60), (95, 95)];
        let index = Enclosing::of(spans);
        for start in 0..=101 {
            for end in start..=101 {
                let every = spans
                    .iter()
                    .filter(|(from, to)| *from <= start && *to >= end)
                    .min_by_key(|(from, to)| to - from)
                    .copied();
                assert_eq!(index.narrowest(start, end), every, "{start}..{end}");
            }
        }
        assert_eq!(Enclosing::of([]).narrowest(0, 0), None);
    }
}
