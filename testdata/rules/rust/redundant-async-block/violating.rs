async fn inner() -> u32 {
    1
}

fn outer() -> impl std::future::Future<Output = u32> {
    let future = inner();
    async { future.await }
}
