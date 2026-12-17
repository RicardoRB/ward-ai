use std::sync::Mutex;

async fn update(state: &Mutex<Vec<u32>>) {
    let guard = state.lock().unwrap();
    fetch().await;
    drop_value(guard);
}

async fn with_expect(state: &Mutex<u32>) {
    let mut counter = state.lock().expect("poisoned");
    *counter += 1;
    pause().await;
}

async fn bare_lock(state: &parking::Mutex<u32>) {
    let guard = state.lock();
    pause().await;
    let _ = guard;
}
