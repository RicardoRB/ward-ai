fn effects(a: i32) -> i32 {
    build();
    let sum = build() + 1;
    drop(a + 1);
    a && build();
    let pair = (build(), 1);
    let text = "build() + 1;";
    // build() + 1;
    let _ = (sum, pair, text);
    build() + a
}

async fn pause() {
    sleep(ms(10)).await;
    yield_now().await;
}
