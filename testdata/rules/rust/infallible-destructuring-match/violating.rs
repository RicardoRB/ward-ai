struct Wrapper(u32);
fn unwrap(value: Wrapper) -> u32 {
    let inner = match value {
        Wrapper(x) => x,
    };
    inner
}
fn unwrap_again(value: Wrapper) -> u32 {
    let inner = match value {
        Wrapper(x) => x
    };
    inner
}
