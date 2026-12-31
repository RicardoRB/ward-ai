fn total(a: u32, b: u32) -> u32 {
    a + b
}

fn scale(a: u32) -> u32 {
    let mut value = a;
    value *= 3;
    value / a
}

fn risky(x: u32, y: u32) {
    let _ = x / y;
    let _ = x % 0;
    let _ = x + 1;
    let _ = x * 2;
    let _ = 10 - x;
}

fn shadowed(a: f64, b: u32) -> u32 {
    let a = b;
    a + b
}

fn inner_block(total: u32) -> u32 {
    {
        let total: f64 = 1.0;
        drop(total);
    }
    total + total
}

fn closure_parameter(x: f64) -> impl Fn(u32) -> u32 {
    move |x| x + x
}

fn divided(a: Wrapping<u32>, b: Wrapping<u32>) -> Wrapping<u32> {
    a / b
}

fn zero_in_hex(x: u32) -> u32 {
    x / 0x0
}

fn zero_in_binary(x: u32) -> u32 {
    x % 0b0
}

fn own_wrapper(a: other::Wrapping<u32>) -> u32 {
    a + a
}

fn counted(words: &[u32]) {
    let (mut depth, mut previous) = (0, 1);
    depth += previous;
    let (mut count, mut total) = (0, 0.0);
    count += previous;
    total += 1;
}
