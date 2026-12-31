fn size(items: &[u32]) -> usize {
    items.iter().count()
}

fn size_mut(items: &mut Vec<u32>) -> usize {
    items.iter_mut().count()
}

struct Patterns {
    all: Vec<u32>,
}

impl Patterns {
    fn hits(&self) -> HashSet<u32> {
        self.all.iter().copied().collect()
    }

    fn sizes(&self, set: &RegexSet) -> usize {
        let matches: regex::SetMatches = set.matches("a");
        self.all.iter().count() + self.hits().iter().count() + matches.iter().count()
    }
}

impl Matcher for RegexSet {
    fn all(&self, haystack: &[u8]) -> bool {
        let found = self.matches(haystack);
        found.iter().count() == self.len()
    }
}

fn rows(v: &Vec<Vec<u8>>) -> usize {
    v[0].iter().count()
}

fn sets() -> usize {
    let seen = HashSet::new();
    let ordered = BTreeSet::new();
    fill(&seen, &ordered);
    seen.iter().count() + ordered.iter().count()
}
