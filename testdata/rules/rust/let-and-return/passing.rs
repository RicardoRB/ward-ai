pub fn double(x: u32) -> u32 {
    x * 2
}

pub fn other(x: u32) -> u32 {
    let result = x * 2;
    println!("{result}");
    result + 1
}

pub fn different(x: u32) -> u32 {
    let result = x * 2;
    println!("{result}");
    x
}

pub fn guarded(cell: &std::cell::RefCell<Vec<u8>>) -> usize {
    let size = cell.borrow().len();
    size
}

// let result = x * 2; result
pub fn described() -> &'static str {
    "let result = x * 2; result"
}
