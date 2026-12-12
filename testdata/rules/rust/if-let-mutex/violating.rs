use std::sync::Mutex;
fn read(cell: &Mutex<u32>) -> u32 {
    if let Ok(guard) = cell.lock() {
        *guard
    } else {
        *cell.lock().unwrap()
    }
}
