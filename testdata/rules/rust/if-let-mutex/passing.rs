use std::sync::Mutex;
fn read(cell: &Mutex<u32>, other: &Mutex<u32>) -> u32 {
    let first = if let Ok(guard) = cell.lock() { *guard } else { 0 };
    let second = if let Ok(guard) = cell.lock() { *guard } else { *other.lock().unwrap() };
    let note = "if let Ok(g) = cell.lock() { 1 } else { *cell.lock().unwrap() }";
    // if let Ok(g) = cell.lock() { 1 } else { *cell.lock().unwrap() }
    let _ = note;
    first + second
}
