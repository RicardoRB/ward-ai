async fn work() -> u8 {
    1
}

fn plain() -> u8 {
    1
}

pub async fn run() {
    let _ = plain();
    let _unused = work();
    let _ = work().await;
}
