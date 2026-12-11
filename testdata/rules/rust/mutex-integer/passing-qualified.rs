use tokio::sync::Mutex;

pub struct Shared {
    pub n: Mutex<u64>,
}

pub async fn bump(shared: &Shared) {
    *shared.n.lock().await += 1;
}
