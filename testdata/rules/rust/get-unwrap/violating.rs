pub fn first(v: &Vec<u32>) -> u32 {
    *v.get(0).unwrap()
}

pub struct Types {
    types: HashMap<String, u32>,
}

impl Types {
    pub fn of(&self, name: &str) -> u32 {
        *self.types.get(name).unwrap()
    }
}

pub fn paths(index: usize) {
    let (_files, paths): (Vec<File>, Vec<PathBuf>) = create();
    let path = paths.get(index).unwrap();
    let mut made = Vec::new();
    made.get_mut(index).unwrap();
    let fixed = [1, 2, 3];
    fixed.get(index).unwrap();
    let listed = vec![1];
    listed.get(index).unwrap();
}

pub fn ranged(text: &Unknown) {
    text.get(1..3).unwrap();
}

pub fn shared(all: Arc<Vec<u32>>, slice: &mut [u8]) {
    all.get(0).unwrap();
    slice.get_mut(0).unwrap();
}

pub fn last(v: &[u32]) -> u32 {
    v.get(0).unwrap()
}

fn element_of(g: &Vec<Vec<u8>>, s: &str) {
    g[0].get(1).unwrap();
    for r in g {
        r.get(0).unwrap();
    }
    s.as_bytes().get(0).unwrap();
}

fn rows_in_a_closure(rows: &Vec<Vec<u8>>) {
    rows.iter().for_each(|r| {
        r.get(0).unwrap();
    });
}
