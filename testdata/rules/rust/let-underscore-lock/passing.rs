fn guard(state: &Mutex<u32>, table: &RwLock<u32>) {
    let _held = state.lock().unwrap();
    let _ = state.lock();
    let _ = state.lock().unwrap().clone();
    let text = "let _ = state.lock().unwrap();";
    // let _ = state.lock().unwrap();
    let _ = (table, text);
}
