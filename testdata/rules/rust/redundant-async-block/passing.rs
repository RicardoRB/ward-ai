async fn inner() -> u32 {
    1
}

fn outer() -> impl std::future::Future<Output = u32> {
    async { inner().await + 1 }
}

fn plain() -> impl std::future::Future<Output = u32> {
    inner()
}

fn text() -> &'static str {
    "async { future.await }"
}
// async { future.await }
