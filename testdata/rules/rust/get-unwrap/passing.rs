pub fn first(v: &[u32]) -> u32 {
    v[0]
}

pub fn maybe(v: &[u32]) -> Option<&u32> {
    v.get(0)
}

pub fn handled(v: &[u32]) -> u32 {
    *v.get(0).unwrap_or(&0)
}

// v.get(0).unwrap()
pub fn described() -> &'static str {
    "v.get(0).unwrap()"
}

pub fn group(captures: &Captures) -> usize {
    captures.get(0).unwrap().start()
}

pub fn from_matcher(matcher: &Matcher) {
    let mut caps = matcher.new_captures().unwrap();
    caps.get(1).unwrap();
    each(&mut caps, |found| {
        found.get(2).unwrap();
    });
}

pub fn build(entries: Vec<(String, u32)>) {
    let mut by_name = fnv::HashMap::default();
    for (name, value) in entries {
        by_name.get_mut(&name).unwrap().push(value);
    }
}

pub struct Index {
    by_id: HashMap<u32, Vec<u32>>,
}

impl Index {
    pub fn add(&mut self, id: u32) {
        self.by_id.get_mut(&id).unwrap().push(id);
    }
}
