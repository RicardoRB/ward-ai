fn guard(state: &Mutex<u32>, table: &RwLock<u32>) {
    let _ = state.lock().unwrap();
    let _ = table.write().expect("poisoned");
    let _ = table.read().unwrap();
}
