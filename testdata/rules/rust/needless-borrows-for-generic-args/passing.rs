use std::path::{Path, PathBuf};

trait Named {}

impl Named for &String {}

pub fn call<T: Named>(_value: T) {}

pub fn pair<T: AsRef<str>>(first: T, second: T) -> usize {
    first.as_ref().len() + second.as_ref().len()
}

pub fn same<T: AsRef<str>>(value: T) -> T {
    value
}

pub fn total<I: IntoIterator<Item = u32>>(items: I) -> u32 {
    items.into_iter().sum()
}

pub fn fixed(path: &Path) -> usize {
    path.as_os_str().len()
}

pub fn lifetime<'a, T: AsRef<str> + 'a>(value: T) -> usize {
    value.as_ref().len()
}

pub fn uses() {
    let owned = String::from("a.txt");
    let _ = std::fs::read(&owned);
    let _ = owned.len();

    let path = PathBuf::from("b.txt");
    let _ = std::fs::read(&path);
    drop(path);

    let _ = std::fs::read("c.txt");
    let direct: &Path = Path::new("d.txt");
    let _ = std::fs::read(direct);
    let _ = std::fs::read(&*direct);
    let _ = std::fs::read(&&direct);

    call(&String::new());
    let _ = pair(&owned, &owned);
    let _ = same(&owned);
    let _ = total(&vec![1_u32]);
    let _ = fixed(&PathBuf::from("e.txt"));
    let _ = lifetime(&owned.as_str());
    let _ = std::fs::read::<&PathBuf>(&PathBuf::from("f.txt"));

    let repeated = String::from("g.txt");
    for _ in 0..2 {
        let _ = std::fs::read(&repeated);
    }

    let mut buffer = String::new();
    let _ = std::fs::read(&mut buffer);
}
