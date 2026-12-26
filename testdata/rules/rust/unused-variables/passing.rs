pub fn run() -> i32 {
    let count = 1;
    count + 1
}

pub fn named(mode: &str) -> Result<u32, String> {
    match mode {
        "a" => Ok(1),
        unk => anyhow::bail!("choice '{unk}' is unrecognized"),
    }
}

pub fn gated() -> usize {
    #[cfg(not(miri))]
    const ITER: usize = 1024;
    #[cfg(miri)]
    const ITER: usize = 32;
    ITER
}

pub fn shadowed(n: u32) -> u32 {
    #[cfg(unix)]
    let s = n + 1;
    #[cfg(not(unix))]
    let s = n + 2;
    s
}

pub trait Rotate {
    type Slots<const COUNT: u32>: Default;
}

pub fn raw(flag: Option<u8>) -> String {
    let mut out = String::new();
    if let Some(byte) = flag {
        let name = char::from(byte);
        write!(out, r"-{name}");
    }
    out
}

pub fn deferred(limit: usize) -> usize {
    let mut remaining = limit;
    macro_rules! take {
        () => {
            remaining -= 1
        };
    }
    take!();
    0
}

pub fn allowed() {
    #[allow(unused_variables)]
    let guard = 1;
}

pub fn formatted(value: f64) -> String {
    let width = 10;
    let precision = 3;
    let label = "total";
    let unit = "kg";
    let first = format!("{label}: {value:>width$.precision$}");
    let second = format!(
        "{0:width$} {unit}
{label:?}",
        value
    );
    let r#type = 1;
    let third = format!("{}", r#type);
    first + &second + &third
}

pub fn macro_names(items: &[u8]) -> usize {
    let size = items.len();
    let index = 0;
    let picked = vec![size; 2];
    assert!(index < picked.len(), "{size} items");
    picked[index]
}

pub fn item_constants() {
    const CYCLES: usize = 1;
    static LIMIT: usize = 2;
}

pub fn contextual_keywords(a: u8, c: u8) -> bool {
    let union = a;
    let auto = a;
    let default = a;
    let raw = a;
    let safe = a;
    let macro_rules = a;
    assert_eq!(union, c);
    assert!(auto > 0 && default > 0, "{raw}");
    println!("{}", safe);
    dbg!(macro_rules + 1);
    true
}
