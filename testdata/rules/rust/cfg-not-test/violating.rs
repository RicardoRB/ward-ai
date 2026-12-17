#[cfg(not(test))]
fn real_clock() -> u64 {
    0
}

#[cfg(not(test))]
mod production {}
