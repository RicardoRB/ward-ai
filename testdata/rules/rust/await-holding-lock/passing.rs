use std::sync::Mutex;

async fn scoped(state: &Mutex<Vec<u32>>) {
    {
        let guard = state.lock().unwrap();
        guard.len();
    }
    fetch().await;
}

async fn dropped(state: &Mutex<u32>) {
    let guard = state.lock().unwrap();
    drop(guard);
    pause().await;
}

async fn async_lock(state: &tokio::sync::Mutex<u32>) {
    let guard = state.lock().await;
    pause().await;
    let _ = guard;
}

async fn temporary(state: &Mutex<u32>) {
    let value = *state.lock().unwrap();
    pause().await;
    let _ = value;
}

async fn text() {
    let note = "let g = m.lock().unwrap(); x.await;";
    // let g = m.lock().unwrap(); x.await;
    let _ = note;
}
